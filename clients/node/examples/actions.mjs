import { Browser, EokaError } from "@cbxss/eoka";

const html = `<!doctype html><title>Sign in</title>
<label>Email <input id="email"></label>
<button id="save" onclick="document.querySelector('#status').textContent = 'Saved ' + document.querySelector('#email').value">Save</button>
<p id="status"></p>`;

const browser = await Browser.launch({
  ...(process.env.EOKA_SERVER_BIN ? { serverPath: process.env.EOKA_SERVER_BIN } : {}),
  ...(process.env.EOKA_CHROME_PATH ? { executablePath: process.env.EOKA_CHROME_PATH } : {}),
});
try {
  const page = await browser.newPage(`data:text/html,${encodeURIComponent(html)}`);

  await page.fill("#email", "ada@example.com");
  const receipt = await page.click("#save", {
    actionOptions: { expect: { kind: "text", target: "css:#status", value: "Saved ada@example.com" } },
  });
  console.log(receipt.outcome, await page.getText("#status"));

  try {
    await page.click("#save", {
      timeoutMs: 2000,
      actionOptions: { expect: { kind: "text", target: "css:#status", value: "Never shown" } },
    });
  } catch (error) {
    if (!(error instanceof EokaError)) throw error;
    console.log(error.code, error.requestState);
    console.log(error.message);
  }
} finally {
  await browser.close();
}
