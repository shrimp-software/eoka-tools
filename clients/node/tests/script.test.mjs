import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Page } from '../dist/page.js';
import { EokaError, ScriptRunError, isEokaError } from '../dist/index.js';

function fakePage(answer) {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return answer(method, params); } }, 'tab');
  return { page, calls };
}

const failed = {
  status: 'outcome_unknown', name: 'Join', total: 3, completed: 1,
  steps: [{ index: 1, action: 'goto', url: 'https://example.test/' }],
  failed_step: {
    index: 2, action: 'click', locator: 'role:button "Join"', operation_id: 'op-2', status: 'outcome_unknown',
    error: { code: 'expectation_failed', message: 'The expected text never appeared' },
  },
  remaining: [{ index: 3, action: 'fill', locator: 'role:textbox "Email"' }],
  next: 'Steps 1 replayed. Continue from step 2 by hand (agent.observe, then agent.step); when the task is done, script.save records the replayed and new steps together.',
};

test('saveScript sends snake_case options scoped to the page and returns the YAML', async () => {
  const saved = { yaml: 'name: Join\n', name: 'Join', url: 'https://example.test/', steps: 2, params: ['email'], warnings: [] };
  const { page, calls } = fakePage(() => saved);
  assert.deepEqual(await page.saveScript({ name: 'Join', fromStep: 2, inlineValues: true, allowUnstable: true, timeoutMs: 5000 }), saved);
  assert.equal(calls[0].method, 'script.save');
  assert.deepEqual(calls[0].params, { pageId: 'tab', name: 'Join', from_step: 2, inline_values: true, allow_unstable: true });
  assert.deepEqual(calls[0].options, { timeoutMs: 5000 });
});

test('saveScript leaves values out of the YAML unless asked', async () => {
  const { page, calls } = fakePage(() => ({ yaml: '', name: 'Recorded flow', url: '', steps: 0, params: [], warnings: [] }));
  await page.saveScript();
  assert.deepEqual(calls[0].params, { pageId: 'tab' });
});

test('runScript passes params and the run deadline and resolves on a verified run', async () => {
  const ok = { status: 'verified_complete', name: 'Join', total: 1, completed: 1, steps: [{ index: 1, action: 'goto' }], remaining: [] };
  const { page, calls } = fakePage(() => ok);
  assert.deepEqual(await page.runScript('name: Join\n', { params: { email: 'a@example.test' }, timeoutMs: 60000 }), ok);
  assert.equal(calls[0].method, 'script.run');
  assert.deepEqual(calls[0].params, { pageId: 'tab', yaml: 'name: Join\n', params: { email: 'a@example.test' }, timeout_ms: 60000 });
});

test('runScript throws ScriptRunError carrying the failed step and the way on', async () => {
  const { page } = fakePage(() => failed);
  await assert.rejects(page.runScript('name: Join\n'), (error) => {
    assert.ok(error instanceof ScriptRunError);
    assert.ok(error instanceof EokaError);
    assert.equal(error.class, 'ScriptStepFailed');
    assert.equal(error.code, 'expectation_failed');
    assert.ok(isEokaError(error, 'expectation_failed'));
    assert.equal(error.operationId, 'op-2');
    assert.equal(error.requestState, 'acknowledged');
    assert.equal(error.result.failedStep.operationId, 'op-2');
    assert.equal(error.result.failedStep.error.code, 'expectation_failed');
    assert.deepEqual(error.result.remaining, [{ index: 3, action: 'fill', locator: 'role:textbox "Email"' }]);
    assert.equal(error.data, error.result);
    assert.match(error.message, /step 2 \(click\) after 1 of 3 steps/);
    assert.match(error.message, /agent\.step/);
    return true;
  });
});

test('runScript reports a run that stopped without a failed step', async () => {
  const { page } = fakePage(() => ({ ...failed, failed_step: null, next: null }));
  await assert.rejects(page.runScript('name: Join\n'), (error) => {
    assert.equal(error.code, 'ScriptStepFailed');
    assert.equal(error.class, 'ScriptStepFailed');
    assert.equal(error.operationId, undefined);
    return true;
  });
});

test('showScript and clearScript read and empty the session trace', async () => {
  const trace = { steps: [{ index: 1, command: 'open', step: 'goto', url: 'https://example.test/' }], dropped: 0 };
  const { page, calls } = fakePage(method => method === 'script.show' ? trace : { cleared: 4 });
  assert.deepEqual(await page.showScript(), trace);
  assert.equal(await page.clearScript(), 4);
  assert.deepEqual(calls.map(call => [call.method, call.params]), [['script.show', { pageId: 'tab' }], ['script.clear', { pageId: 'tab' }]]);
});
