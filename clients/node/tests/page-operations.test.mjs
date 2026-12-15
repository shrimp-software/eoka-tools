import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Page } from '../dist/page.js';
import { Operation, OperationError } from '../dist/operations.js';
import { ConfigurationError, EokaError, ProtocolError, ServerOperationError, TransportError } from '../dist/errors.js';
import { toErrorDetail, toOperationRecord, toReceipt } from '../dist/records.js';

const camel = (wire) => wire == null ? undefined : 'runtime_id' in wire ? toOperationRecord(wire) : 'already_satisfied' in wire ? toReceipt(wire) : toErrorDetail(wire);

const id = 'bb4bb8d9-5e7b-4f21-8c3e-50d0722272b1';
const target = { query: { kind: 'css', selector: '#button' } };
const expect = { kind: 'visible', target: { query: { kind: 'css', selector: '#done' } } };

function receipt(overrides = {}) {
  return {
    action: 'click', already_satisfied: false, cleanup_pending: false,
    dispatch: 'acknowledged', elapsed_ms: 10, finished_at_ms: 20,
    outcome: 'verified_complete', preparation_may_have_executed: false,
    started_at_ms: 10, target_id: 'tab', verification: 'visible', ...overrides,
  };
}

function record(overrides = {}) {
  return {
    id, action: 'click', dispatch_intent: false, preparation_intent: false,
    runtime_id: 'runtime', started_at_ms: 10, state: 'running',
    outcome: 'not_dispatched', target_id: 'tab', ...overrides,
  };
}

function completed(overrides = {}) {
  return record({ state: 'finished', outcome: 'verified_complete', receipt: receipt(), ...overrides });
}

for (const [name, args] of [
  ['click', ['#button']], ['type', ['#input', 'text']], ['pressKey', ['Enter']],
  ['submit', ['#form']], ['drag', ['#item', 10, 20]],
]) {
  test(`${name} refuses missing expectations before any request`, async () => {
    let sent = 0;
    const page = new Page({ invoke: async () => { sent++; } }, 'tab');
    for (const options of [{}, { expect: undefined }, { expect: null }]) {
      await assert.rejects(page[name](...args, { operationId: id, ...options }), (error) => {
        assert.ok(error instanceof OperationError);
        assert.equal(error.code, 'expectation_required');
        assert.equal(error.operationId, id);
        assert.equal(error.requestState, 'not_sent');
        assert.equal(error.receipt, undefined);
        return true;
      });
    }
    assert.equal(sent, 0);
  });
}

test('perform creates a caller-recoverable UUID before dispatch and preserves lost-response metadata', async () => {
  let dispatchedId;
  const latest = completed();
  const calls = [];
  const lost = new TransportError('EOF', 'lost admission response', { requestId: 7, requestState: 'may_have_been_sent', stderr: 'peer exited' });
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push(method);
    if (method === 'actions.perform') {
      dispatchedId = params.operation_id;
      assert.match(dispatchedId, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
      assert.equal(options.operationId, dispatchedId);
      throw lost;
    }
    assert.equal(params.id, dispatchedId);
    return { ...latest, id: dispatchedId };
  } }, 'tab');
  let failure;
  await assert.rejects(page.perform({ kind: 'fill', target, value: 'value' }), (error) => {
    failure = error;
    assert.equal(error.operationId, dispatchedId);
    assert.equal(error.code, 'EOF');
    assert.equal(error.requestId, 7);
    assert.equal(error.requestState, 'may_have_been_sent');
    assert.equal(error.stderr, 'peer exited');
    assert.equal(error.cause, lost);
    return true;
  });
  const recovered = await page.operation(failure.operationId).get();
  assert.equal(recovered.outcome, 'verified_complete');
  assert.deepEqual(calls, ['actions.perform', 'operations.get']);
});

test('perform returns admission only and Operation.wait exposes the latest running record without polling', async () => {
  const admitted = record();
  const stillRunning = record({ dispatch_intent: true, outcome: 'outcome_unknown' });
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push({ method, params, options });
    return method === 'actions.perform' ? admitted : stillRunning;
  } }, 'tab');
  const operation = await page.perform({ kind: 'click', target }, { operationId: id, expect });
  assert.ok(operation instanceof Operation);
  assert.deepEqual(operation.record, camel(admitted));
  assert.deepEqual(await operation.wait({ timeoutMs: 4 }), camel(stillRunning));
  assert.deepEqual(operation.record, camel(stillRunning));
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1].params, { id, timeout_ms: 4 });
  assert.equal(calls[1].options.timeoutMs, 10_004);
  await assert.rejects(operation.wait({ waitTimeoutMs: 4 }), /waitTimeoutMs was removed in 0\.31\.0/);
});

test('a convenience cannot resolve merely because the action was admitted', { timeout: 1_000 }, async () => {
  const waiter = Promise.withResolvers();
  const waitStarted = Promise.withResolvers();
  let settled = false;
  const terminal = completed();
  const calls = [];
  const page = new Page({ invoke: async (method) => {
    calls.push(method);
    if (method === 'actions.perform') return record();
    waitStarted.resolve();
    return waiter.promise;
  } }, 'tab');
  const action = page.click('#button', { operationId: id, expect });
  action.then(() => { settled = true; });
  await waitStarted.promise;
  assert.equal(settled, false);
  waiter.resolve(terminal);
  assert.deepEqual(await action, camel(terminal.receipt));
  assert.deepEqual(calls, ['actions.perform', 'operations.wait']);
});

for (const latest of [
  record({ state: 'running', outcome: 'outcome_unknown' }),
  record({ state: 'finished', outcome: 'outcome_unknown', error_code: 'verification_timeout', receipt: receipt({ outcome: 'outcome_unknown' }) }),
  record({ state: 'interrupted', outcome: 'outcome_unknown', receipt: receipt({ outcome: 'outcome_unknown' }) }),
  record({ state: 'expired', outcome: 'not_dispatched' }),
  completed({ receipt: undefined }),
  completed({ receipt: receipt({ outcome: 'not_dispatched', dispatch: 'not_sent' }) }),
  completed({ error_code: 'cleanup_failed' }),
]) {
  test(`strict action rejects ${latest.state}/${latest.outcome}/${latest.receipt?.outcome ?? 'no receipt'}/${latest.error_code ?? 'no error'} without replay`, async () => {
    const calls = [];
    const page = new Page({ invoke: async (method) => {
      calls.push(method);
      return method === 'actions.perform' ? record() : latest;
    } }, 'tab');
    await assert.rejects(page.click('#button', { operationId: id, expect }), (error) => {
      assert.ok(error instanceof OperationError);
      assert.equal(error.operationId, id);
      assert.deepEqual(error.record, camel(latest));
      assert.deepEqual(error.receipt, camel(latest.receipt));
      assert.equal(error.requestState, 'acknowledged');
      return true;
    });
    assert.deepEqual(calls, ['actions.perform', 'operations.wait']);
  });
}

test('verified admission may resolve directly, but needs the receipt and finished record together', async () => {
  const latest = completed();
  let requests = 0;
  const page = new Page({ invoke: async () => { requests++; return latest; } }, 'tab');
  assert.deepEqual(await page.goto('https://example.test', { operationId: id }), camel(latest.receipt));
  assert.equal(requests, 1);
});

test('wire errors retain canonical code, data, receipt, and their original error', async () => {
  const unknownReceipt = receipt({ outcome: 'outcome_unknown' });
  const data = { operation_id: id, receipt: unknownReceipt, detail: { code: 'expectation_timeout', message: 'not observed' } };
  const source = new ServerOperationError({ code: 'Action', message: 'verification failed', data }, { requestId: 9, requestState: 'acknowledged' });
  const page = new Page({ invoke: async () => { throw source; } }, 'tab');
  await assert.rejects(page.click('#button', { operationId: id, expect }), (error) => {
    assert.equal(error.code, 'expectation_timeout');
    assert.equal(error.class, 'Action');
    assert.equal(error.message, 'verification failed');
    assert.equal(error.data, data);
    assert.deepEqual(error.receipt, camel(unknownReceipt));
    assert.equal(error.operationId, id);
    assert.equal(error.requestId, 9);
    assert.equal(error.requestState, 'acknowledged');
    assert.equal(error.cause, source);
    return true;
  });
});

for (const requestState of ['not_sent', 'may_have_been_sent']) {
  test(`local abort preserves ${requestState}, cancels a possibly-sent action and recovers by ID without performing again`, async () => {
    const controller = new AbortController();
    const dispatched = Promise.withResolvers();
    const calls = [];
    const page = new Page({ invoke: (method, params, options) => {
      calls.push(method);
      if (method === 'operations.get') return Promise.resolve(completed());
      if (method === 'operations.cancel') {
        assert.deepEqual(params, { id });
        assert.equal(options.signal, undefined);
        return Promise.resolve(record({ state: 'cancelled' }));
      }
      assert.equal(params.operation_id, id);
      assert.equal(options.signal, controller.signal);
      dispatched.resolve();
      return new Promise((resolve, reject) => {
        options.signal.addEventListener('abort', () => reject(new TransportError('Aborted', 'local caller aborted', { requestState })), { once: true });
      });
    } }, 'tab');
    const action = page.click('#button', { operationId: id, signal: controller.signal, expect });
    await dispatched.promise;
    controller.abort();
    await assert.rejects(action, (error) => {
      assert.equal(error.operationId, id);
      assert.equal(error.requestState, requestState);
      assert.equal(error.receipt, undefined);
      return true;
    });
    const recovered = await page.operation(id).get();
    assert.equal(recovered.id, id);
    assert.deepEqual(calls, requestState === 'not_sent' ? ['actions.perform', 'operations.get'] : ['actions.perform', 'operations.cancel', 'operations.get']);
  });
}

test('a lost wait response preserves the admission record and supports later recovery', async () => {
  const admitted = record({ dispatch_intent: true, outcome: 'outcome_unknown' });
  let waits = 0;
  const operation = new Operation({ invoke: async (method) => {
    if (method === 'operations.wait') {
      waits++;
      throw new TransportError('Timeout', 'local wait timed out', { requestState: 'may_have_been_sent', requestId: 3 });
    }
    return completed();
  } }, id, camel(admitted));
  await assert.rejects(operation.wait({ timeoutMs: 100 }), (error) => {
    assert.equal(error.operationId, id);
    assert.deepEqual(error.record, camel(admitted));
    assert.equal(error.requestId, 3);
    return true;
  });
  assert.deepEqual(operation.record, camel(admitted));
  assert.equal((await operation.get()).outcome, 'verified_complete');
  assert.equal(waits, 1);
});

test('a lone timeoutMs becomes the server action deadline and the local deadline adds a grace margin', async (t) => {
  let now = 100;
  t.mock.method(performance, 'now', () => now);
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push({ method, params, options });
    if (method === 'actions.perform') {
      assert.equal(params.options.timeout_ms, 100);
      assert.deepEqual(params.options.expect, expect);
      assert.equal(options.timeoutMs, 10_100);
      now = 160;
      return record();
    }
    assert.equal(options.timeoutMs, 10_040);
    assert.equal(params.timeout_ms, 5_040);
    now = 180;
    return completed();
  } }, 'tab');
  assert.equal((await page.click('#button', { operationId: id, timeoutMs: 100, expect })).outcome, 'verified_complete');
  assert.equal(calls.length, 2);
});

for (const [name, options, actionMs, localMs] of [
  ['no timeout options use the schema default action deadline', {}, 30_000, 40_000],
  ['timeoutMs sets the action deadline and the local deadline waits past it', { timeoutMs: 90_000 }, 90_000, 100_000],
  ['a fractional timeoutMs rounds the action deadline up', { timeoutMs: 10.5 }, 11, 10_011],
]) {
  test(name, async () => {
    const observed = [];
    const page = new Page({ invoke: async (method, params, callOptions) => {
      observed.push({ method, timeoutMs: callOptions.timeoutMs, wait: params.timeout_ms, action: params.options?.timeout_ms });
      return method === 'actions.perform' ? record() : completed();
    } }, 'tab');
    await page.fill('#input', 'value', { operationId: id, ...options });
    assert.equal(observed[0].action, actionMs);
    assert.equal(observed[0].timeoutMs, localMs);
    assert.ok(observed[1].timeoutMs <= localMs && observed[1].timeoutMs > localMs - 1_000);
    assert.ok(observed[1].wait <= localMs - 5_000 && observed[1].wait > localMs - 6_000);
  });
}

test('a zero or invalid timeoutMs never reaches the sidecar', async () => {
  let sent = 0;
  const page = new Page({ invoke: async () => { sent++; return record(); } }, 'tab');
  for (const timeoutMs of [0, -1, Number.NaN, Number.POSITIVE_INFINITY]) {
    await assert.rejects(page.fill('#input', 'value', { timeoutMs }), error => error instanceof ConfigurationError && error.requestState === 'not_sent' && /timeoutMs/.test(error.message));
    await assert.rejects(page.waitFor('#input', { timeoutMs }), error => error instanceof ConfigurationError && /timeoutMs/.test(error.message));
  }
  assert.equal(sent, 0);
});

test('an exhausted admission deadline does not start a fresh wait deadline', async (t) => {
  let now = 100;
  t.mock.method(performance, 'now', () => now);
  let calls = 0;
  const admitted = record();
  const page = new Page({ invoke: async () => { calls++; now = 10_201; return admitted; } }, 'tab');
  await assert.rejects(page.fill('#input', 'value', { operationId: id, timeoutMs: 100 }), (error) => {
    assert.equal(error.code, 'DeadlineExceeded');
    assert.equal(error.operationId, id);
    assert.deepEqual(error.record, camel(admitted));
    assert.equal(error.requestState, 'acknowledged');
    return true;
  });
  assert.equal(calls, 1);
});

test('a verified record arriving past the local deadline is recoverable, not local success', async (t) => {
  let now = 100;
  t.mock.method(performance, 'now', () => now);
  const latest = completed();
  const page = new Page({ invoke: async (method) => {
    if (method === 'actions.perform') return record();
    now = 10_201;
    return latest;
  } }, 'tab');
  await assert.rejects(page.fill('#input', 'value', { operationId: id, timeoutMs: 100 }), (error) => {
    assert.equal(error.code, 'DeadlineExceeded');
    assert.equal(error.operationId, id);
    assert.deepEqual(error.record, camel(latest));
    assert.deepEqual(error.receipt, camel(latest.receipt));
    return true;
  });
});

function timedOut(action, message, dispatch = 'not_sent') {
  const outcome = dispatch === 'not_sent' ? 'not_dispatched' : 'outcome_unknown';
  return record({
    action, state: 'finished', outcome, finished_at_ms: 30, error_code: 'action_timeout',
    error: { code: 'action_timeout', message, retryable: false, context: { operation_id: id, phase: 'execution' } },
    receipt: receipt({ action, outcome, dispatch, verification: null }),
  });
}

function failingPage(latest) {
  return new Page({ invoke: async (method) => method === 'actions.perform' ? record({ action: latest.action }) : latest }, 'tab');
}

for (const [name, run, serverMessage, expected] of [
  ['a missing fill target', page => page.fill('#missing', 'x', { operationId: id, timeoutMs: 2_000 }),
    'Timeout: Action deadline e[redacted]ceeded during preparation: target not found',
    'fill "#missing" timed out after 2000 ms: target not found. The page received no input.'],
  ['a missing fill target whose value shreds the server text', page => page.fill('#missing', 'o', { operationId: id, timeoutMs: 2_000 }),
    'Time[redacted]ut: Acti[redacted]n deadline exceeded during preparati[redacted]n: target n[redacted]t f[redacted]und',
    'fill "#missing" timed out after 2000 ms: target not found. The page received no input.'],
  ['a missing click target', page => page.click('#missing', { operationId: id, timeoutMs: 2_000, expect }),
    'Timeout: Action deadline exceeded during preparation: target not found',
    'click "#missing" timed out after 2000 ms: target not found. The page received no input.'],
  ['a disabled click target', page => page.click('#off', { operationId: id, expect, timeoutMs: 1_500 }),
    'Timeout: Action deadline exceeded during preparation: target disabled',
    'click "#off" timed out after 1500 ms: target disabled. The page received no input.'],
  ['a readonly fill target', page => page.fill('#ro', 'y', { operationId: id, timeoutMs: 2_000 }),
    'Timeout: Action deadline exceeded during preparation: target readonl[redacted] or not editable',
    'fill "#ro" timed out after 2000 ms: target readonly or not editable. The page received no input.'],
  ['a text locator behind earlier actions', page => page.hover({ query: { kind: 'text', text: 'Menu' } }, { operationId: id }),
    'Timeout: Action deadline exceeded during queue admission',
    'hover text "Menu" timed out after 30000 ms while waiting for earlier actions on this page. The page received no input.'],
]) {
  test(`${name} names the action, the target and the server reason`, async () => {
    const latest = timedOut(name.includes('click') ? 'click' : name.includes('hover') ? 'hover' : 'fill', serverMessage);
    await assert.rejects(run(failingPage(latest)), (error) => {
      assert.ok(error instanceof OperationError);
      assert.equal(error.code, 'action_timeout');
      assert.equal(error.message, expected);
      assert.doesNotMatch(error.message, /dispatched|was sent/i);
      assert.deepEqual(error.record, camel(latest));
      assert.deepEqual(error.receipt, camel(latest.receipt));
      assert.equal(error.requestState, 'acknowledged');
      assert.ok(error.cause instanceof EokaError);
      assert.equal(error.cause.code, 'action_timeout');
      assert.equal(error.cause.message, serverMessage);
      assert.deepEqual(error.cause.data, camel(latest.error));
      return true;
    });
  });
}

for (const [dispatch, wording] of [['acknowledged', 'was dispatched'], ['may_have_been_sent', 'may have been dispatched']]) {
  test(`an unmet expectation after ${dispatch} input names what was expected and never suggests a blind repeat`, async () => {
    const latest = timedOut('click', 'Timeout: Action deadline exceeded during verification', dispatch);
    const unmet = { kind: 'url', value: '/never', contains: true };
    await assert.rejects(failingPage(latest).click('#real', { operationId: id, timeoutMs: 2_000, expect: unmet }), (error) => {
      assert.equal(error.code, 'action_timeout');
      assert.equal(error.message, `click "#real" ${wording}, but its expectation (url contains "/never") was not met within 2000 ms. The action was not rolled back; inspect the page before deciding what to do next.`);
      assert.doesNotMatch(error.message, /retry|try again|repeat/i);
      assert.deepEqual(error.record, camel(latest));
      assert.equal(error.receipt.dispatch, dispatch);
      assert.equal(error.cause.message, 'Timeout: Action deadline exceeded during verification');
      return true;
    });
  });
}

test('expectation and failure descriptions cover every kind without leaking submitted values', async () => {
  const input = { query: { kind: 'css', selector: '#secret' } };
  const cases = [
    [{ kind: 'text', target, value: 'Saved' }, 'text of "#button" equals "Saved"'],
    [{ kind: 'visible', target }, '"#button" is visible'],
    [{ kind: 'hidden', target: 'css:#row' }, '"css:#row" is hidden'],
    [{ kind: 'enabled', target, enabled: false }, '"#button" is disabled'],
    [{ kind: 'checked', target, checked: true }, '"#button" is checked'],
    [{ kind: 'value', target: input, value: 'hunter2' }, '"#secret" has the expected value'],
    [{ kind: 'selected', target: input, values: ['hunter2'] }, '"#secret" has the expected selection'],
    [{ kind: 'all', conditions: [{ kind: 'document_ready' }, { kind: 'url', value: 'https://example.test/done' }] }, 'the document is ready and url equals "https://example.test/done"'],
  ];
  for (const [unmet, description] of cases) {
    const latest = timedOut('type', 'Timeout: Action deadline exceeded during verification', 'acknowledged');
    await assert.rejects(failingPage(latest).type('#secret', 'hunter2', { operationId: id, expect: unmet }), (error) => {
      assert.equal(error.message, `type "#secret" was dispatched, but its expectation (${description}) was not met within 30000 ms. The action was not rolled back; inspect the page before deciding what to do next.`);
      assert.doesNotMatch(error.message, /hunter2/);
      return true;
    });
  }
  const refused = record({
    action: 'navigate', state: 'finished', outcome: 'outcome_unknown', finished_at_ms: 30, error_code: 'action_failed',
    error: { code: 'action_failed', message: 'Navigation error: net::ERR_CONNECTION_REFUSED', retryable: false },
    receipt: receipt({ action: 'navigate', outcome: 'outcome_unknown', verification: null }),
  });
  await assert.rejects(failingPage(refused).goto('https://user:pw@example.test/login?token=hunter2#frag', { operationId: id }), (error) => {
    assert.equal(error.code, 'action_failed');
    assert.equal(error.message, 'navigate "https://example.test/login" was dispatched and failed: Navigation error: net::ERR_CONNECTION_REFUSED. The action was not rolled back; inspect the page before deciding what to do next.');
    return true;
  });
  const unsupported = record({
    action: 'type', state: 'finished', outcome: 'not_dispatched', finished_at_ms: 30, error_code: 'unsupported_input',
    error: { code: 'unsupported_input', message: 'unsupported_input: target does not support this input action', retryable: false },
    receipt: receipt({ action: 'type', outcome: 'not_dispatched', dispatch: 'not_sent', verification: null }),
  });
  await assert.rejects(failingPage(unsupported).type('#date', 'x', { operationId: id, expect }), (error) => {
    assert.equal(error.message, 'type "#date" failed: unsupported_input: target does not support this input action. The page received no input.');
    return true;
  });
});

test('unknown action options are refused before any request and name the valid options', async () => {
  let sent = 0;
  const page = new Page({ invoke: async () => { sent++; return completed(); } }, 'tab');
  for (const [run, pattern] of [
    [() => page.fill('#input', 'value', { operationId: id, timeout_ms: 2_000 }), /Unknown action option "timeout_ms"; did you mean "timeoutMs"\? Valid options: operationId, signal, expect, timeoutMs, missingTargetMs, destination, waitForTarget, inputMode\./],
    [() => page.click('#button', { operationId: id, expect, inputMode: 'human' }), /Unknown action option "inputMode"\. Valid options: operationId, signal, expect, timeoutMs, missingTargetMs, destination, waitForTarget\./],
    [() => page.goto('https://example.com', { operationId: id, exact: true }), /Unknown action option "exact"/],
    [() => page.click('#button', { operationId: id, expct: expect }), /Unknown action option "expct"\./],
    [() => page.perform({ kind: 'history', delta: 0 }, { operationId: id, wait_for_target: false }), /Unknown action option "wait_for_target"; did you mean "waitForTarget"\?/],
    [() => page.click('#button', { operationId: id, actionOptions: { expect } }), /actionOptions was removed in 0\.31\.0/],
  ]) {
    await assert.rejects(run(), (error) => {
      assert.ok(error instanceof ConfigurationError);
      assert.equal(error.code, 'Configuration');
      assert.equal(error.requestState, 'not_sent');
      assert.equal(error.operationId, id);
      assert.match(error.message, pattern);
      return true;
    });
  }
  assert.equal(sent, 0);
  await page.fill('#input', 'value', { operationId: id, destination: 'current', expect: null, timeoutMs: 5, waitForTarget: true });
  assert.equal(sent, 1);
});

test('evaluate and execute send a function as its source and keep strings and arguments unchanged', async () => {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push({ method, params, options });
    return 5;
  } }, 'tab');
  const add = (a, b) => a + b;
  async function named(value) { return value; }
  assert.equal(await page.evaluate(add, [2, 3], { timeoutMs: 9 }), 5);
  await page.evaluate(named, ['x']);
  await page.evaluate('()=>1');
  await page.execute(() => { globalThis.touched = true; });
  await page.execute('()=>{}', [1]);
  assert.deepEqual(calls.map(call => call.method), ['eval', 'eval', 'eval', 'exec', 'exec']);
  assert.deepEqual(calls[0].params, { pageId: 'tab', code: '(a, b) => a + b', function: true, arguments: [2, 3] });
  assert.deepEqual(calls[0].options, { timeoutMs: 9 });
  assert.equal(calls[1].params.code, 'async function named(value) { return value; }');
  assert.deepEqual(calls[2].params, { pageId: 'tab', code: '()=>1', function: true, arguments: [] });
  assert.equal(calls[3].params.code, '() => { globalThis.touched = true; }');
  assert.deepEqual(calls[4].params, { pageId: 'tab', code: '()=>{}', function: true, arguments: [1] });
  for (const run of [() => page.evaluate(Math.max), () => page.execute(add.bind(null, 1))]) {
    await assert.rejects(run(), error => error instanceof ConfigurationError && error.requestState === 'not_sent' && /native and bound functions/.test(error.message));
  }
  assert.equal(calls.length, 5);
});

test('rejections from every layer carry the frame of the code that made the call', async () => {
  const here = import.meta.filename;
  const later = error => new Promise((resolve, reject) => { setTimeout(() => reject(error()), 1); });
  const failing = new Page({ invoke: (method) => later(() => method === 'operations.wait'
    ? new TransportError('DeadlineExceeded', 'late wait', { requestState: 'may_have_been_sent' })
    : new ServerOperationError({ code: 'ElementNotFound', message: 'Element not found: #missing' }, { requestState: 'acknowledged' })) }, 'tab');
  const waiting = new Page({ invoke: (method) => method === 'actions.perform'
    ? Promise.resolve(record())
    : later(() => new TransportError('DeadlineExceeded', 'late wait', { requestState: 'may_have_been_sent' })) }, 'tab');
  const settled = call => new Promise(resolve => { call.then(resolve, resolve); });
  for (const [code, call] of [
    ['ElementNotFound', () => failing.getText('#missing')],
    ['ElementNotFound', () => failing.ops.getText({ selector: '#missing' })],
    ['ElementNotFound', () => failing.fill('#missing', 'x')],
    ['ElementNotFound', () => failing.operation(id).get()],
    ['DeadlineExceeded', () => waiting.click('#button', { operationId: id, expect })],
    ['action_timeout', () => failingPage(timedOut('fill', 'Timeout: Action deadline exceeded during preparation: target not found')).fill('#missing', 'x', { operationId: id })],
    ['Configuration', () => failing.fill('#input', 'x', { timeout_ms: 1 })],
    ['expectation_required', () => failing.click('#button')],
  ]) {
    const error = await settled(call());
    assert.equal(error.code, code);
    assert.ok(error.stack.split('\n').slice(1).some(frame => frame.includes(here)), `${code} stack has no caller frame:\n${error.stack}`);
    assert.doesNotMatch(error.stack, /eokaTracedCall/);
  }
});

const dialogStep = 'Call page.ops.dialogAccept() or page.ops.dialogDismiss() on this page to close the dialog.';
const navigationStep = 'Keep waiting, for example with page.ops.wait({ url, timeout }), or abandon the load: page.goto(url) navigates again and page.ops.reload() returns to the page that is still displayed.';
const frozenStep = 'Give the page time to settle; if it stays frozen, continue in a new tab with browser.newPage(url). After Browser.connect, page.ops.dialogDismiss() clears a dialog that was already open when the browser was attached.';
const inspect = 'The action was not rolled back; inspect the page before deciding what to do next.';

function blockedWire(code, detailCode, message, blocker) {
  return { code, message, data: { detail: { code: detailCode, message, retryable: false, hint: 'Run `dialog.accept` or `dialog.dismiss`, then `agent.observe`.', context: { action_status: 'not_attempted' } }, ...(blocker === undefined ? {} : { blocker }) } };
}

function blockedRecord(action, code, message, dispatch = 'acknowledged') {
  const outcome = dispatch === 'not_sent' ? 'not_dispatched' : 'outcome_unknown';
  return record({
    action, state: 'finished', outcome, finished_at_ms: 30, error_code: code,
    error: { code, message, retryable: false, hint: 'Run `dialog.accept` or `dialog.dismiss`, then `agent.observe`. Do not repeat the interrupted command blindly: its page effects may already have happened.', context: { operation_id: id, action_status: dispatch === 'not_sent' ? 'not_attempted' : 'may_have_executed' } },
    receipt: receipt({ action, outcome, dispatch, verification: null }),
  });
}

test('reads on a blocked tab keep the server text, add the Node next step and expose the blocker', async () => {
  const here = import.meta.filename;
  const later = error => new Promise((resolve, reject) => { setTimeout(() => reject(error()), 1); });
  const settled = call => new Promise(resolve => { call.then(resolve, resolve); });
  const dialog = blockedWire('DialogOpen', 'dialog_open',
    'A JavaScript confirm dialog is open on this tab ("Delete it?"). Chrome answers no page commands until the dialog is accepted or dismissed, so `title` was not started.',
    { kind: 'dialog', dialogType: 'confirm', message: 'Delete it?', url: 'https://example.test/list', elapsedMs: 1234 });
  const pending = blockedWire('NavigationPending', 'navigation_pending',
    'This tab has been waiting 6.5 s for a response from https://example.test/slow. Chrome answers no page commands until that navigation commits or is abandoned, so `title` was not started.',
    { kind: 'navigation', url: 'https://example.test/slow', elapsedMs: 6500 });
  const frozen = blockedWire('PageUnresponsive', 'page_unresponsive',
    "`title` got no answer from the page within 5 s. No dialog or pending navigation is known, so the page's main thread is busy or frozen.");
  for (const [wire, step] of [[dialog, dialogStep], [pending, navigationStep], [frozen, frozenStep]]) {
    const page = new Page({ invoke: () => later(() => new ServerOperationError(wire, { requestId: 4, requestState: 'acknowledged' })) }, 'tab');
    for (const read of [() => page.title(), () => page.evaluate(() => 1), () => page.getText('h1'), () => page.exists('h1'), () => page.ops.text()]) {
      const error = await settled(read());
      assert.ok(error instanceof EokaError);
      assert.ok(error instanceof ServerOperationError);
      assert.equal(error.class, wire.code);
      assert.equal(error.code, wire.data?.detail?.code ?? wire.code);
      assert.equal(error.message, `${wire.message} ${step}`);
      assert.equal(error.serverMessage, wire.message);
      assert.equal(error.data, wire.data);
      assert.deepEqual(error.blocker, wire.data.blocker);
      assert.equal(error.requestState, 'acknowledged');
      assert.ok(error.stack.split('\n').slice(1).some(frame => frame.includes(here)), `${wire.code} stack has no caller frame:\n${error.stack}`);
    }
  }
  const error = await settled(new Page({ invoke: () => later(() => new ServerOperationError(dialog)) }, 'tab').title());
  assert.match(error.message, /dialog/i);
  assert.match(error.message, /Delete it\?/);
  assert.match(error.message, /dialogAccept|dialogDismiss/);
  assert.equal(error.blocker.kind, 'dialog');
  assert.equal(error.blocker.dialogType, 'confirm');
  const stalled = await settled(new Page({ invoke: () => later(() => new ServerOperationError(pending)) }, 'tab').title());
  assert.match(stalled.message, /https:\/\/example\.test\/slow/);
  assert.match(stalled.message, /page\.goto/);
  assert.equal(stalled.blocker.url, 'https://example.test/slow');
});

test('an action whose input opened a dialog says it was dispatched and how to clear the dialog', async () => {
  const serverText = 'A JavaScript confirm dialog is open on this tab ("Delete it?"). Chrome answers no page commands until the dialog is accepted or dismissed, so `click` returned without a result.';
  for (const [dispatch, wording] of [['acknowledged', 'was dispatched'], ['may_have_been_sent', 'may have been dispatched']]) {
    const latest = blockedRecord('click', 'dialog_open', serverText, dispatch);
    await assert.rejects(failingPage(latest).click('#delete', { operationId: id, expect }), (error) => {
      assert.ok(error instanceof OperationError);
      assert.equal(error.code, 'dialog_open');
      assert.equal(error.message, `click "#delete" ${wording}, then a dialog blocked the page before the result could be verified. ${serverText} ${dialogStep} ${inspect}`);
      assert.match(error.message, /dialog/i);
      assert.match(error.message, /dispatched|was sent/i);
      assert.match(error.message, /dialogAccept|dialogDismiss/);
      assert.doesNotMatch(error.message, /retry|try again|repeat/i);
      assert.deepEqual(error.record, camel(latest));
      assert.deepEqual(error.receipt, camel(latest.receipt));
      assert.equal(error.requestState, 'acknowledged');
      assert.equal(error.cause.code, 'dialog_open');
      assert.equal(error.cause.message, serverText);
      assert.deepEqual(error.cause.data, camel(latest.error));
      assert.equal(error.blocker, undefined);
      return true;
    });
  }
});

test('an action refused because a dialog is already open carries the wire code, the blocker and the next step', async () => {
  const wire = blockedWire('DialogOpen', 'dialog_open',
    'A JavaScript alert dialog is open on this tab ("Saved"). Chrome answers no page commands until the dialog is accepted or dismissed, so `actions.perform` was not started.',
    { kind: 'dialog', dialogType: 'alert', message: 'Saved', url: 'https://example.test/', elapsedMs: 40 });
  const source = new ServerOperationError(wire, { requestId: 9, requestState: 'acknowledged' });
  let sent = 0;
  const page = new Page({ invoke: async () => { sent++; throw source; } }, 'tab');
  await assert.rejects(page.fill('#name', 'Ada', { operationId: id }), (error) => {
    assert.ok(error instanceof OperationError);
    assert.equal(error.code, 'dialog_open');
    assert.equal(error.class, 'DialogOpen');
    assert.equal(error.message, `${wire.message} ${dialogStep}`);
    assert.deepEqual(error.blocker, wire.data.blocker);
    assert.equal(error.data, wire.data);
    assert.equal(error.cause, source);
    assert.equal(error.operationId, id);
    return true;
  });
  assert.equal(sent, 1);
});

for (const [name, run, latest, expected] of [
  ['a navigation that got no response', page => page.goto('https://example.test/slow?token=hunter2', { operationId: id, timeoutMs: 3_000 }),
    blockedRecord('navigate', 'navigation_timeout', 'No response from https://example.test/slow after 3.0 s. The pending load was stopped, so the tab still shows the page it had before and accepts commands.'),
    'navigate "https://example.test/slow" was dispatched, but the navigation got no response. No response from https://example.test/slow after 3.0 s. The pending load was stopped, so the tab still shows the page it had before and accepts commands. Allow more time if the site is slow (timeoutMs on page.goto), or check the URL, network and proxy.'],
  ['an action interrupted by a pending navigation', page => page.click('#next', { operationId: id, expect }),
    blockedRecord('click', 'navigation_pending', 'This tab has been waiting 6.5 s for a response from https://example.test/slow. Chrome answers no page commands until that navigation commits or is abandoned, so `click` returned without a result.'),
    `click "#next" was dispatched, then a pending navigation blocked the page before the result could be verified. This tab has been waiting 6.5 s for a response from https://example.test/slow. Chrome answers no page commands until that navigation commits or is abandoned, so \`click\` returned without a result. ${navigationStep} ${inspect}`],
  ['an action refused by a pending navigation', page => page.fill('#name', 'Ada', { operationId: id }),
    blockedRecord('fill', 'navigation_pending', 'This tab has been waiting 6.5 s for a response from https://example.test/slow. Chrome answers no page commands until that navigation commits or is abandoned, so `fill` was not started', 'not_sent'),
    `fill "#name" could not start because the page is waiting on a navigation. This tab has been waiting 6.5 s for a response from https://example.test/slow. Chrome answers no page commands until that navigation commits or is abandoned, so \`fill\` was not started. ${navigationStep} The page received no input.`],
  ['an action on a page that stopped answering', page => page.click('#busy', { operationId: id, expect }),
    blockedRecord('click', 'page_unresponsive', "`click` timed out and the page does not answer a liveness probe. No dialog or pending navigation is known, so the page's main thread is busy or frozen."),
    `click "#busy" was dispatched, then the page stopped answering before the result could be verified. \`click\` timed out and the page does not answer a liveness probe. No dialog or pending navigation is known, so the page's main thread is busy or frozen. ${frozenStep} ${inspect}`],
  ['an action refused because a dialog is open', page => page.hover('#menu', { operationId: id }),
    blockedRecord('hover', 'dialog_open', 'A JavaScript alert dialog is open on this tab ("Saved"). Chrome answers no page commands until the dialog is accepted or dismissed, so `hover` was not started.', 'not_sent'),
    `hover "#menu" could not start because a dialog is open on the page. A JavaScript alert dialog is open on this tab ("Saved"). Chrome answers no page commands until the dialog is accepted or dismissed, so \`hover\` was not started. ${dialogStep} The page received no input.`],
]) {
  test(`${name} gets its own sentence, the server text and a Node next step`, async () => {
    await assert.rejects(run(failingPage(latest)), (error) => {
      assert.ok(error instanceof OperationError);
      assert.equal(error.code, latest.error_code);
      assert.equal(error.message, expected);
      assert.doesNotMatch(error.message, /retry|try again|hunter2/i);
      assert.deepEqual(error.record, camel(latest));
      assert.deepEqual(error.receipt, camel(latest.receipt));
      assert.equal(error.cause.message, latest.error.message);
      return true;
    });
  });
}

test('a blocker passed in error details wins over one found in the data', () => {
  const blocker = { kind: 'navigation', elapsedMs: 10 };
  assert.equal(new EokaError('NavigationPending', 'pending', { blocker, data: { blocker: { kind: 'dialog', dialogType: 'alert', message: 'x', url: 'about:blank', elapsedMs: 1 } } }).blocker, blocker);
  assert.equal(new EokaError('Internal', 'no blocker', { data: { blocker: { kind: 'other' } } }).blocker, undefined);
  assert.equal(new EokaError('Internal', 'no data').blocker, undefined);
});

test('canonical locator identity and intrinsic conveniences remain unchanged', async () => {
  const locator = { query: { kind: 'role', role: 'button' }, frameId: 'frame', index: 2 };
  const wire = { query: { kind: 'role', role: 'button' }, frame_id: 'frame', index: 2 };
  const actions = [];
  const page = new Page({ invoke: async (method, params) => {
    assert.equal(method, 'actions.perform');
    actions.push(params.action);
    return completed({ id: params.operation_id });
  } }, 'tab');
  await page.fill(locator, 'text');
  await page.select('#select', ['a', 'b']);
  await page.hover(locator);
  assert.deepEqual(actions[0].target, wire);
  assert.deepEqual(actions[1], { kind: 'select', target: { query: { kind: 'css', selector: '#select' } }, values: ['a', 'b'] });
  assert.deepEqual(actions[2].target, wire);
  await assert.rejects(page.hover(wire), (error) => error.requestState === 'not_sent' && /takes frameId, not frame_id/.test(error.message));
  await assert.rejects(page.do({ kind: 'fill', target: '#a', value: 'x', input_mode: 'bulk' }), (error) => /takes inputMode, not input_mode/.test(error.message));
});

test('cancel returns its actual record, which can still be running and unknown', async () => {
  const latest = record({ dispatch_intent: true, outcome: 'outcome_unknown' });
  const operation = new Operation({ invoke: async (method, params, options) => {
    assert.equal(method, 'operations.cancel');
    assert.deepEqual(params, { id });
    assert.equal(options.operationId, id);
    return latest;
  } }, id);
  assert.deepEqual(await operation.cancel(), camel(latest));
  assert.deepEqual(operation.record, camel(latest));
});

test('agent step fixes a durable operation ID before dispatch and never replays lost responses', async () => {
  let operationId;
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push(method);
    if (method === 'agent.step') {
      operationId = params.operation_id;
      assert.equal(options.operationId, operationId);
      assert.equal(params.mode, 'explore');
      throw new TransportError('EOF', 'lost agent response', { requestState: 'may_have_been_sent' });
    }
    return { ...completed(), id: params.id };
  } }, 'tab');
  await assert.rejects(page.step({ kind: 'click', target: '@control' }, { mode: 'explore' }), (error) => {
    assert.equal(error.operationId, operationId);
    assert.equal(error.code, 'EOF');
    return true;
  });
  assert.equal((await page.operation(operationId).get()).id, operationId);
  assert.deepEqual(calls, ['agent.step', 'operations.get']);
});

test('fetch reads the catalog fetch result, keeps opaque bodies and refuses truncated or binary ones', async () => {
  const replies = [
    { url: 'https://a.test/', status: 302, statusText: '', type: 'opaqueredirect', redirected: false, headers: {}, body: '', truncated: false, bytesRead: 0, bodyOmitted: 'opaque' },
    { url: 'https://a.test/', status: 200, statusText: 'OK', type: 'basic', redirected: false, headers: {}, body: 'x', truncated: true, bytesRead: 1, bodyOmitted: null },
    { url: 'https://a.test/', status: 200, statusText: 'OK', type: 'basic', redirected: false, headers: {}, body: '', truncated: false, bytesRead: 0, bodyOmitted: 'binary' },
  ];
  const calls = [];
  const page = new Page({ invoke: async (method, params) => {
    calls.push({ method, params });
    return replies.shift();
  } }, 'tab');
  assert.deepEqual(await page.fetch('https://a.test/', { redirect: 'manual' }), { url: 'https://a.test/', status: 302, ok: false, headers: {}, body: '' });
  await assert.rejects(page.fetch('https://a.test/'), error => error.code === 'fetch_body_truncated' && error.class === 'MessageTooLarge');
  await assert.rejects(page.fetch('https://a.test/'), error => error.code === 'fetch_binary_body' && error.class === 'InvalidParams');
  assert.deepEqual(calls[0], { method: 'fetch', params: { redirect: 'manual', pageId: 'tab', url: 'https://a.test/', max_body: 16777216 } });
});

test('evaluation preserves dynamic JSON and propagates canonical non-JSON errors', async () => {
  let value;
  const unsupported = new ProtocolError('result is not JSON');
  const page = new Page({ invoke: async (method, params) => {
    assert.equal(method, 'eval');
    assert.equal(params.pageId, 'tab');
    if (params.code === 'unsupported') throw unsupported;
    return value;
  } }, 'tab');
  for (value of [null, false, 42, 'text', [1, null], { nested: { value: true } }]) {
    assert.equal(await page.evaluate('expression'), value);
  }
  await assert.rejects(page.evaluate('unsupported'), (error) => error === unsupported);
});

test('read wrappers decode canonical state and PNG bytes while raw invoke remains typed escape hatch', async () => {
  const state = { url: 'https://example.test', userAgent: 'test', localStorage: { key: 'value' }, cookies: [
    { name: 'sid', value: '1', domain: 'a.test', path: '/', http_only: true, secure: true, same_site: 'Lax', expires: null, partition_key: { top_level_site: 'https://a.test', has_cross_site_ancestor: false } },
  ] };
  const camelState = { url: 'https://example.test', userAgent: 'test', localStorage: { key: 'value' }, cookies: [
    { name: 'sid', value: '1', domain: 'a.test', path: '/', httpOnly: true, secure: true, sameSite: 'Lax', partitionKey: { topLevelSite: 'https://a.test', hasCrossSiteAncestor: false } },
  ] };
  const png = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const page = new Page({ supports: () => true, hasCapability: name => name === 'screenshotOptions', invoke: async (method) => {
    if (method === 'page.capture_state') return { state };
    if (method === 'screenshot') return { dataBase64: png.toString('base64') };
    if (method === 'get_attribute') return { value: null };
    if (method === 'operations.list') return [completed()];
    throw new Error(`unexpected method ${method}`);
  } }, 'tab');
  assert.deepEqual(await page.captureState(), camelState);
  assert.deepEqual(await page.screenshot(), png);
  assert.equal(await page.getAttribute('#missing', 'attribute'), null);
  assert.equal((await page.invoke('operations.list', {}))[0].id, id);
});

test('page waits send timeoutMs to the server and wait 10s longer locally', async () => {
  const controller = new AbortController();
  const observed = [];
  const page = new Page({ invoke: async (method, params, options) => {
    observed.push({ method, params, options });
    return {};
  } }, 'tab');
  for (const [method, value] of [['waitFor', '#target'], ['waitForVisible', '#target'], ['waitForText', 'ready']]) {
    await page[method](value, { timeoutMs: 25, signal: controller.signal });
  }
  await page.waitUntil({ kind: 'text', target: '#total', value: '42' }, { timeoutMs: 25, signal: controller.signal });
  assert.deepEqual(observed.at(-1).params.expect, { kind: 'text', target: { query: { kind: 'css', selector: '#total' } }, value: '42' });
  assert.deepEqual(observed.find(call => call.params.expect?.kind === 'visible').params.expect.target, { query: { kind: 'css', selector: '#target' } });
  await assert.rejects(page.waitUntil(undefined), /waitUntil needs an expectation/);
  await page.waitFor('#default');
  assert.equal(observed.at(-1).params.timeout, 30_000);
  assert.equal(observed.pop().options.timeoutMs, 40_000);
  await assert.rejects(page.waitFor('#target', { waitTimeoutMs: 25 }), /waitTimeoutMs was removed/);
  for (const call of observed) {
    assert.equal(call.method, 'wait');
    assert.equal(call.params.timeout, 25);
    assert.equal(call.options.timeoutMs, 10_025);
    assert.equal(call.options.signal, controller.signal);
    assert.equal(Object.hasOwn(call.params, 'signal'), false);
    assert.equal(Object.hasOwn(call.options, 'waitTimeoutMs'), false);
  }
});

test('legitimate already-satisfied verified receipts need no dispatched mutation', async () => {
  const latest = completed({ receipt: receipt({ already_satisfied: true, dispatch: 'not_sent' }) });
  const page = new Page({ invoke: async () => latest }, 'tab');
  assert.deepEqual(await page.fill('#input', 'value', { operationId: id }), camel(latest.receipt));
  assert.equal((await new Operation({ invoke: async () => latest }, id).get()).receipt.dispatch, 'not_sent');
});

test('OperationError.uncertain is false only when input surely never landed or the outcome is known', () => {
  assert.equal(new OperationError('Aborted', 'x', id, undefined, { requestState: 'not_sent' }).uncertain, false);
  assert.equal(new OperationError('DeadlineExceeded', 'x', id, undefined, { requestState: 'acknowledged' }).uncertain, true);
  assert.equal(new OperationError('Operation', 'x', id, camel(record({ outcome: 'not_dispatched' })), { requestState: 'acknowledged' }).uncertain, false);
  assert.equal(new OperationError('Operation', 'x', id, camel(record({ outcome: 'outcome_unknown' })), { requestState: 'acknowledged' }).uncertain, true);
});

test('nth and inFrame add index and frameId to any locator', async () => {
  const { nth, inFrame, css, role } = await import('../dist/index.js');
  assert.deepEqual(nth('li', 2), { query: { kind: 'css', selector: 'li' }, index: 2 });
  assert.deepEqual(inFrame(nth(role('button', { name: 'Save' }), 0), 'F1'), { query: { kind: 'role', role: 'button', name: 'Save' }, index: 0, frameId: 'F1' });
  assert.deepEqual(inFrame(css('#a'), 'F2'), { query: { kind: 'css', selector: '#a' }, frameId: 'F2' });
  assert.throws(() => nth('li', -1), ConfigurationError);
});

test('observe, step, frames and tabs return camelCase records', async () => {
  const wireObservation = {
    observation_id: 'o1', tab_id: 'tab', total_controls: 1, next_cursor: 'c2', truncated: false, warnings: [],
    tabs: [{ id: 'tab', selected: true, title: 'T', url: 'https://a.test/' }],
    page: { tab_id: 'tab', ready_state: 'complete', url: 'https://a.test/', title: 'T', headings: [], messages: [], text_excerpt: 'hi', truncated: false },
    controls: [{ target: 'role:button:Go', role: 'button', name: 'Go', focused: false, editable: false, readonly: false, required: false, invalid: false, disabled: false, validation_message: null }],
  };
  const page = new Page({ invoke: async (method) => {
    if (method === 'agent.observe') return wireObservation;
    if (method === 'agent.step') return { operation_id: id, status: 'verified_complete', operation: record({ state: 'finished', outcome: 'verified_complete' }), observation: wireObservation };
    if (method === 'frames') return [{ id: 'F1', url: 'https://a.test/', name: null }];
    throw new Error(method);
  } }, 'tab');
  const observation = await page.observe();
  assert.equal(observation.nextCursor, 'c2');
  assert.equal(observation.totalControls, 1);
  assert.equal(observation.page.textExcerpt, 'hi');
  assert.equal(observation.page.readyState, 'complete');
  assert.equal('validationMessage' in observation.controls[0], false);
  const step = await page.step({ kind: 'click', target: 'role:button:Go' }, { operationId: id, mode: 'explore' });
  assert.equal(step.operationId, id);
  assert.equal(step.operation.startedAtMs, 10);
  assert.equal(step.observation.tabId, 'tab');
  assert.deepEqual(await page.frames(), [{ id: 'F1', url: 'https://a.test/' }]);
});

test('perform accepts null options', async () => {
  const page = new Page({ invoke: async () => record({ state: 'running', outcome: 'outcome_unknown' }) }, 'tab');
  const operation = await page.perform({ kind: 'history', delta: 0 }, null);
  assert.ok(operation.id);
});

test('fetchBounded, restoreState, setViewport, clickShadow and evaluateRaw send their wire params', async () => {
  const calls = [];
  const replies = {
    fetch: { url: 'https://a.test/x', status: 200, statusText: 'OK', type: 'basic', redirected: false, headers: {}, body: 'he', truncated: true },
    'page.restore_state': {},
    emulate: {},
    click_shadow: { frame_id: 'F1', selector: '#go', x: 4, y: 5 },
    eval: { a: 1 },
  };
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return replies[method]; } }, 'tab');
  const bounded = await page.fetchBounded('https://a.test/x', { maxBytes: 2, redirect: 'manual' });
  assert.equal(bounded.truncated, true);
  await page.restoreState({ url: 'https://a.test/', userAgent: 'UA', cookies: [{ name: 'sid', value: '1', domain: 'a.test', path: '/', httpOnly: true, secure: false, sameSite: 'Lax' }] });
  await assert.rejects(page.restoreState({ url: 'https://a.test/', userAgent: 'UA', cookies: [{ name: 'sid', value: '1', domain: 'a.test', path: '/', http_only: true, secure: false }] }), /camelCase/);
  await page.setViewport({ width: 800, height: 600, deviceScaleFactor: 2 });
  assert.deepEqual(await page.clickShadow('#go', { frameId: 'F1', timeoutMs: 3000 }), { frameId: 'F1', selector: '#go', x: 4, y: 5 });
  assert.deepEqual(await page.evaluateRaw('({a:1})'), { a: 1 });
  assert.deepEqual(calls.map(call => [call.method, call.params]), [
    ['fetch', { pageId: 'tab', url: 'https://a.test/x', redirect: 'manual', max_body: 2 }],
    ['page.restore_state', { pageId: 'tab', state: { url: 'https://a.test/', userAgent: 'UA', cookies: [{ name: 'sid', value: '1', domain: 'a.test', path: '/', http_only: true, secure: false, same_site: 'Lax' }] } }],
    ['emulate', { pageId: 'tab', width: 800, height: 600, dpr: 2, desktop: true }],
    ['click_shadow', { pageId: 'tab', selector: '#go', frame_id: 'F1', timeout_ms: 3000 }],
    ['eval', { pageId: 'tab', code: '({a:1})', raw: true, json: true }],
  ]);
  const bare = new Page({ invoke: async () => 'body' }, 'tab');
  await assert.rejects(bare.fetch('https://a.test/'), ProtocolError);
});

test('do runs any action verified and refuses null-safe options', async () => {
  const calls = [];
  const done = record({ state: 'finished', outcome: 'verified_complete', receipt: { action: 'navigate', outcome: 'verified_complete', dispatch: 'acknowledged', target_id: 'tab', already_satisfied: false, cleanup_pending: false, elapsed_ms: 1, started_at_ms: 1, finished_at_ms: 2, preparation_may_have_executed: true } });
  const page = new Page({ invoke: async (method, params) => { calls.push({ method, params }); return done; } }, 'tab');
  const receipt = await page.do({ kind: 'navigate', url: 'https://a.test/', referrer: 'https://r.test/' }, { operationId: id });
  assert.equal(receipt.outcome, 'verified_complete');
  assert.deepEqual(calls[0].params.action, { kind: 'navigate', url: 'https://a.test/', referrer: 'https://r.test/' });
  await page.do({ kind: 'history', delta: 0 }, null);
  await assert.rejects(page.do({ kind: 'click', target: 'css:#a' }), error => error.code === 'expectation_required');
});

test('read and extract send their own options as params and only call options to the client', async () => {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => {
    calls.push({ method, params, options });
    return method === 'read' ? { text: 't', url: 'u', title: 'x', truncated: false } : { groups: [], url: 'u', truncated: false };
  } }, 'tab');
  await page.read({ maxChars: 80, selector: 'main', timeoutMs: 5000 });
  await page.extract({ maxRows: 3, full: true });
  assert.deepEqual(calls[0].params, { pageId: 'tab', selector: 'main', max_chars: 80 });
  assert.deepEqual(calls[0].options, { timeoutMs: 5000 });
  assert.deepEqual(calls[1].params, { pageId: 'tab', full: true, max_rows: 3 });
  assert.deepEqual(calls[1].options, {});
});
