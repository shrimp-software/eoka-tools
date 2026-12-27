import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { randomUUID } from 'node:crypto';
import { Browser, Page, TransportError } from '../dist/index.js';

test('real browser preserves sequential input, scoped references, exceptions and popup destinations', {
  skip: !process.env.EOKA_RELIABILITY_SERVER,
  timeout: 90000,
}, async () => {
  assert.ok(process.env.EOKA_RELIABILITY_CHROME);
  const server = createServer((request, response) => {
    response.setHeader('Content-Type', 'text/html');
    response.end(request.url === '/child'
      ? '<button id=ready disabled>Ready</button><script>setTimeout(()=>ready.disabled=false,250)</script>'
      : '<label>Name<input id=name oninput="events++" onblur="blurred=true"></label><a href=/child target=_blank>Continue</a><script>window.events=0;window.blurred=false</script>');
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  let browser;
  try {
    browser = await Browser.launch({ serverPath: process.env.EOKA_RELIABILITY_SERVER, executablePath: process.env.EOKA_RELIABILITY_CHROME, headless: true, timeoutMs: 30000 });
    const url = `http://127.0.0.1:${server.address().port}`;
    const page = await browser.newPage(url);
    const first = await page.observe();
    const field = first.controls.find(control => control.name === 'Name').target;
    const link = first.controls.find(control => control.name === 'Continue').target;
    const filled = await page.step({ kind: 'fill', target: field, value: 'aé😀' });
    assert.equal(filled.status, 'verified_complete');
    assert.equal(await page.evaluate('()=>window.events'), 3);
    await page.pressKey('Tab', { expect: { kind: 'focused', target: { query: { kind: 'css', selector: 'a' } } } });
    assert.equal(await page.evaluate('()=>window.blurred'), true);
    for (let count = 0; count < 2; count++) {
      assert.equal(await page.evaluate('value=>{const local=value;return Object.hasOwn(local,"__proto__")}', [JSON.parse('{"__proto__":42}')]), true);
    }
    await assert.rejects(page.execute('async()=>{throw new Error("fixture-exception")}'), /fixture-exception/);
    for (const fn of ['()=>({missing:undefined})', '()=>({n:NaN})', '()=>9007199254740992', '()=>new Date(0)']) {
      await assert.rejects(page.evaluate(fn), /JSON|number/);
    }
    assert.equal((await page.evaluate("()=> 'é'.repeat(524287)")).length, 524287);
    await assert.rejects(page.evaluate("()=> 'é'.repeat(524288)"), error => error.class === 'MessageTooLarge');
    await page.execute('()=>{const v={};v.self=v;return v}');
    const rejected = await page.step({ kind: 'click', target: link });
    assert.equal(rejected.status, 'not_dispatched');
    const clicked = await page.step({ kind: 'click', target: link }, { expect: { kind: 'all', conditions: [
      { kind: 'url', value: `${url}/child` },
      { kind: 'enabled', target: { query: { kind: 'css', selector: '#ready' } }, enabled: true },
    ] }, destination: 'new_tab' });
    assert.equal(clicked.status, 'verified_complete');
    assert.notEqual(clicked.observation.tabId, page.id);
    assert.equal(await browser.page(clicked.observation.tabId).evaluate('()=>document.querySelector("#ready").disabled'), false);

    const lossy = new Page({
      supports: method => browser.supports(method),
      hasCapability: name => browser.hasCapability(name),
      invoke: async (method, params, options) => {
        const result = await browser.invoke(method, params, options);
        if (method === 'actions.perform') throw new TransportError('Transport', 'the reply to actions.perform was lost', { requestState: 'may_have_been_sent' });
        return result;
      },
    }, page.id);
    const operationId = randomUUID();
    await assert.rejects(lossy.fill('#name', 'Lin', { operationId }), error => error.operationId === operationId && error.uncertain === true);
    const recovered = await page.operation(operationId).wait({ timeoutMs: 10000 });
    assert.equal(recovered.outcome, 'verified_complete');
    assert.equal(await page.evaluate('()=>document.querySelector("#name").value'), 'Lin');
  } finally {
    try {
      if (browser) await browser.close();
    } finally {
      server.closeAllConnections();
      await new Promise(resolve => server.close(resolve));
    }
  }
});

test('real browser frees a page once a wait is aborted or an evaluation times out', {
  skip: !process.env.EOKA_RELIABILITY_SERVER,
  timeout: 60000,
}, async () => {
  const browser = await Browser.launch({ serverPath: process.env.EOKA_RELIABILITY_SERVER, executablePath: process.env.EOKA_RELIABILITY_CHROME, headless: true, timeoutMs: 30000 });
  try {
    const page = await browser.newPage('data:text/html,<title>Fixture</title>');
    const quickTitle = async () => {
      const started = performance.now();
      assert.equal(await page.title(), 'Fixture');
      assert.ok(performance.now() - started < 3000, `the page stayed busy ${Math.round(performance.now() - started)} ms`);
    };
    await assert.rejects(page.waitFor('#never', { timeoutMs: 20000, signal: AbortSignal.timeout(300) }), error => error.code === 'Aborted');
    await quickTitle();
    await assert.rejects(page.evaluate('()=>new Promise(()=>{})', [], { timeoutMs: 500 }), error => error.code === 'DeadlineExceeded');
    await quickTitle();
  } finally {
    await browser.close();
  }
});

async function overlapping(run) {
  let active = 0;
  const seen = { peak: 0 };
  const server = createServer(async (request, response) => {
    response.setHeader('Content-Type', 'text/html');
    if (!request.url.startsWith('/slow')) return response.end('<title>Overlap</title><button id=go onclick="late.textContent=\'shown\'">Go</button><p id=late></p>');
    seen.peak = Math.max(seen.peak, ++active);
    await new Promise(resolve => setTimeout(resolve, 500));
    active--;
    response.end(request.url);
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const browser = await Browser.launch({ serverPath: process.env.EOKA_RELIABILITY_SERVER, executablePath: process.env.EOKA_RELIABILITY_CHROME, headless: true, timeoutMs: 30000 });
  try {
    const origin = `http://127.0.0.1:${server.address().port}`;
    const page = await browser.newPage(origin);
    await page.waitFor('#late');
    await run(page, origin, seen);
  } finally {
    await browser.close();
    server.closeAllConnections();
    server.close();
  }
}

test('real browser runs fetches of one page together', {
  skip: !process.env.EOKA_RELIABILITY_SERVER,
  timeout: 60000,
}, () => overlapping(async (page, origin, seen) => {
  const calls = [0, 1, 2, 3, 4];
  const [title, ...replies] = await Promise.all([page.title(), ...calls.map(index => page.fetch(`${origin}/slow?${index}`))]);
  assert.equal(title, 'Overlap');
  assert.deepEqual(replies.map(reply => reply.body), calls.map(index => `/slow?${index}`));
  assert.equal(seen.peak, 5);
}));

test('real browser runs a wait beside the click that satisfies it', {
  skip: !process.env.EOKA_RELIABILITY_SERVER,
  timeout: 60000,
}, () => overlapping(async page => {
  const [, receipt] = await Promise.all([
    page.waitForText('shown', { timeoutMs: 20000 }),
    page.click('#go', { expect: { kind: 'text', target: '#late', value: 'shown' } }),
  ]);
  assert.equal(receipt.outcome, 'verified_complete');
}));

test('real browser runs evaluations that wait together and starts them in order', {
  skip: !process.env.EOKA_RELIABILITY_SERVER,
  timeout: 60000,
}, () => overlapping(async (page, origin, seen) => {
  const slow = 'async index => { (window.order ??= []).push(index); return (await fetch(`/slow?${index}`)).status; }';
  const results = await Promise.all([0, 1, 2, 3, 4].map(index => page.evaluate(slow, [index])));
  assert.deepEqual(results, [200, 200, 200, 200, 200]);
  assert.deepEqual(await page.evaluate('() => window.order'), [0, 1, 2, 3, 4]);
  assert.equal(seen.peak, 5);
}));
