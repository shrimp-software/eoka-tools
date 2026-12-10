import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Page } from '../dist/page.js';
import { OperationError } from '../dist/operations.js';

const id = 'bb4bb8d9-5e7b-4f21-8c3e-50d0722272b1';
const expect = { kind: 'visible', target: { query: { kind: 'css', selector: '#done' } } };

function completed(operationId) {
  return {
    id: operationId, action: 'click', dispatch_intent: true, preparation_intent: false,
    runtime_id: 'runtime', started_at_ms: 10, state: 'finished', outcome: 'verified_complete', target_id: 'tab',
    receipt: {
      action: 'click', already_satisfied: false, cleanup_pending: false, dispatch: 'acknowledged', elapsed_ms: 10,
      finished_at_ms: 20, outcome: 'verified_complete', preparation_may_have_executed: false, started_at_ms: 10,
      target_id: 'tab', verification: 'visible',
    },
  };
}

function recordingPage(result = params => completed(params.operation_id)) {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return result(params, method); } }, 'tab');
  return { page, calls };
}

for (const [name, args] of [['clickText', ['Sign in']], ['humanClick', ['#button']], ['humanClickText', ['Sign in']]]) {
  test(`${name} refuses a missing expectation before any request`, async () => {
    const { page, calls } = recordingPage();
    for (const options of [{}, { expect: undefined }, { expect: null }]) {
      await assert.rejects(page[name](...args, { operationId: id, ...options }), (error) => {
        assert.ok(error instanceof OperationError);
        assert.equal(error.code, 'expectation_required');
        assert.equal(error.operationId, id);
        assert.equal(error.requestState, 'not_sent');
        return true;
      });
    }
    assert.equal(calls.length, 0);
  });
}

test('text and human conveniences send the same actions as the Go SDK and keep operation ids', async () => {
  const { page, calls } = recordingPage();
  const role = { query: { kind: 'role', role: 'button' }, index: 1 };
  await page.clickText('Sign in', { expect, operationId: id });
  await page.clickText('Sign in', { exact: true, expect });
  await page.humanClick('#button', { expect });
  await page.humanClick(role, { expect });
  await page.humanClickText('Next', { exact: false, expect });
  await page.humanFill('#name', 'Ada');
  await page.humanFill(role, 'Lovelace', { timeoutMs: 90_000 });
  assert.ok(calls.every(call => call.method === 'actions.perform' && call.params.pageId === 'tab'));
  assert.equal(calls[0].params.operation_id, id);
  assert.equal(calls[0].options.operationId, id);
  assert.deepEqual(calls.map(call => call.params.action), [
    { kind: 'click', target: { query: { kind: 'text', text: 'Sign in' } } },
    { kind: 'click', target: { query: { kind: 'text', text: 'Sign in', exact: true } } },
    { kind: 'click', target: { query: { kind: 'css', selector: '#button' } }, pace: 'human' },
    { kind: 'click', target: role, pace: 'human' },
    { kind: 'click', target: { query: { kind: 'text', text: 'Next', exact: false } }, pace: 'human' },
    { kind: 'fill', target: { query: { kind: 'css', selector: '#name' } }, value: 'Ada', input_mode: 'human' },
    { kind: 'fill', target: role, value: 'Lovelace', input_mode: 'human' },
  ]);
  assert.equal(calls[6].params.options.timeout_ms, 90_000);
  assert.ok(!('exact' in calls[1].params.options));
});

test('a human fill that the server cannot verify is a rejection, not a resolved receipt', async () => {
  const { page } = recordingPage(params => ({ ...completed(params.operation_id), outcome: 'outcome_unknown', receipt: undefined, error_code: 'action_timeout' }));
  await assert.rejects(page.humanFill('#name', 'Ada', { operationId: id }), (error) => {
    assert.ok(error instanceof OperationError);
    assert.equal(error.code, 'action_timeout');
    assert.equal(error.operationId, id);
    return true;
  });
});

test('low-level input primitives address this page, default to the left button and pass call options', async () => {
  const { page, calls } = recordingPage(() => 'ok');
  const signal = new AbortController().signal;
  assert.equal(await page.mouseDown(10, 20), undefined);
  await page.mouseMove(11.5, 21.5, { timeoutMs: 500 });
  await page.mouseUp(12, 22, { button: 'right', signal });
  await page.mouseDown(1, 2, { button: 'middle', operationId: id });
  await page.keyDown('Shift');
  await page.keyUp('Shift', { timeoutMs: 250 });
  await page.releaseAllInputs({ timeoutMs: 1000 });
  assert.deepEqual(calls.map(call => [call.method, call.params]), [
    ['mouse.down', { pageId: 'tab', x: 10, y: 20, button: 'left' }],
    ['mouse.move', { pageId: 'tab', x: 11.5, y: 21.5 }],
    ['mouse.up', { pageId: 'tab', x: 12, y: 22, button: 'right' }],
    ['mouse.down', { pageId: 'tab', x: 1, y: 2, button: 'middle' }],
    ['key.down', { pageId: 'tab', key: 'Shift' }],
    ['key.up', { pageId: 'tab', key: 'Shift' }],
    ['release_all_inputs', { pageId: 'tab' }],
  ]);
  assert.deepEqual(calls.map(call => call.options), [{}, { timeoutMs: 500 }, { signal }, { operationId: id }, undefined, { timeoutMs: 250 }, { timeoutMs: 1000 }]);
});

test('solveCaptcha maps camelCase options to the wire, sends timeoutMs as the server budget and decodes the injection', async () => {
  const injection = { kind: 'recaptcha', updated_count: 2, created: ['g-recaptcha-response'], callbacks: ['onSolved'], errors: [], solverUserAgent: 'Solver/1' };
  const { page, calls } = recordingPage(() => ({ injection }));
  const solved = await page.solveCaptcha({
    apiKey: 'key', websiteUrl: 'https://example.com/login', websiteKey: 'site', enterprisePayload: { s: 'token' },
    apiDomain: 'recaptcha.net', callback: 'onSolved', timeoutMs: 180_000, operationId: id,
  });
  assert.deepEqual(solved, { kind: 'recaptcha', updatedCount: 2, created: ['g-recaptcha-response'], callbacks: ['onSolved'], errors: [], solverUserAgent: 'Solver/1' });
  await page.solveCaptcha({ apiKey: 'key', websiteUrl: 'https://example.com/', websiteKey: 'site', captchaMode: 'anti_captcha_proxyless', captchaType: 'recaptcha_v2_enterprise' });
  assert.deepEqual(calls.map(call => [call.method, call.params, call.options]), [
    ['page.solve_captcha', {
      pageId: 'tab', apiKey: 'key', captchaMode: 'anti_captcha_proxyless', captchaType: 'recaptcha_v2_enterprise',
      websiteURL: 'https://example.com/login', websiteKey: 'site', enterprisePayload: { s: 'token' }, apiDomain: 'recaptcha.net', callback: 'onSolved', timeoutMs: 180_000,
    }, { timeoutMs: 190_000, operationId: id }],
    ['page.solve_captcha', {
      pageId: 'tab', apiKey: 'key', captchaMode: 'anti_captcha_proxyless', captchaType: 'recaptcha_v2_enterprise',
      websiteURL: 'https://example.com/', websiteKey: 'site',
    }, {}],
  ]);
  await assert.rejects(page.solveCaptcha({ apiKey: 'key', websiteUrl: 'https://example.com/', websiteKey: 'site', timeoutMs: 600_001 }), /at most 600000/);
});

test('solveCaptcha omits a missing solver user agent', async () => {
  const { page } = recordingPage(() => ({ injection: { kind: 'recaptcha', updated_count: 0, created: [], callbacks: [], errors: ['none'], solverUserAgent: null } }));
  const solved = await page.solveCaptcha({ apiKey: 'key', websiteUrl: 'https://example.com/', websiteKey: 'site' });
  assert.equal('solverUserAgent' in solved, false);
});

test('history, upload, focus, scroll and double click are verified actions with receipts', async () => {
  const { page, calls } = recordingPage();
  const { css, label, role } = await import('../dist/locators.js');
  await page.back();
  await page.forward();
  await page.reload();
  await page.upload(label('Avatar'), '/tmp/a.png');
  await page.focus('#q');
  await page.scrollIntoView(role('contentinfo'));
  const receipt = await page.doubleClick(css('#row'), { expect: { kind: 'visible', target: '#editor' } });
  assert.equal(receipt.outcome, 'verified_complete');
  assert.deepEqual(calls.map(call => call.params.action), [
    { kind: 'history', delta: -1 },
    { kind: 'history', delta: 1 },
    { kind: 'history', delta: 0 },
    { kind: 'upload', target: { query: { kind: 'label', text: 'Avatar' } }, files: ['/tmp/a.png'] },
    { kind: 'focus', target: { query: { kind: 'css', selector: '#q' } } },
    { kind: 'scroll_into_view', target: { query: { kind: 'role', role: 'contentinfo' } } },
    { kind: 'click', target: { query: { kind: 'css', selector: '#row' } }, count: 'double' },
  ]);
  assert.deepEqual(calls[6].params.options.expect, { kind: 'visible', target: { query: { kind: 'css', selector: '#editor' } } });
});

test('a string expectation target is a CSS selector, inside all() too', async () => {
  const { page, calls } = recordingPage();
  await page.click('#save', { expect: { kind: 'all', conditions: [{ kind: 'text', target: 'label:first-child', value: 'Saved' }, { kind: 'url', value: '/done', contains: true }] } });
  assert.deepEqual(calls[0].params.options.expect, {
    kind: 'all',
    conditions: [
      { kind: 'text', target: { query: { kind: 'css', selector: 'label:first-child' } }, value: 'Saved' },
      { kind: 'url', value: '/done', contains: true },
    ],
  });
});

test('isEokaError matches a failure by its class or its detail code', async () => {
  const { EokaError, ServerOperationError, isEokaError } = await import('../dist/errors.js');
  const blocked = new ServerOperationError({ code: 'DialogOpen', message: 'an alert is open', data: { detail: { code: 'dialog_open', message: 'an alert is open' } } });
  assert.equal(blocked.code, 'dialog_open');
  assert.equal(blocked.class, 'DialogOpen');
  assert.match(blocked.hint, /./);
  assert.ok(isEokaError(blocked, 'DialogOpen'));
  assert.ok(isEokaError(blocked, 'dialog_open'));
  assert.ok(!isEokaError(blocked, 'timeout'));
  const { page } = recordingPage(params => ({ ...completed(params.operation_id), outcome: 'outcome_unknown', error_code: 'action_timeout', error: { code: 'action_timeout', message: 'late' }, receipt: null }));
  await assert.rejects(page.focus('#q'), error => isEokaError(error, 'action_timeout') && error.code === 'action_timeout');
  const configuration = new EokaError('Configuration', 'bad');
  assert.equal(configuration.code, 'Configuration');
  assert.equal(configuration.class, 'Configuration');
  assert.equal(configuration.hint, undefined);
});

test('action options are flat and expectation builders produce the wire shape', async () => {
  const { page, calls } = recordingPage();
  const { expectAll, expectText, expectURLContains, expectChecked } = await import('../dist/expectations.js');
  const { label } = await import('../dist/locators.js');
  await page.click('#save', { expect: expectAll(expectURLContains('/done'), expectText('#status', 'Saved'), expectChecked(label('Agree'))), timeoutMs: 4_000, missingTargetMs: 1_000, destination: 'current_or_new', waitForTarget: false });
  assert.deepEqual(calls[0].params.options, {
    expect: { kind: 'all', conditions: [
      { kind: 'url', value: '/done', contains: true },
      { kind: 'text', target: { query: { kind: 'css', selector: '#status' } }, value: 'Saved' },
      { kind: 'checked', target: { query: { kind: 'label', text: 'Agree' } }, checked: true },
    ] },
    timeout_ms: 4_000, missing_target_ms: 1_000, destination: 'current_or_new', wait_for_target: false,
  });
  assert.equal(calls[0].options.timeoutMs, 14_000);
});
