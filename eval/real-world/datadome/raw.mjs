// Launch Chrome with no automation (URL on the command line, CDP attached only
// after the page settled, no *.enable), then read the verdict.
// node raw.mjs <chrome> <label> <url> [extra chrome flags...]
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [chrome, label, url, ...extra] = process.argv.slice(2);
const dir = mkdtempSync(join(tmpdir(), "dd-"));
const args = [`--user-data-dir=${dir}`, "--remote-debugging-port=0", "--no-first-run",
  "--no-default-browser-check", ...extra, url];
const proc = spawn(chrome, args, { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let port;
for (let i = 0; i < 100 && !port; i++) {
  await sleep(100);
  const f = join(dir, "DevToolsActivePort");
  if (existsSync(f)) port = readFileSync(f, "utf8").split("\n")[0];
}
await sleep(Number(process.env.SETTLE_MS || 12000));
const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = targets.find((t) => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let id = 0;
const call = (method, params) => new Promise((res) => {
  const my = ++id;
  const on = (ev) => { const m = JSON.parse(ev.data); if (m.id === my) { ws.removeEventListener("message", on); res(m.result); } };
  ws.addEventListener("message", on);
  ws.send(JSON.stringify({ id: my, method, params }));
});
const expr = `(async () => ({
  href: location.href, title: document.title,
  captcha: !!document.querySelector('iframe[src*="captcha-delivery"]'),
  dd: window.dd ? JSON.stringify({rt: window.dd.rt, t: window.dd.t, cid: !!window.dd.cid}) : null,
  frame: (document.querySelector('iframe[src*="captcha-delivery"]')?.src || '').replace(/^https:\\/\\/[^/]+/, '').replace(/(cid|hash|s|e|referer|initialCid)=[^&]*/g, '$1=').slice(0, 200),
  ddCookie: document.cookie.includes('datadome'),
  text: (document.body?.innerText || '').slice(0, ${Number(process.env.TEXT_LEN || 160)}).replace(/\\s+/g, ' '),
  ua: navigator.userAgent, webdriver: navigator.webdriver,
  brands: navigator.userAgentData?.brands?.map(b => b.brand + '/' + b.version).join(', '),
  hev: await navigator.userAgentData?.getHighEntropyValues(['fullVersionList','platformVersion','model']).then(v => JSON.stringify(v.fullVersionList?.map(b=>b.brand+'/'+b.version))),
  nav: performance.getEntriesByType('navigation')[0]?.type, hist: history.length,
  win: [innerWidth, innerHeight, outerWidth, outerHeight, screen.width, screen.height].join(','),
}))()`;
const fpExpr = process.env.FP_FILE && `(async () => {${readFileSync(process.env.FP_FILE, "utf8")}})()`;
const r = await call("Runtime.evaluate", { expression: fpExpr || expr, awaitPromise: true, returnByValue: true });
console.log(JSON.stringify({ label, url, ...r?.result?.value }));
ws.close();
proc.kill();
await sleep(500);
rmSync(dir, { recursive: true, force: true });
process.exit(0);
