import assert from 'node:assert/strict';
import test from 'node:test';
import { resolveCloudflareOptions } from '../dist/cloudflare.js';
import { ConfigurationError } from '../dist/errors.js';
import { Page } from '../dist/page.js';

test('resolves defaults and rejects invalid or client-side watcher options', () => {
  assert.equal(resolveCloudflareOptions(undefined), undefined);
  assert.equal(resolveCloudflareOptions(false), undefined);
  assert.deepEqual(resolveCloudflareOptions(true), { intervalMs: 500, timeoutMs: 30_000 });
  assert.deepEqual(resolveCloudflareOptions({ intervalMs: 1000, timeoutMs: 5000 }), { intervalMs: 1000, timeoutMs: 5000 });
  for (const options of [{ intervalMs: 99 }, { intervalMs: 60_001 }, { intervalMs: 1.5 }, { timeoutMs: 0 }, { timeoutMs: 120_001 }, { onSolved: () => {} }]) {
    assert.throws(() => resolveCloudflareOptions(options), ConfigurationError, JSON.stringify(Object.keys(options)));
  }
});

test('solveTurnstile is one server call whose local deadline outlasts the solve', async () => {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return { clicks: 1, elapsed_ms: 900, tab_id: 'tab' }; } }, 'tab');
  assert.deepEqual(await page.solveTurnstile({ timeoutMs: 5000 }), { clicks: 1, elapsedMs: 900 });
  assert.deepEqual(await page.solveTurnstile(), { clicks: 1, elapsedMs: 900 });
  assert.deepEqual(calls.map(call => [call.method, call.params, call.options.timeoutMs]), [
    ['captcha.turnstile', { pageId: 'tab', timeout_ms: 5000 }, 15_000],
    ['captcha.turnstile', { pageId: 'tab', timeout_ms: 30_000 }, 40_000],
  ]);
});

test('solveTurnstile keeps solveTimeoutMs on the server and timeoutMs local when both are given', async () => {
  const calls = [];
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return { clicks: 0, elapsed_ms: 5, tab_id: 'tab' }; } }, 'tab');
  await page.solveTurnstile({ solveTimeoutMs: 60_000 });
  await page.solveTurnstile({ solveTimeoutMs: 120_000, timeoutMs: 3000 });
  await page.solveTurnstile({ solveTimeoutMs: 1, timeoutMs: 0, operationId: 'op' });
  assert.deepEqual(calls.map(call => [call.params.timeout_ms, call.options]), [
    [60_000, { timeoutMs: 70_000 }],
    [120_000, { timeoutMs: 3000 }],
    [1, { timeoutMs: 0, operationId: 'op' }],
  ]);
});

test('solveTurnstile refuses a solve deadline the server would reject before sending anything', async () => {
  let sent = 0;
  const page = new Page({ invoke: async () => { sent++; } }, 'tab');
  for (const [options, name] of [
    [{ solveTimeoutMs: 0 }, 'solveTimeoutMs'], [{ solveTimeoutMs: 120_001 }, 'solveTimeoutMs'], [{ solveTimeoutMs: 1.5 }, 'solveTimeoutMs'],
    [{ solveTimeoutMs: Number.NaN, timeoutMs: 1000 }, 'solveTimeoutMs'], [{ timeoutMs: 180_000 }, 'timeoutMs'],
  ]) {
    await assert.rejects(page.solveTurnstile(options), (error) => {
      assert.ok(error instanceof ConfigurationError);
      assert.equal(error.requestState, 'not_sent');
      assert.match(error.message, new RegExp(`^${name} must be an integer between 1 and 120000`));
      return true;
    });
  }
  assert.equal(sent, 0);
});
