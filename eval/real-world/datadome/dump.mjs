// Diagnosis only (uses Runtime.enable, so not stealthy): log what DataDome's
// interstitial serializes. node dump.mjs <chrome> <label> <url> [flags...]
// Prints DDLOG lines: frame href, every long JSON.stringify result and
// request bodies sent from captcha-delivery frames.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [chrome, label, url, ...extra] = process.argv.slice(2);
const dir = mkdtempSync(join(tmpdir(), "dd-"));
const proc = spawn(chrome, [`--user-data-dir=${dir}`, "--remote-debugging-port=0", "--no-first-run",
  "--no-default-browser-check", "--disable-features=IsolateOrigins,site-per-process",
  "--disable-site-isolation-trials", ...extra, "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let port;
for (let i = 0; i < 100 && !port; i++) {
  await sleep(100);
  const f = join(dir, "DevToolsActivePort");
  if (existsSync(f)) port = readFileSync(f, "utf8").split("\n")[0];
}
await sleep(500);
const page = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let id = 0;
const logs = [];
ws.addEventListener("message", (ev) => {
  const m = JSON.parse(ev.data);
  if (m.method === "Runtime.consoleAPICalled" && m.params.args?.[0]?.value === "DDLOG")
    logs.push(m.params.args.slice(1).map((a) => a.value).join(" "));
});
const call = (method, params = {}) => new Promise((res) => {
  const my = ++id;
  const on = (ev) => { const m = JSON.parse(ev.data); if (m.id === my) { ws.removeEventListener("message", on); res(m.result); } };
  ws.addEventListener("message", on);
  ws.send(JSON.stringify({ id: my, method, params }));
});
const hook = `(() => {
  if (!/captcha-delivery|datadome/.test(location.host)) return;
  const log = console.debug.bind(console), str = JSON.stringify;
  log('DDLOG', 'HREF', location.href);
  JSON.stringify = function (...a) { const r = str.apply(this, a); try { if (typeof r === 'string' && r.length > 150) log('DDLOG', 'JSON', r.slice(0, 40000)); } catch (e) {} return r; };
  const send = XMLHttpRequest.prototype.send, open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (m, u, ...r) { this.__u = u; return open.call(this, m, u, ...r); };
  XMLHttpRequest.prototype.send = function (b) { log('DDLOG', 'XHR', this.__u, String(b).slice(0, 3000)); return send.call(this, b); };
  const f = fetch; window.fetch = function (u, o) { log('DDLOG', 'FETCH', String(u), String(o && o.body).slice(0, 3000)); return f.apply(this, arguments); };
})()`;
await call("Runtime.enable");
await call("Page.enable");
await call("Page.addScriptToEvaluateOnNewDocument", { source: hook });
await call("Page.navigate", { url });
await sleep(Number(process.env.SETTLE_MS || 25000));
for (const l of logs) console.log(`DDLOG ${label} ${l}`);
console.log(`DDLOG ${label} END ${logs.length} lines`);
ws.close(); proc.kill(); await sleep(500);
rmSync(dir, { recursive: true, force: true });
process.exit(0);
