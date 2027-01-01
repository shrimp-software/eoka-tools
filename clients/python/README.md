# eoka for Python

Python SDK for [eoka](https://github.com/shrimp-software/eoka-tools): drive a real, stealthy Chrome with actions that are verified before they return. It is a thin client for the `eoka-server` sidecar, generated from the same operation catalog as the Node and Go SDKs.

```sh
pip install eoka
```

Until the first release on PyPI, install it from the repository: `pip install "eoka @ git+https://github.com/shrimp-software/eoka-tools#subdirectory=clients/python"`.

Requires Python 3.11 or newer and has no dependencies. Every call is typed (`py.typed`; checked with mypy and pyright in strict mode). Supported platforms: Linux x64/arm64, macOS x64/arm64, Windows x64.

eoka-server drives an installed Chrome. It finds one on its own, or pass `executable_path` (or set `EOKA_CHROME_PATH`). Unlike the Node SDK, the Python SDK does not download Chrome for Testing, so it stays dependency-free like the Go SDK; to use the pinned Chrome for Testing build, install it once with the Node SDK's `installBrowser()` and pass its path.

## Quick start

```python
import asyncio

import eoka
from eoka import expect_text, label, role


async def main() -> None:
    async with eoka.launch() as browser:
        page = await browser.new_page("https://example.com/login")
        await page.fill(label("Email"), "ada@example.com")
        await page.click(role("button", name="Sign in"), expect=expect_text("css:h1", "Welcome"))
        print(await page.title())
        await page.screenshot_to_file("/tmp/welcome.png")


asyncio.run(main())
```

The same API without `async`, for scripts and notebooks:

```python
from eoka import expect_url_contains, sync

with sync.launch() as browser:
    page = browser.new_page("https://example.com")
    page.click("text:More information", expect=expect_url_contains("iana.org"))
    print(page.url())
```

`eoka.sync` is generated from the async classes, so every method, argument and docstring matches. It runs the async client on a private event loop thread, so it also works inside a running loop, such as Jupyter, and a sync `Browser` can be shared between threads.

`Browser`, `Page` and `Recording` are not built directly; their constructors raise `TypeError`. `launch()` returns something you can `await` or use with `async with`; `async with` closes the browser when the block ends, also when it raises. A browser that is never closed keeps eoka-server and Chrome running until your process exits.

## Locators

A string target is a one-line locator: `css:`, `text:`, `role:`, `label:`, `placeholder:` or `id:` before the value, and `=` instead of the first `:` matches exactly (`text=Sign in`, `role=button:Save`; `role:button:Save` is a button named Save). A string without a known prefix is refused before anything is sent, so a bare `"#submit"` never guesses. The functions build the same values:

```python
from eoka import by_id, css, label, parse_locator, placeholder, role, text

submit = role("button", name="Save", exact=True)
third_row = css("tr.result").nth(2)
in_frame = text("Accept").in_frame("F1")
assert parse_locator("role=button:Save") == submit
assert submit.format() == "role=button:Save"
fields = [label("Email"), placeholder("Search"), by_id("main")]
```

`nth(i)` picks the i-th match in document order and `in_frame(frame_id)` searches one frame from `page.frames()`. Locators are frozen dataclasses, so they compare by value and can be dictionary keys.

## Actions

Every action returns once its result is verified and gives back a `Receipt`. Click, `type`, `press_key`, `submit` and `drag` cannot know on their own that they worked, so they take a required `expect`: the condition that proves it. Fill, select, upload, focus, hover, scroll and navigation verify themselves; fill, select, upload, hover and navigation also take an optional `expect` (for focus and scroll, pass one through `page.do`).

```python
from eoka import InputMode, expect_all, expect_text, expect_url_contains


async def checkout(page: eoka.Page) -> None:
    await page.goto("https://shop.example/cart")
    await page.fill("label:Card number", "4242424242424242", mode=InputMode.BULK)
    await page.select("css:#country", "NL")
    receipt = await page.click(
        "role:button:Pay",
        expect=expect_all(expect_url_contains("/thanks"), expect_text("css:#status", "Paid")),
        timeout=20,
    )
    print(receipt.outcome, receipt.elapsed)
```

Build expectations with `expect_text`, `expect_text_contains`, `expect_url`, `expect_url_contains`, `expect_value`, `expect_visible`, `expect_hidden`, `expect_focused`, `expect_enabled`, `expect_checked`, `expect_selected`, `expect_document_ready`, `expect_download_started` and `expect_all`.

- **Actions:** `goto`, `back`, `forward`, `reload`, `fill`, `type`, `select` (by option `value`, or visible text), `upload`, `hover`, `focus`, `scroll_into_view`, `click`, `double_click`, `press_key`, `submit`, `drag`. In a stealth session (the default) click, hover, fill and type already move the pointer along a human path and type with human rhythm (about 240 ms a character; long text speeds up to fit `timeout`); `human=True` asks for that without stealth, and `mode=InputMode.SEQUENTIAL` types at machine speed.
- **Reads:** `text`, `content`, `title`, `url`, `get_text`, `get_attribute`, `exists`, `frames`. `get_text`, `get_attribute`, `exists` and `wait_for` take a CSS selector, because the server reads by CSS.
- **Waits:** `wait_until(expectation)` for any expectation, plus `wait_for` (CSS), `wait_for_visible` (any locator) and `wait_for_text`.
- **JavaScript:** `evaluate(fn, *args)` calls a function given as source with JSON arguments and returns its JSON result; `execute` discards the result; `evaluate_raw` and `execute_raw` run a script.
- **Raw input:** `mouse_move`, `mouse_down`, `mouse_up`, `key_down`, `key_up`, `release_all_inputs`. They verify nothing; release held input in a `finally`.

`page.do(action)` runs any action value and returns its verified receipt. Actions that need proof are only accepted in their `expecting` form, so the type checker rejects `page.do(Click(...))`:

```python
from eoka import Click, Fill, Navigate, expect_visible


async def run(page: eoka.Page) -> None:
    await page.do(Navigate("https://example.com", referrer="https://news.example"))
    await page.do(Fill("label:Search", "eoka"))
    await page.do(Click("role:button:Search").expecting(expect_visible("css:.results")))
```

`page.perform(action)` starts an action and returns its `OperationRecord` as soon as the server admits it, without waiting for verification; follow it with `browser.wait_operation(record.id)`. `browser.operations(limit=..., before=...)` lists recent operations, newest first.

## Errors

Every failure is an `EokaError` with two levels: `error_class` is the coarse kind (`ErrorClass.ACTION`, `ErrorClass.DIALOG_OPEN`, ...) and `code` the precise reason (`Code.TARGET_UNAVAILABLE`, `Code.ACTION_TIMEOUT`, ...). Both are string enums that compare equal to the wire values, and a value newer than the SDK stays a plain string. `hint` is the recovery advice. `err.matches(...)` and `eoka.is_eoka_error(err, ...)` also look through `__cause__` chains and exception groups.

An action that does not verify raises `OperationError`, which carries the `operation_id`, the `record` and the `receipt`. `request_state` says whether a request may have had an effect, and `uncertain` says whether input may have reached the page:

```python
from eoka import Code, OperationError, expect_url_contains


async def submit_order(browser: eoka.Browser, page: eoka.Page) -> None:
    try:
        await page.click("role:button:Place order", expect=expect_url_contains("/confirmed"), operation_id=eoka.new_operation_id())
    except OperationError as error:
        if error.not_sent:
            raise
        if error.uncertain:
            record = await browser.wait_operation(error.operation_id)
            print("the click may have landed:", record.state, record.outcome)
            return
        if error.code == Code.TARGET_UNAVAILABLE:
            print("no such button:", error.hint)
        raise
```

Actions are never repeated automatically. Repeat one yourself only when `not_sent` is true, or after `browser.wait_operation` shows it did not run.

### Dialogs and stalled pages

An open JavaScript dialog or a navigation still waiting for its response stops Chrome from answering anything else on that tab. Calls on such a tab fail promptly with a typed `blocker` (`PageBlocker`: `kind`, `dialog_type`, `message`, `url`, `elapsed`) and a message that ends with the next step:

| Class or code | What happened | Next step |
| --- | --- | --- |
| `DialogOpen` | The call was made on a tab that has a dialog open. | `page.ops.dialog_accept()` or `page.ops.dialog_dismiss()` |
| `dialog_open` | An action's own input opened a dialog. The input was sent. | Clear the dialog, then check the page. |
| `NavigationPending` | The tab is waiting for a navigation that has not answered. | Keep waiting, or navigate again with `page.goto(url)`. |
| `PageUnresponsive` | The page answers nothing and neither cause is known. | Let it settle, or continue in `browser.new_page(url)`. |

## Timeouts and cancellation

All durations are seconds as `float`. For an action, `timeout` is the whole budget the server has (default 30 s); the SDK waits 10 s longer for the answer, then raises `DeadlineExceeded`. `missing_target` is how long a target that matches nothing may stay missing (default 5 s). For calls that wait on the page (`wait_until` and the other waits, `browser.wait_operation`, `observe`, `step`, `run_script`, `click_shadow`, `solve_turnstile`) `timeout` is the server-side wait, and the SDK again waits 10 s longer. For a plain request it is the deadline for the answer; without one, a call is abandoned after `default_timeout` (120 s, or the server's own default wait plus 10 s when that is longer; `launch(default_timeout=None)` turns it off). Zero, negative, NaN, boolean and out-of-range timeouts are refused before sending with `Code.INVALID_PARAMS`.

An expired local deadline undoes nothing: the error's `request_state` is `MAY_HAVE_BEEN_SENT`. Cancelling a task that runs an action, `perform` or `step` (`task.cancel()`, `asyncio.timeout`) also asks the server to cancel that operation; read its final record with `browser.operation(operation_id)`. Cancelling any other call stops waiting, not the work.

Calls can run concurrently with `asyncio.gather`. The server accepts a limited number of requests at once (`browser.server_info.limits.max_in_flight`); calls beyond it wait inside the SDK and fail with `NOT_SENT` if their deadline passes first.

Calls on different pages run at the same time. On one page, `GET` and `HEAD` calls of `page.fetch` run at the same time (up to 32) and so do the reads `title`, `url`, `text`, `content`, `get_text`, `get_attribute`, `exists` and `frames` (up to 32 too). Everything else on that page runs one call at a time in the order sent, except the calls below. Await a fetch whose cookies the next one needs.

`evaluate` calls that pass arguments to the same function run together, so `asyncio.gather(*(page.evaluate(fetch_status, url) for url in urls))` takes as long as the slowest one. They start in the order sent, each once the one before it has returned or reached its first JavaScript `await`. Any other call sent after them, such as a read, a click or a different function, starts when all of them have finished. Await each call of a function whose steps after an `await` must not mix with those of the next.

A wait (`wait_for`, `wait_for_visible`, `wait_for_text`, `wait_until`) starts in the order sent and lets calls that act on the page (clicks and other input, navigation, `execute`) run while it waits, so `asyncio.gather` can run it with the call that satisfies it. Everything else sent after it, such as a read, `evaluate` or `fetch`, still waits for it. Await a wait that must finish before a click.

## Agents

`observe()` returns the page's interactive controls, each with a `target` that `step` accepts, and `step()` runs one action and returns its result with a fresh observation:

```python
from eoka import Fill, PressKey, expect_url_contains


async def search(page: eoka.Page) -> None:
    view = await page.observe(role="textbox")
    box = view.controls[0]
    await page.step(Fill(box.target, "eoka browser"))
    result = await page.step(PressKey("Enter").expecting(expect_url_contains("q=")))
    print(result.status, result.observation)
```

In `"verify"` mode (the default) clicks, typing and key presses need an expectation; `mode="explore"` runs them and reports what it saw. A failed action is reported in the result, not raised.

The session records verified navigations and actions. `save_script()` returns them as eoka-runner YAML and `run_script(yaml, params=...)` replays it; a run that stops early raises `ScriptRunError`, whose `result` names the failed step and carries a fresh observation. `capture_state()` returns a `BrowserState` (`cookies`, `user_agent`, `url`, `local_storage`, `session_storage`; plain JSON, so `json.dumps` it and store it owner-only) and `restore_state(state)` brings it back in another session; camelCase keys are refused before sending.

When a flow needs a person (an MFA code, a login, a captcha), `view = await page.handoff("Enter the SMS code")` returns a live view on 127.0.0.1; give the person `view.url` (it carries a secret token after `#`). They see the page and use mouse and keyboard, with their input reaching the page as trusted native events, until they press Hand back. `await page.wait_for_handback(timeout=300)` returns once they have, with `handoff.state` `RETURNED` and their `note` (untrusted text); a wait that runs out is not an error and leaves the state `WITH_HUMAN`. `start_live_view(control=...)` shows the page without a handoff and `stop_live_view()` ends it.

## Everything else

`page.ops` exposes every page-scoped operation in the eoka catalog, generated from it with typed arguments and results: console and error logs, cookies and storage, network recording and interception, downloads, dialogs and more. Results are the wire shapes (`TypedDict`), on purpose.

```python
async def debug(page: eoka.Page) -> None:
    await page.ops.network_record_start()
    print(await page.ops.console(clear=True))
    print(await page.ops.cookies())
```

Also on `Page`: `screenshot` / `screenshot_to_file` (PNG, JPEG or WebP, clip or full page), `record(path)` for a native MP4 (`await recording.stop()` returns the artifact), `set_viewport` / `reset_viewport`, `fetch` and `fetch_bounded` (requests from the page's origin and cookies), `solve_turnstile`, `solve_captcha`, `click_shadow`. On `Browser`: `new_page`, `page(id)`, `tabs`, `pages`, `close_tab`, `recording(id)`, `operation`, `wait_operation`, `cancel_operation`, `operations`, `server_info` and `session_info`. `launch(auto_solve_cloudflare=True)` has the server solve Cloudflare challenges in every tab.

`eoka.connect("ws://127.0.0.1:9222/devtools/browser/<id>")` attaches to a Chrome you started; `close()` then disconnects and leaves that Chrome and its tabs running.

## Lifecycle and the server binary

`browser.close()` stops eoka-server, and Chrome too when eoka launched it. Shutdown has a 45 s grace, after which the server's whole process group is killed. Every `close` call shares one shutdown, which finishes even if the caller is cancelled, and a later `close` reports its result. `page.close()` closes that tab; `browser.page(id)` and `browser.pages()` only make handles and close nothing.

eoka-server runs in its own process group (session on POSIX). If your Python process dies without closing, the server sees its stdin close and shuts Chrome down; the test suite `SIGKILL`s the owning process with real Chrome and checks that nothing is left running.

The SDK finds eoka-server in this order:

1. `server_path=` on `launch` or `connect`,
2. the `EOKA_SERVER_BIN` environment variable,
3. `eoka-server` on `PATH`, which must report this package's version,
4. a download of the matching release from GitHub, verified against the SHA-256 checksum embedded in the published package (or the release's `SHA256SUMS` for a build from source) and cached in the user cache directory (`~/.cache/eoka`, `~/Library/Caches/eoka` or `%LOCALAPPDATA%\eoka`); processes that start together share one download, a dropped connection resumes where it stopped, and cached versions no launch has used for a week are removed. Pass `auto_download=False` to refuse downloads.

The SDK and eoka-server versions are pinned together, like the Node and Go SDKs. Server output is logged to the `eoka.server` logger at `DEBUG`, and the last lines are attached to launch failures.

## Development

```sh
cd clients/python
python -m pip install -e . pytest mypy pyright ruff
ruff check . && ruff format --check . && mypy && pyright
python -m pytest
```

The tests run against a scripted fake server (`tests/fake_server.py`) and need no browser. With `EOKA_RELIABILITY_SERVER` (an eoka-server binary) and optionally `EOKA_RELIABILITY_CHROME` set, `tests/test_real_browser.py` also drives real Chrome. `ops.py`, `_codes.py` and `_waits.py` are generated by `clients/node/scripts/generate-protocol.mjs` and `sync.py` by `scripts/generate_sync.py`; `api.txt` is the public API snapshot (`python scripts/api_snapshot.py`).
