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
    for (const actionOptions of [undefined, {}, { expect: null }]) {
      await assert.rejects(page[name](...args, { operationId: id, actionOptions }), (error) => {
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
  await page.clickText('Sign in', { actionOptions: { expect }, operationId: id });
  await page.clickText('Sign in', { exact: true, actionOptions: { expect } });
  await page.humanClick('#button', { actionOptions: { expect } });
  await page.humanClick(role, { actionOptions: { expect } });
  await page.humanClickText('Next', { exact: false, actionOptions: { expect } });
  await page.humanFill('#name', 'Ada');
  await page.humanFill(role, 'Lovelace', { actionOptions: { timeout_ms: 90_000 } });
  assert.ok(calls.every(call => call.method === 'actions.perform' && call.params.pageId === 'tab'));
  assert.equal(calls[0].params.operation_id, id);
  assert.equal(calls[0].options.operationId, id);
  assert.deepEqual(calls.map(call => call.params.action), [
    { kind: 'click', target: { query: { kind: 'text', text: 'Sign in' } } },
    { kind: 'click', target: { query: { kind: 'text', text: 'Sign in', exact: true } } },
    { kind: 'click', target: { query: { kind: 'css', selector: '#button' } }, human: true },
    { kind: 'click', target: role, human: true },
    { kind: 'click', target: { query: { kind: 'text', text: 'Next', exact: false } }, human: true },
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

test('solveCaptcha maps camelCase options to the wire, keeps call options local and decodes the injection', async () => {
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
      websiteURL: 'https://example.com/login', websiteKey: 'site', enterprisePayload: { s: 'token' }, apiDomain: 'recaptcha.net', callback: 'onSolved',
    }, { timeoutMs: 180_000, operationId: id }],
    ['page.solve_captcha', {
      pageId: 'tab', apiKey: 'key', captchaMode: 'anti_captcha_proxyless', captchaType: 'recaptcha_v2_enterprise',
      websiteURL: 'https://example.com/', websiteKey: 'site',
    }, {}],
  ]);
});

test('solveCaptcha omits a missing solver user agent', async () => {
  const { page } = recordingPage(() => ({ injection: { kind: 'recaptcha', updated_count: 0, created: [], callbacks: [], errors: ['none'], solverUserAgent: null } }));
  const solved = await page.solveCaptcha({ apiKey: 'key', websiteUrl: 'https://example.com/', websiteKey: 'site' });
  assert.equal('solverUserAgent' in solved, false);
});
