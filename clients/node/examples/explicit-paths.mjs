import { randomUUID } from "node:crypto";
import { Browser, OperationError, css, expectValue } from "@cbxss/eoka";

const serverPath = process.argv[2] ?? process.env.EOKA_SERVER_BIN;
const executablePath = process.argv[3] ?? process.env.EOKA_CHROME_PATH;
if (!serverPath || !executablePath) {
  throw new Error("Supply both server and Chrome paths as arguments or EOKA_SERVER_BIN/EOKA_CHROME_PATH");
}
const browser = await Browser.launch({ serverPath, executablePath, headless: true, timeoutMs: 15000 });
try {
  const html = '<!doctype html><title>eoka SDK example</title><label>Name <input id="name"></label>';
  const page = await browser.newPage(`data:text/html,${encodeURIComponent(html)}`, { timeoutMs: 15000 });
  const target = css("#name");
  const operationId = randomUUID();
  try {
    const receipt = await page.fill(target, "Ada", { operationId, expect: expectValue(target, "Ada"), timeoutMs: 10000 });
    console.log(JSON.stringify({ ownership: browser.ownership, browserVersion: browser.browserVersion, operationId, outcome: receipt.outcome }, null, 2));
  } catch (error) {
    if (!(error instanceof OperationError) || !error.uncertain) throw error;
    const record = await browser.operation(error.operationId).wait({ timeoutMs: 10000 });
    console.error(JSON.stringify({ recovered: record.state, outcome: record.outcome }));
    if (record.outcome !== "verified_complete") throw error;
  }
  console.log(await page.evaluate('() => document.querySelector("#name").value'));
} finally {
  await browser.close();
}
