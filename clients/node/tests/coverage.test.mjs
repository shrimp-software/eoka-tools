import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  Browser, Page, css, text, label, placeholder, role, nth, inFrame, parseLocator, formatLocator,
  expectText, expectTextContains, expectURL, expectURLContains, expectValue, expectVisible, expectHidden,
  expectFocused, expectEnabled, expectChecked, expectSelected, expectDocumentReady, expectDownloadStarted, expectAll,
} from '../dist/index.js';

const hash = '#a';

test('parseLocator reads every one-line form and formatLocator writes it back', () => {
  const lines = ['css:#save', 'text:Sign in', 'text=Sign in', 'label:Email', 'label=Email', 'placeholder:Search', 'role:button', 'role:button:Save', 'role=button:Save', 'css:a:hover'];
  for (const line of lines) assert.equal(formatLocator(parseLocator(line)), line);
  assert.deepEqual(parseLocator('role:button:Save'), role('button', { name: 'Save' }));
  assert.deepEqual(parseLocator('text=Go'), text('Go', { exact: true }));
  assert.deepEqual(parseLocator('placeholder:Find'), placeholder('Find'));
  assert.deepEqual(parseLocator('id:a"b'), css('[id="a\\"b"]'));
  assert.equal(formatLocator('#plain'), 'css:#plain');
  for (const line of ['#save', 'xpath://a', '', 'Save']) {
    assert.throws(() => parseLocator(line), (error) => error.requestState === 'not_sent' && /no known prefix/.test(error.message));
  }
  assert.throws(() => formatLocator(nth(css(hash), 1)), /no place for nth or inFrame/);
  assert.throws(() => formatLocator(inFrame(css(hash), 'F1')), /no place for nth or inFrame/);
});

test('every expect helper builds its expectation with string targets as CSS', () => {
  const a = css(hash);
  assert.deepEqual(expectText(hash, 'x'), { kind: 'text', target: a, value: 'x' });
  assert.deepEqual(expectTextContains(label('Total'), '42'), { kind: 'text', target: label('Total'), value: '42', contains: true });
  assert.deepEqual(expectURL('https://a.test/'), { kind: 'url', value: 'https://a.test/' });
  assert.deepEqual(expectURLContains('/done'), { kind: 'url', value: '/done', contains: true });
  assert.deepEqual(expectValue(hash, 'v'), { kind: 'value', target: a, value: 'v' });
  assert.deepEqual(expectVisible(hash), { kind: 'visible', target: a });
  assert.deepEqual(expectHidden(hash), { kind: 'hidden', target: a });
  assert.deepEqual(expectFocused(hash), { kind: 'focused', target: a });
  assert.deepEqual(expectEnabled(hash), { kind: 'enabled', target: a, enabled: true });
  assert.deepEqual(expectEnabled(hash, false), { kind: 'enabled', target: a, enabled: false });
  assert.deepEqual(expectChecked(hash, false), { kind: 'checked', target: a, checked: false });
  assert.deepEqual(expectSelected(hash, 'x', 'y'), { kind: 'selected', target: a, values: ['x', 'y'] });
  assert.deepEqual(expectDocumentReady(), { kind: 'document_ready' });
  assert.deepEqual(expectDownloadStarted(), { kind: 'download_started' });
  assert.deepEqual(expectAll(expectDocumentReady(), expectVisible(hash)), { kind: 'all', conditions: [{ kind: 'document_ready' }, { kind: 'visible', target: a }] });
});

test('expectations and actions reach the server in wire form', async () => {
  const sent = [];
  const page = new Page({ invoke: async (method, params) => {
    sent.push(params);
    return { id: params.operation_id, runtime_id: 'r', target_id: 'P1', action: params.action.kind, state: 'finished', outcome: 'verified_complete', dispatch_intent: true, preparation_intent: false, started_at_ms: 1, finished_at_ms: 2, receipt: { action: params.action.kind, outcome: 'verified_complete', dispatch: 'acknowledged', already_satisfied: false, preparation_may_have_executed: false, cleanup_pending: false, target_id: 'P1', started_at_ms: 1, finished_at_ms: 2, elapsed_ms: 1 } };
  } }, 'P1');
  await page.do({ kind: 'fill', target: inFrame(nth(label('Name'), 1), 'F1'), value: 'Ada', inputMode: 'bulk' }, { expect: expectAll(expectValue(inFrame(css(hash), 'F1'), 'Ada')) });
  assert.deepEqual(sent[0].action, { kind: 'fill', target: { query: { kind: 'label', text: 'Name' }, index: 1, frame_id: 'F1' }, value: 'Ada', input_mode: 'bulk' });
  assert.deepEqual(sent[0].options.expect, { kind: 'all', conditions: [{ kind: 'value', target: { query: { kind: 'css', selector: hash }, frame_id: 'F1' }, value: 'Ada' }] });
});

test('content, url, executeRaw, resetViewport and listOperations call their methods', async () => {
  const calls = [];
  const results = {
    content: '<html></html>',
    info: { url: 'https://a.test/', title: 'A' },
    exec: null,
    emulate: {},
    'operations.list': [{ id: 'op1', runtime_id: 'r', target_id: 'P1', action: 'click', state: 'finished', outcome: 'verified_complete', dispatch_intent: true, preparation_intent: false, started_at_ms: 1 }],
  };
  const page = new Page({ invoke: async (method, params) => { calls.push([method, params]); return results[method]; } }, 'P1');
  assert.equal(await page.content(), '<html></html>');
  assert.equal(await page.url(), 'https://a.test/');
  await page.executeRaw('window.x = 1');
  await page.resetViewport();
  const records = await page.listOperations({ limit: 5 });
  assert.equal(records[0].id, 'op1');
  assert.equal(records[0].runtimeId, 'r');
  assert.deepEqual(calls, [
    ['content', { pageId: 'P1' }],
    ['info', { pageId: 'P1' }],
    ['exec', { pageId: 'P1', code: 'window.x = 1', raw: true }],
    ['emulate', { pageId: 'P1', reset: true }],
    ['operations.list', { limit: 5 }],
  ]);
});

test('Browser.recording addresses an existing recording by ID', async () => {
  const client = {
    supports: () => true,
    hasCapability: () => true,
    invoke: async (method, params) => ({ recordingId: params.recordingId, pageId: 'P1', path: '/tmp/a.mp4', state: 'running' }),
  };
  const recording = Browser.prototype.recording.call(client, 'rec-1');
  assert.equal(recording.id, 'rec-1');
  const record = await recording.status();
  assert.equal(record.state, 'running');
  assert.equal(recording.record.recordingId, 'rec-1');
});

test('every method with options refuses unknown keys before sending', async () => {
  let sent = 0;
  const page = new Page({ supports: () => true, hasCapability: () => true, invoke: async () => { sent++; return {}; } }, 'P1');
  const calls = {
    waitFor: () => page.waitFor('#a', { timeout: 5 }),
    waitUntil: () => page.waitUntil(expectVisible('#a'), { timoutMs: 5 }),
    clickShadow: () => page.clickShadow('#a', { frame: 'F1' }),
    solveTurnstile: () => page.solveTurnstile({ timeout_ms: 5 }),
    observe: () => page.observe({ max_controls: 5 }),
    step: () => page.step({ kind: 'click', target: 'c1' }, { expectation: expectVisible('#a') }),
    screenshot: () => page.screenshot({ full_page: true }),
    screenshotToFile: () => page.screenshotToFile({ path: '/tmp/a.png', fullpage: true }),
    fetch: () => page.fetch('/x', { header: {} }),
    fetchBounded: () => page.fetchBounded('/x', { max_bytes: 5 }),
    runScript: () => page.runScript('name: x', { param: {} }),
    record: () => page.record({ path: '/tmp/a.mp4', frameRate: 5 }),
    setViewport: () => page.setViewport({ width: 1, height: 1, dpr: 2 }),
    text: () => page.text({ timeout: 5 }),
    mouseDown: () => page.mouseDown(1, 1, { buttons: 'left' }),
    saveScript: () => page.saveScript({ from_step: 2 }),
  };
  for (const [name, call] of Object.entries(calls)) {
    await assert.rejects(call(), (error) => error.requestState === 'not_sent' && /Unknown .*option ".*"\. Valid options: |did you mean/.test(error.message), name);
  }
  await assert.rejects(page.observe({ maxcontrols: 5 }), /did you mean "maxControls"/);
  assert.equal(sent, 0);
});
