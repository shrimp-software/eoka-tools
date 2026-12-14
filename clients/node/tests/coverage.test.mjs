import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFile, readdir } from 'node:fs/promises';
import {
  Browser, Page, installBrowser, css, text, label, placeholder, role, nth, inFrame, parseLocator, formatLocator,
  expectText, expectTextContains, expectURL, expectURLContains, expectValue, expectVisible, expectHidden,
  expectFocused, expectEnabled, expectChecked, expectSelected, expectDocumentReady, expectDownloadStarted, expectAll,
} from '../dist/index.js';

const hash = '#a';

test('parseLocator reads every one-line form and formatLocator writes it back', () => {
  const lines = ['css:#save', 'text:Sign in', 'text=Sign in', 'label:Email', 'label=Email', 'placeholder:Search', 'role:button', 'role:button:Save', 'role=button:Save', 'css:a:hover', 'id:q', 'id:a"b'];
  for (const line of lines) assert.equal(formatLocator(parseLocator(line)), line);
  assert.deepEqual(parseLocator('role:button:Save'), role('button', { name: 'Save' }));
  assert.deepEqual(parseLocator('text=Go'), text('Go', { exact: true }));
  assert.deepEqual(parseLocator('placeholder:Find'), placeholder('Find'));
  assert.deepEqual(parseLocator('id:a"b'), css('[id="a\\"b"]'));
  assert.equal(formatLocator('#plain'), 'css:#plain');
  for (const line of ['#save', 'xpath://a', '', 'Save']) {
    assert.throws(() => parseLocator(line), (error) => error.requestState === 'not_sent' && /no known prefix/.test(error.message));
  }
  assert.throws(() => parseLocator('@e3'), (error) => error.requestState === 'not_sent' && /control target from observe\(\); pass it to step\(\)/.test(error.message));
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
    mouseUp: () => page.mouseUp(1, 1, { buttons: 'left' }),
    solveCaptcha: () => page.solveCaptcha({ apiKey: 'k', websiteUrl: 'https://a.test', websiteKey: 'w', websiteURL: 'x' }),
    launch: () => Browser.launch({ headles: true }),
    connect: () => Browser.connect({ browserWSEndpoint: 'ws://127.0.0.1:1/devtools/browser/x', server_path: '/x' }),
    listOperations: () => page.listOperations({ bogus: 1 }),
    clickShadowRemoved: () => page.clickShadow('#a', { frame_id: 'F1' }),
    installBrowser: () => installBrowser({ cacheDir: '/tmp/x' }),
    launchViewport: () => Browser.launch({ viewport: { width: 1, height: 1, dpr: 2 } }),
    launchProxy: () => Browser.launch({ proxy: { server: 'http://127.0.0.1:1', user: 'x' } }),
    launchCloudflare: () => Browser.launch({ serverPath: '/nonexistent/eoka-server', autoSolveCloudflare: { interval: 500 } }),
  };
  for (const [name, call] of Object.entries(calls)) {
    await assert.rejects(call(), (error) => error.requestState === 'not_sent' && /Unknown .*option ".*"\. Valid options: |did you mean/.test(error.message), name);
  }
  await assert.rejects(page.observe({ maxcontrols: 5 }), /did you mean "maxControls"/);
  await assert.rejects(page.mouseDown(1, 1, { buttons: 'left' }), /Valid options: button, signal, timeoutMs, operationId\./);
  await assert.rejects(Browser.launch({ head_less: true }), /did you mean "headless"/);
  await assert.rejects(page.clickShadow('#a', { frame: 'F1' }), /Valid options: frameId, signal, timeoutMs, operationId\./);
  assert.equal(sent, 0);
});

test('timeoutMs 0 is refused before sending on every call, not reported as an expired deadline', async () => {
  let sent = 0;
  const page = new Page({ supports: () => true, hasCapability: () => true, invoke: async () => { sent++; return {}; } }, 'P1');
  for (const call of [() => page.title({ timeoutMs: 0 }), () => page.mouseMove(1, 1, { timeoutMs: 0 }), () => page.invoke('info', { pageId: 'P1' }, { timeoutMs: -1 }), () => page.perform({ kind: 'navigate', url: 'https://a.test/' }, { timeoutMs: 0 }), () => page.perform({ kind: 'navigate', url: 'https://a.test/' }, { timeoutMs: -1 }), () => page.do({ kind: 'navigate', url: 'https://a.test/' }, { timeoutMs: 0 })]) {
    await assert.rejects(call(), (error) => error.class === 'Configuration' && error.requestState === 'not_sent' && /timeoutMs must/.test(error.message));
  }
  assert.equal(sent, 0);
});

test('every hand-written export in the API report is documented', async () => {
  const report = await readFile(new URL('../api.api.md', import.meta.url), 'utf8');
  const generated = await readFile(new URL('../src/generated/protocol.ts', import.meta.url), 'utf8');
  const lines = report.split('\n');
  const missing = [];
  lines.forEach((line, index) => {
    if (!line.includes('(undocumented)')) return;
    const declaration = lines[index + 1].trim();
    const name = /^(?:export )?(?:type|const|interface) (\w+?)(?:_\d+)?\b/.exec(declaration)?.[1];
    if (name === undefined || !new RegExp(`export (?:type|const|interface) ${name}\\b`).test(generated)) missing.push(declaration);
  });
  assert.deepEqual(missing, []);
});

test('every member of a hand-written public type has TSDoc', async () => {
  const { default: ts } = await import('typescript');
  const report = await readFile(new URL('../api.api.md', import.meta.url), 'utf8');
  const publicNames = new Set([...report.matchAll(/^export (?:declare )?(?:class|interface|type|function|const) (\w+)/gm)].map(match => match[1]));
  const sourceDir = new URL('../src/', import.meta.url);
  const missing = [];
  for (const file of (await readdir(sourceDir)).filter(name => name.endsWith('.ts'))) {
    const source = ts.createSourceFile(file, await readFile(new URL(file, sourceDir), 'utf8'), ts.ScriptTarget.Latest, true);
    const hidden = node => ts.getModifiers(node)?.some(modifier => modifier.kind === ts.SyntaxKind.PrivateKeyword || modifier.kind === ts.SyntaxKind.ProtectedKeyword) || (node.name !== undefined && ts.isPrivateIdentifier(node.name));
    for (const statement of source.statements) {
      if (!(ts.isTypeAliasDeclaration(statement) || ts.isInterfaceDeclaration(statement) || ts.isClassDeclaration(statement)) || !publicNames.has(statement.name?.text)) continue;
      const overloaded = new Set((statement.members ?? []).filter(member => ts.isMethodDeclaration(member) && member.body === undefined).map(member => member.name.getText()));
      const visit = node => {
        if (ts.isTypeReferenceNode(node) || ts.isConditionalTypeNode(node) || ts.isMappedTypeNode(node) || ts.isTypeQueryNode(node)) return;
        if (ts.isFunctionLike(node) && !ts.isMethodSignature(node) && !ts.isMethodDeclaration(node) && !ts.isGetAccessor(node)) return;
        const member = ts.isPropertySignature(node) || ts.isMethodSignature(node) || ((ts.isPropertyDeclaration(node) || ts.isMethodDeclaration(node) || ts.isGetAccessor(node)) && !hidden(node));
        const implementation = ts.isMethodDeclaration(node) && node.body !== undefined && overloaded.has(node.name.getText());
        if (member && !implementation && ts.getJSDocCommentsAndTags(node).length === 0) missing.push(`${file}: ${statement.name.text}.${node.name.getText()}`);
        if (ts.isMethodDeclaration(node) || ts.isGetAccessor(node)) return;
        ts.forEachChild(node, visit);
      };
      ts.forEachChild(statement, visit);
    }
  }
  assert.deepEqual(missing, []);
});

test('Page.close closes the tab, reports a failed cleanup and backs await using', async () => {
  const calls = [];
  let reply = { closed: true };
  const page = new Page({ invoke: async (method, params, options) => { calls.push({ method, params, options }); return reply; } }, 'P1');
  await page.close({ timeoutMs: 50 });
  await page[Symbol.asyncDispose]();
  assert.deepEqual(calls.map(call => [call.method, call.params.pageId]), [['browser.close_tab', 'P1'], ['browser.close_tab', 'P1']]);
  assert.equal(calls[0].options.timeoutMs, 50);
  reply = { closed: true, cleanupError: 'headers left behind' };
  await assert.rejects(page.close(), error => error.class === 'CleanupFailed' && error.requestState === 'acknowledged' && /headers left behind/.test(error.message));
});

test('operations lists take camelCase limit and before, and refuse unknown keys', async () => {
  const calls = [];
  const client = { invoke: async (method, params) => { calls.push({ method, params }); return []; } };
  const page = new Page(client, 'P1');
  await page.listOperations({ limit: 5, before: new Date(1_700_000_000_000) });
  await Browser.prototype.operations.call(client, { before: 42.7 });
  assert.deepEqual(calls, [
    { method: 'operations.list', params: { limit: 5, before_ms: 1_700_000_000_000 } },
    { method: 'operations.list', params: { before_ms: 42 } },
  ]);
  await assert.rejects(page.listOperations({ before_ms: 5 }), /did you mean "before"|Unknown operations option "before_ms"/);
  await assert.rejects(page.listOperations({ limit: 0 }), /limit must be a positive integer/);
  assert.equal(calls.length, 2);
});

test('aborting step or perform while it is in flight cancels the operation on the server', async () => {
  for (const which of ['step', 'perform']) {
    const controller = new AbortController();
    const cancelled = [];
    const page = new Page({ invoke: async (method, params) => {
      if (method === 'operations.cancel') { cancelled.push(params.id); return {}; }
      controller.abort();
      const error = new Error('aborted');
      error.name = 'AbortError';
      throw error;
    } }, 'P1');
    const call = which === 'step'
      ? page.step({ kind: 'click', target: 'c1' }, { operationId: 'op-1', signal: controller.signal })
      : page.perform({ kind: 'history', delta: 0 }, { operationId: 'op-1', signal: controller.signal });
    await assert.rejects(call);
    assert.deepEqual(cancelled, ['op-1'], which);
  }
});

test('action timeouts are refused before sending with the option named', async () => {
  let sent = 0;
  const page = new Page({ invoke: async () => { sent++; return {}; } }, 'P1');
  await assert.rejects(page.step({ kind: 'click', target: 'c1' }, { actionTimeoutMs: 0 }), /actionTimeoutMs must be a number of milliseconds from 1/);
  await assert.rejects(page.goto('https://a.test/', { missingTargetMs: -1 }), /missingTargetMs must be a number of milliseconds from 1/);
  await assert.rejects(page.goto('https://a.test/', { timeoutMs: -5 }), /timeoutMs must be a number of milliseconds from 1/);
  assert.equal(sent, 0);
});
