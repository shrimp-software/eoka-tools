# @cbxss/eoka

Node.js SDK for eoka, a stealth Chrome automation sidecar.

```sh
npm install @cbxss/eoka@latest
```

Requires Node.js 22.12 or newer (ESM only). Supported platforms: Linux x64/arm64 (glibc 2.35+), macOS x64/arm64, Windows x64.

## Quick start

```js
import { writeFile } from "node:fs/promises";
import { Browser } from "@cbxss/eoka";

const browser = await Browser.launch();
try {
  const page = await browser.newPage("https://example.com");
  console.log(await page.title());
  await writeFile("example.png", await page.screenshot());
} finally {
  await browser.close();
}
```

The first launch downloads a pinned Chrome for Testing build (about 200 MB) into a per-user cache. A dropped connection or an interrupted install resumes where it stopped, and without `timeoutMs` an install gives up only after five minutes without progress. Later launches reuse it, and installing a newer pinned build removes builds installed more than a week earlier.

`Browser.launch()` hashes every file of the cached Chrome before starting it, unless the same files passed that check in the last 24 hours. Within that time, a launch on Linux or macOS hashes them again only when a file's size, times, inode or mode changed. It catches changed, missing and extra files at once; disk corruption that leaves those values alone is caught by the next full check. A failed check rejects the launch with `IntegrityMismatch`. Launches in the first minute after the download, launches on Windows, launches from a cache the SDK cannot write to, and `installBrowser()` hash every file each time.

A browser that is never closed keeps Chrome and your Node.js process running. On Node.js 24, `await using browser = await Browser.launch();` closes it when the enclosing block ends, including when it throws.

## Pages

```js
await page.goto("https://example.com/login");
await page.fill("#email", "ada@example.com");
await page.click("button[type=submit]", {
  expect: { kind: "url", value: "/home", contains: true },
});

await page.waitForText("Welcome");
const heading = await page.getText("h1");
const count = await page.evaluate(() => document.querySelectorAll("li").length);
```

String targets are CSS selectors, in actions and in expectations alike. `css`, `text`, `role`, `label` and `placeholder` build the other kinds:

```js
import { label, role, text } from "@cbxss/eoka";

await page.fill(label("Email"), "ada@example.com");
await page.click(role("button", { name: "Sign in" }), {
  expect: { kind: "visible", target: text("Welcome") },
});
```

Build expectations with `expectText`, `expectTextContains`, `expectURL`, `expectURLContains`, `expectValue`, `expectVisible`, `expectHidden`, `expectFocused`, `expectEnabled`, `expectChecked`, `expectSelected`, `expectDocumentReady`, `expectDownloadStarted` and `expectAll`, or write the object yourself (`{ kind: "visible", target: "#done" }`):

```js
import { expectAll, expectText, expectURLContains } from "@cbxss/eoka";

await page.click("#save", { expect: expectAll(expectURLContains("/saved"), expectText("#status", "Saved")) });
```

An action resolves only after its result is verified. `click`, `doubleClick`, `clickText`, `humanClick`, `humanClickText`, `type`, `pressKey`, `submit` and `drag` need an `expect` that describes the result, and their options type requires it, so leaving it out is a compile error in TypeScript.

- **Reads:** `read` (main content as compact markdown, iframes and shadow DOM included), `extract` (tables, lists and cards as rows; `schema` fills a JSON Schema by rules and lists what it could not map in `missing`), `text`, `content`, `title`, `url`, `getText`, `getAttribute`, `exists`, `evaluate`
- **Waits:** `waitFor` (CSS), `waitForVisible` (any locator), `waitForText`, and `waitUntil(expectation)` for any expectation, such as `waitUntil(expectText(text("Total"), "42"))`. Reads (`getText`, `getAttribute`, `exists`) and `waitFor` take a CSS selector, because the server reads by CSS.
- **Locators:** a string is CSS; `css`, `text`, `label`, `placeholder` and `role` build the object form, `nth(target, i)` picks the i-th match and `inFrame(target, frameId)` searches one frame from `page.frames()`. `parseLocator("role:button:Save")` reads the one-line form the CLI and Go SDK use (`css:`, `text:`, `label:`, `placeholder:`, `role:`, `id:`; `=` instead of the first `:` matches exactly) and refuses a line without a prefix; `formatLocator` writes it back.
- **Actions:** `goto`, `back`, `forward`, `reload`, `fill`, `humanFill`, `select` (by option `value`, or visible text), `upload`, `hover`, `focus`, `scrollIntoView`, `click`, `doubleClick`, `clickText`, `humanClick`, `humanClickText`, `type`, `pressKey`, `submit`, `drag`
- **Raw input:** `mouseMove`, `mouseDown`, `mouseUp`, `keyDown`, `keyUp`, `releaseAllInputs`

`clickText(text, { exact? })` clicks the element whose visible text matches, preferring buttons and links. In a stealth session (the default) `click` and `fill` already move and type like a person: a human pointer path, and trusted key presses at irregular intervals, about 240 ms a character (long text speeds up to fit `timeoutMs`). `humanClick(target)`, `humanClickText(text)` and `humanFill(target, value)` ask for that without stealth; `inputMode: "sequential"` types at machine speed. These take the same options as `click` and `fill`, including `operationId`.

The raw input methods send one event each and verify nothing. `mouseDown(x, y, { button })` and `mouseUp` default to the left button; coordinates are viewport CSS pixels. A held button or key stays held until its matching up event, so call `releaseAllInputs()` in a `finally`:

```js
await page.mouseMove(100, 200);
await page.mouseDown(100, 200);
try {
  await page.mouseMove(300, 200);
} finally {
  await page.releaseAllInputs();
}
```

`evaluate(fn, args)` runs a function in the page and returns its result. Pass a function or its source as a string. Only the source is sent, so the function cannot see variables from your script; pass them through `args`. Arguments and the result must be plain JSON and at most 1 MiB: a result holding `undefined`, a `Date`, a `Map` or another class instance is refused rather than converted, so return `date.toISOString()` or `[...map]` yourself. The result is typed as `Jsonified<T>` of the function's return type, and a string function returns `JsonValue`. `execute(fn, args)` is for side effects: it runs the function and discards the result.

```js
const total = await page.evaluate((a, b) => a + b, [2, 3]); // 5
await page.execute(() => window.scrollTo(0, document.body.scrollHeight));
```

Every page-scoped operation in the `eoka` CLI's catalog is available under `page.ops`, generated from that catalog: console and error logs, cookies and storage, network recording and interception, downloads, JavaScript policy, dialogs and more. Inputs and results are typed; only `eval` returns `unknown`, the page's own JavaScript value. Tabs, recording and the browser lifecycle keep their own methods on `Browser` and `Page`. Catalog actions such as `page.ops.reload()` return their operation record, including when the outcome is unverified, so check `outcome` on it; `page.reload()` is the verified form. These operations include ones that read and write local files; see the protocol reference before passing untrusted input.

```js
await page.ops.networkRecordStart();
const logs = await page.ops.console({ clear: true });
const cookies = await page.ops.cookies();
```

### Save and replay

The browser session records verified navigations and actions. `saveScript()` returns them as eoka-runner YAML, with typed text turned into required params unless `inlineValues` is set, and `runScript(yaml, { params })` replays it. A run that stops early throws `ScriptRunError`; its `result` names the failed step, the steps left and a fresh observation, so you can continue with `step` and save again. `showScript()` and `clearScript()` read and reset the recording.

```js
const saved = await page.saveScript({ name: "Log in" });
await page.runScript(saved.yaml, { params: { email: "ada@example.com", password: process.env.PASSWORD ?? "" } });
```

`page.captureState()` returns a camelCase `BrowserState` (`{ url, userAgent, cookies, localStorage?, sessionStorage? }`, cookies as `SessionCookie` with `httpOnly`, `sameSite` and `partitionKey`), and `page.restoreState(state)` brings it back in another session. Snake_case cookie keys are refused before sending.

### Receipts and operations

Every verified action resolves with a `Receipt`: `{ action, outcome, dispatch, verification?, effect?, alreadySatisfied, preparationMayHaveExecuted, cleanupPending, targetId, destinationTargetId?, downloadGuid?, startedAtMs, finishedAtMs, elapsedMs }`. `page.do(action, options)` runs any action, such as `{ kind: "navigate", url, referrer }` or `{ kind: "fill", target: label("Email"), value, inputMode: "bulk" }`, and resolves with its verified `Receipt` like the shorthands; `page.perform(action)` returns an `Operation` whose `record` (and the result of `get()`, `wait()` and `cancel()`) is an `OperationRecord`: `{ id, runtimeId, targetId, action, state, outcome, dispatchIntent, preparationIntent, receipt?, error?, errorCode?, startedAtMs, finishedAtMs? }`. Both are camelCase SDK types; the snake_case wire types stay in `@cbxss/eoka/protocol`. A click, type, press_key, submit, drag or insert_text action passed to `do` or `perform` without `expect` is a compile error (and refused before sending in JavaScript). `browser.operations({ limit, before })` (or `page.listOperations`) lists recent operations, newest first; pass the last record's `startedAtMs` as `before` to page back.

### Timeouts

For an action, `timeoutMs` is how long the server keeps trying. The default is 30 seconds.

```js
await page.fill("#email", "ada@example.com", { timeoutMs: 5000 });
```

When that time runs out the call rejects with `code: "action_timeout"` and a message that gives the reason, such as `fill "#email" timed out after 5000 ms: target not found. The page received no input.` If the input was sent but `expect` was not met, the message says so. The action is not undone, so check the page before you act again.

The SDK waits 10 seconds past the action deadline for the server's answer before it gives up with `DeadlineExceeded`. Action options are flat and camelCase: `expect`, `timeoutMs`, `missingTargetMs` (how long a missing target may take to appear, default 5 seconds; 0 or less is refused, as in Go), `destination` (`"current"`, `"new_tab"` or `"current_or_new"`), `waitForTarget`, `operationId` and `signal`. Unknown keys, including the old nested `actionOptions`, are rejected before anything is sent. Every other method, `Browser.launch` and `Browser.connect` included, checks its options the same way and names the valid keys. `timeoutMs` must be at least 1 on every call; `0` or a negative value is refused before sending, not reported as an expired deadline.

`timeoutMs` has one meaning everywhere: how long the server may take. For a call that waits on the page (`waitFor`, `waitForVisible`, `waitForText`, `waitUntil`, `operation.wait`, `clickShadow`, `solveTurnstile`, `runScript`, `observe`) it is the server-side wait, and the SDK waits 10 seconds longer for the answer; the old `waitTimeoutMs`, `resolveTimeoutMs`, `solveTimeoutMs`, `runTimeoutMs` and `observationTimeoutMs` are refused before sending. For a plain request it is the deadline for the answer. A call without `timeoutMs` is abandoned after `defaultTimeoutMs`: 120 seconds, or the server-side wait it asked for plus 10 seconds when that is longer. Change it with `Browser.launch({ defaultTimeoutMs })`; `null` turns it off. An expired local deadline undoes nothing: `error.requestState` tells you whether the request was `not_sent` or `may_have_been_sent`.

### Parallel calls

The sidecar accepts a limited number of requests at once (`browser.hello.limits.maxInFlight`). Calls beyond that limit wait inside the SDK and are sent as earlier ones finish, so `Promise.all` over many calls works. A waiting call still honors its `timeoutMs` and `signal`, and then rejects with `requestState: "not_sent"`.

Calls on different pages run at the same time. On one page, `GET` and `HEAD` calls of `page.fetch` run at the same time (up to 32) and so do the reads `title`, `url`, `text`, `content`, `getText`, `getAttribute`, `exists` and `frames` (up to 32 too). Everything else on that page runs one call at a time in the order sent, except the calls below. Await a fetch whose cookies the next one needs.

`evaluate` calls that pass arguments to the same function run together, so `Promise.all(urls.map(url => page.evaluate(fetchStatus, [url])))` takes as long as the slowest one. They start in the order sent, each once the one before it has returned or reached its first `await`. Any other call sent after them, such as a read, a click or a different function, starts when all of them have finished. Await each call of a function whose steps after an `await` must not mix with those of the next.

A wait (`waitFor`, `waitForVisible`, `waitForText`, `waitUntil`) starts in the order sent and lets calls that act on the page (clicks and other input, navigation, `execute`) run while it waits, so start it together with the call that satisfies it. Everything else sent after it, such as a read, `evaluate` or `fetch`, still waits for it. Await a wait that must finish before a click.

```js
await Promise.all([
  page.waitForVisible("#result"),
  page.click("#search", { expect: expectURLContains("/results") }),
]);
```

An aborted call rejects with an `EokaError` whose `name` is `"AbortError"` (or `"TimeoutError"` for `AbortSignal.timeout`) and whose `cause` is `signal.reason`. Aborting a verified action (`click`, `fill`, `goto` and the rest), `perform` or `step` also asks the server to cancel it when it may have been sent; read the final record with `page.operation(error.operationId).get()`. Aborting any other call stops waiting, not the work. `Page` and `Browser` support `await using`.

## Dialogs and stalled pages

An open JavaScript dialog (`alert`, `confirm`, `prompt` or a "leave this page?" prompt) and a navigation that is still waiting for its response both stop Chrome from answering anything else on that tab. Calls on such a tab reject promptly, say what is in the way and what to do next:

| Code | What happened | Next step |
| --- | --- | --- |
| `DialogOpen` | The call was made on a tab that has a dialog open. | `page.ops.dialogAccept()` or `page.ops.dialogDismiss()` |
| `dialog_open` | An action's own input opened a dialog. The input was sent. | Clear the dialog, then check the page. |
| `NavigationPending` | The tab is waiting for a navigation that has not answered. | Wait, or navigate again with `page.goto(url)`. |
| `navigation_timeout` | A navigation got no response within its deadline. The load was stopped and the tab still shows the previous page. | Allow more time, or check the URL and network. |
| `PageUnresponsive` | The page answers nothing and neither cause is known. | Let it settle, or continue in `browser.newPage(url)`. |

The message keeps the server's own text, including the dialog's message or the pending URL, and ends with the next step. An action that was interrupted after its input was sent reports `navigation_pending` or `page_unresponsive` in the same way as `dialog_open`. All of this needs a server with the `pageBlockers` capability (`browser.hasCapability("pageBlockers")`); without it such calls run into their deadline instead.

```js
try {
  await page.click("#delete", {
    expect: { kind: "hidden", target: "#row" },
  });
} catch (error) {
  if (!isEokaError(error, "dialog_open")) throw error;
  await page.ops.dialogAccept(); // { prompt_text: "Ada" } answers a prompt()
}
```

`error.class` is the PascalCase kind of failure from the first column (`DialogOpen`) and `error.code` is the precise snake_case reason (`dialog_open`), the same for a refused call and for an action, so `isEokaError(error, "dialog_open")` and `isEokaError(error, "DialogOpen")` both match. `error.requestState` says whether the input was sent. On `DialogOpen` and `NavigationPending`, `error.blocker` describes the obstacle: `{ kind: "dialog", dialogType, message, url, elapsedMs }` or `{ kind: "navigation", url, elapsedMs }`. The action codes in `snake_case` come from the operation record, which carries the text but no `blocker`.

```js
try {
  console.log(await page.title());
} catch (error) {
  if (!(error instanceof EokaError) || error.blocker === undefined) throw error;
  if (error.blocker.kind === "dialog") {
    console.log(error.blocker.dialogType, error.blocker.message);
    await page.ops.dialogDismiss();
  } else {
    console.log("still waiting for", error.blocker.url);
    await page.goto("https://example.com"); // or page.ops.reload() to return to the page still displayed
  }
}
```

## Shadow DOM and Turnstile

`page.frames()` lists every frame, including cross-origin OOPIFs. `page.clickShadow(selector, { frameId?, timeoutMs? })` searches the frame's light DOM and every shadow root (closed roots included), maps the matched node's center to viewport coordinates, and clicks with human-like movement. `timeoutMs` bounds the server-side resolution:

```js
const challenge = (await page.frames()).find(frame =>
  frame.url.includes("challenges.cloudflare.com"));
if (challenge) {
  await page.clickShadow('input[type="checkbox"]', { frameId: challenge.id });
}
```

`page.solveTurnstile({ timeoutMs })` is a best-effort helper for interactive Cloudflare challenge pages. The server finds the challenge frame, clicks the checkbox, and waits for the page to leave the challenge state, then resolves with `{ clicks, elapsedMs }` (zero clicks on a normal page). It is not a general CAPTCHA solver.

`timeoutMs` is how long the server tries, from 1 to 120000 ms (default 30000); a value outside that range is refused before anything is sent.

```js
const { clicks } = await page.solveTurnstile({ timeoutMs: 60000 });
```

`page.solveCaptcha({ apiKey, websiteUrl, websiteKey, enterprisePayload?, apiDomain?, callback? })` solves a reCAPTCHA v2 Enterprise challenge through Anti-Captcha and injects the token into the page, resolving with `{ kind, updatedCount, created, callbacks, errors, solverUserAgent? }`. It needs a server built with the `anti-captcha` feature (`browser.supports("page.solve_captcha")`); otherwise it rejects with `UnsupportedMethod`. The solve can take minutes: `timeoutMs` bounds it on the server (default and maximum 600000, 10 minutes), and the SDK waits 10 seconds longer for the answer.

### Automatic challenge handling

`Browser.launch({ autoSolveCloudflare: true })` (and `Browser.connect`) has the server watch every tab and solve full-page Cloudflare challenges as they appear. It does not click Turnstile widgets embedded in normal forms. The Go SDK, CLI (`--auto-solve-cloudflare`) and MCP server (`EOKA_AUTO_SOLVE_CLOUDFLARE=1`) use the same server watcher.

```js
const browser = await Browser.launch({ autoSolveCloudflare: true });
try {
  const page = await browser.newPage("https://example.com/behind-cloudflare");
  console.log(await page.title()); // the page's own title once the challenge clears
} finally {
  await browser.close();
}
```

Tune it with `{ intervalMs, timeoutMs }` (defaults 500 and 30000). The server logs each challenge and result to its stderr. The watcher stops with `browser.close()`.

## Screenshots and recording

```js
const png = await page.screenshot(); // Buffer
await page.screenshot({ format: "webp", quality: 80 });
await page.screenshotToFile({ path: "./full.png", fullPage: true });

const recording = await page.record({ path: "./session.mp4" });
// ...
await recording.stop();
```

File output never overwrites an existing file, and the directory must already exist. Recordings are silent MP4s. For screenshots larger than 16 MiB, use `screenshotToFile`.

## Live view and handoff

When a flow needs a person (an MFA code, a login, a captcha), hand them the page:

```js
const view = await page.handoff("Enter the SMS code");
console.log(`Open ${view.url}`);
let back = await page.waitForHandback({ timeoutMs: 300_000 });
while (back.handoff?.state === "with_human") back = await page.waitForHandback({ timeoutMs: 300_000 });
console.log(back.handoff?.note);
```

`view.url` serves a live view on `127.0.0.1`: the person sees the page and uses mouse and keyboard until they press Hand back. Their input reaches the page as trusted native events. A wait that runs out is not an error: `handoff.state` is still `"with_human"`. `startLiveView({ control })` shows the page without a handoff and `stopLiveView()` ends it, cancelling an open handoff. The URL carries a secret token after `#`; share it only with the person who should control the browser.

## Options

```js
await Browser.launch({
  headless: true,   // default
  sandbox: true,    // default; leave it on
  download: "auto", // "never" fails when Chrome isn't cached
  browserCacheDir: "/opt/eoka/cache",
  viewport: { width: 1280, height: 720, deviceScaleFactor: 1 },
  timeoutMs: 30000,          // deadline for the launch itself
  defaultTimeoutMs: 120000,  // default; for later calls without timeoutMs
  shutdownTimeoutMs: 45000,  // default; how long close() waits before stopping eoka-server
});
```

To install Chrome ahead of time, for example while building a Docker image:

```js
import { installBrowser } from "@cbxss/eoka";
await installBrowser({ browserCacheDir: "/opt/eoka/cache" });
```

`browser.close()` waits up to `shutdownTimeoutMs` for a clean shutdown, then stops eoka-server. Calling it again returns the same promise and result.

To drive a Chrome you already run, use `Browser.connect({ browserWSEndpoint })`. Closing the SDK leaves that browser running.

| Environment variable | Purpose |
| --- | --- |
| `EOKA_BROWSER_CACHE_DIR` | Where Chrome is cached |
| `EOKA_RUNTIME_DIR` | Scratch directory for sessions |
| `EOKA_CHROME_PATH` | Use your own Chrome binary |
| `EOKA_SERVER_BIN` | Use your own `eoka-server` binary |
| `EOKA_NO_SANDBOX` | `1` runs Chrome without its sandbox, for containers that run as root |
| `HTTPS_PROXY`, `NO_PROXY` | Proxy for the Chrome download |

## Internals

`@cbxss/eoka/internal` exports the pieces the SDK is built from, for release tooling and tests: `SidecarTransport`, `detectPlatform`, `selectPlatform` and `releaseManifest`. They follow the SDK's version but may change in any minor release.

## Errors

Every SDK error extends `EokaError` and has a stable `code`:

```js
import { EokaError } from "@cbxss/eoka";

try {
  await page.fill("#name", "Ada");
} catch (error) {
  if (error instanceof EokaError) console.error(error.code, error.message);
  throw error;
}
```

Every `EokaError` has a `class` and a `code`, as in the Go SDK. `error.class` (`ErrorClass`) is the PascalCase kind: a server class such as `DialogOpen` or `Action`, or one of the SDK's own such as `DeadlineExceeded` or `Configuration`. `error.code` (`EokaErrorCode`) is the precise snake_case reason when there is one (`action_timeout`, `dialog_open`) and the class otherwise, and `error.hint` gives the protocol's recovery advice for that reason. `isEokaError(error, code?)` narrows an unknown error and matches `code` against either field, through `cause` chains and aggregated errors:

```js
import { isEokaError } from "@cbxss/eoka";

try {
  await page.click("#save", { expect: { kind: "text", target: "#status", value: "Saved" } });
} catch (error) {
  if (!isEokaError(error, "action_timeout")) throw error;
  console.log(error.requestState, error.receipt?.dispatch);
}
```

When cleanup also fails, the SDK throws an `EokaAggregateError` (`class: "CleanupFailed"`) whose `errors` lists the primary failure first and whose `cause` is that failure; `isEokaError(error, code)` searches `cause` chains and aggregated errors, so it still matches the primary code. A shutdown or startup cleanup that may have left a process running throws `class: "CleanupUncertain"` with the step (`StartupCleanup`, `ShutdownWrite`, `ShutdownTimeout`, `Terminate`, `ForcedKill`) as `code`. `page.fetchBounded(url, { maxBytes })` requires `maxBytes` (0 reads headers only), as in the Go SDK. Option objects are checked key by key, nested ones (`viewport`, `proxy`) and `installBrowser` included, and an unknown key fails with the valid ones listed. A script run that stops early throws `ScriptRunError` with `class: "ScriptStepFailed"` and the failed step's reason as `code`.

`error.stack` includes the line of your code that made the call. A failed action also carries `record`, `receipt` and, as `cause`, the server's own message. `error.requestState` says whether the request was `not_sent`, `may_have_been_sent` or `acknowledged`, and `error.blocker` is set when a dialog or a pending navigation is in the way (see [Dialogs and stalled pages](#dialogs-and-stalled-pages)).

## Linux and Docker

Chrome needs its usual system libraries even in headless mode. On Debian:

```dockerfile
FROM node:24-trixie
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates fonts-liberation libasound2t64 libatk-bridge2.0-0t64 libatk1.0-0t64 \
    libcairo2 libcups2t64 libdbus-1-3 libdrm2 libgbm1 libglib2.0-0t64 libnspr4 \
    libnss3 libpango-1.0-0 libssl3t64 libx11-6 libxcb1 libxcomposite1 libxdamage1 \
    libxext6 libxfixes3 libxkbcommon0 libxrandr2 \
    && rm -rf /var/lib/apt/lists/*
USER node
```

Run as a non-root user (as root, set `EOKA_NO_SANDBOX=1`). On Ubuntu 23.10 and later, AppArmor may block Chrome's sandbox; see [Chromium's AppArmor notes](https://chromium.googlesource.com/chromium/src/+/main/docs/security/apparmor-userns-restrictions.md). Alpine (musl) isn't supported.

## Examples

```sh
node node_modules/@cbxss/eoka/examples/actions.mjs   # fill, a verified click, and a failed expectation
node node_modules/@cbxss/eoka/examples/install-browser.mjs
node node_modules/@cbxss/eoka/examples/offline.mjs
node node_modules/@cbxss/eoka/examples/capture.mjs ./captures
```

## Development

```sh
mise install
npm ci --ignore-scripts --omit=optional
npm run build
npm test
```

[EVALS.md](https://github.com/shrimp-software/eoka-tools/blob/main/clients/node/EVALS.md) describes the real-browser suites that check caller mistakes, misbehaving pages and the examples in this README, and how to run them.

Releases are automatic: merge a version bump to `main` and approve the `npm-prerelease` deployment.
