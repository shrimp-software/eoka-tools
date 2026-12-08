import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Page } from '../dist/page.js';
import { ConfigurationError } from '../dist/index.js';

function fakePage(answer) {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return answer(method, params); } }, 'tab');
  return { page, calls };
}

const open = {
  url: 'http://127.0.0.1:4100/#token', control: true, viewers: 0, tab_id: 'T',
  handoff: { reason: 'Enter the code', state: 'with_human', requested_at_ms: 1 },
};

test('handoff sends the reason for the page and returns a camelCase live view', async () => {
  const { page, calls } = fakePage(() => open);
  assert.deepEqual(await page.handoff('Enter the code'), {
    url: 'http://127.0.0.1:4100/#token', control: true, viewers: 0, tabId: 'T',
    handoff: { reason: 'Enter the code', state: 'with_human', requestedAtMs: 1 },
  });
  assert.equal(calls[0].method, 'live.handoff');
  assert.deepEqual(calls[0].params, { pageId: 'tab', reason: 'Enter the code' });
});

test('startLiveView is watch-only unless control is asked for', async () => {
  const { page, calls } = fakePage(() => ({ url: 'u', control: false, viewers: 0 }));
  assert.deepEqual(await page.startLiveView(), { url: 'u', control: false, viewers: 0 });
  await page.startLiveView({ control: true });
  assert.deepEqual(calls.map((call) => call.params), [{ pageId: 'tab', control: false }, { pageId: 'tab', control: true }]);
});

test('waitForHandback sends the server wait and waits longer for the answer', async () => {
  const returned = { ...open, control: false, handoff: { ...open.handoff, state: 'returned', note: 'done', ended_at_ms: 2 } };
  const { page, calls } = fakePage(() => returned);
  const view = await page.waitForHandback({ timeoutMs: 5000 });
  assert.deepEqual(view.handoff, { reason: 'Enter the code', state: 'returned', note: 'done', requestedAtMs: 1, endedAtMs: 2 });
  assert.deepEqual(calls[0].params, { pageId: 'tab', timeout_ms: 5000 });
  assert.equal(calls[0].options.timeoutMs, 15000);
  await page.waitForHandback();
  assert.equal(calls[1].params.timeout_ms, 30000);
});

test('waitForHandback refuses a wait outside 1 to 600000 ms before sending', async () => {
  const { page, calls } = fakePage(() => open);
  for (const timeoutMs of [0, 600001, 1.5]) {
    await assert.rejects(page.waitForHandback({ timeoutMs }), ConfigurationError);
  }
  assert.equal(calls.length, 0);
});

test('stopLiveView returns the handoff as it ended', async () => {
  const { page } = fakePage(() => ({ stopped: true, handoff: { reason: 'r', state: 'cancelled', requested_at_ms: 1, ended_at_ms: 3 } }));
  assert.deepEqual(await page.stopLiveView(), { reason: 'r', state: 'cancelled', requestedAtMs: 1, endedAtMs: 3 });
});
