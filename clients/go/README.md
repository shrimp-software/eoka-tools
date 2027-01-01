# eoka Go client

A Go client for [`eoka`](https://github.com/shrimp-software/eoka), a Rust stealth
Chrome-automation library, via its `eoka-server` sidecar process. This
package spawns `eoka-server` as a child process and drives it over
newline-delimited JSON on stdin/stdout, per the contract in
[`docs/protocol.md`](../../docs/protocol.md).

## Install

```
go get github.com/shrimp-software/eoka-tools/clients/go@latest
```

Requires Go 1.24 or newer. Each eoka-tools release tags the client as `clients/go/vX.Y.Z`, so `@vX.Y.Z` pins a release.

Import it as `eoka`:

```go
import eoka "github.com/shrimp-software/eoka-tools/clients/go"
```

## Quick start

```go
ctx := context.Background()

b, err := eoka.Launch(ctx)
if err != nil {
    log.Fatal(err)
}
defer b.Close(ctx)

page, err := b.NewPage(ctx, "https://your-app.example/form")
if err != nil {
    log.Fatal(err)
}

if _, err := page.Fill(ctx, eoka.Label("User"), "bob"); err != nil {
    log.Fatal(err)
}
receipt, err := page.Click(ctx, eoka.Role("button").Named("Save"),
    eoka.ExpectText(eoka.CSS("#status"), "Saved"),
    eoka.Timeout(10*time.Second),
)
if err != nil {
    log.Fatal(err)
}
fmt.Println(receipt.Outcome, receipt.Elapsed())

png, err := page.Screenshot(ctx)
if err != nil {
    log.Fatal(err)
}
fmt.Println(len(png))
```

`Fetch(ctx, url, FetchOptions{...})` runs `fetch` in the page and fails with
`CodeFetchBodyTruncated` or `CodeFetchBinaryBody` when the body can't be returned
whole; `FetchBounded(ctx, url, options, maxBytes)` returns at most `maxBytes` and
reports `Truncated` instead.

`CaptureState` and `RestoreState` preserve a complete authenticated browser
session. They include CDP cookies (including HttpOnly cookies), local storage,
session storage, the user agent, and the current URL. The SDK returns the
typed state; applications should persist it with owner-only permissions.

`WithProxy` accepts authenticated `socks5://` and `http://` URLs. Credentials
are split from the browser proxy endpoint before the JSON-RPC request and are
never included in client validation errors.

The browser session records verified navigations and actions. `SaveScript`
returns them as eoka-runner YAML (typed text becomes required params unless
`InlineValues` is set), and `RunScript(ctx, yaml, eoka.ScriptRunOptions{Params: ...})`
replays it, returning a `*ScriptRunError` whose `Result` names the failed step,
the steps left and a fresh observation when a step is not verified.
`ShowScript` and `ClearScript` read and reset the recording.

Runnable examples for `Launch`, `Page.Click`, `OperationError` and `EvaluateAs`
are in [`example_test.go`](example_test.go) and on pkg.go.dev. See [`example/main.go`](example/main.go) for a full runnable program
(`go run ./example`) — it requires a real `eoka-server` binary and Chrome,
so it is not part of `go test`.

## Prerequisites

You need a Chrome/Chromium install and an `eoka-server` binary implementing
sidecar protocol **4.0**. The client locates the binary in this order:

1. `eoka.WithServerPath("/path/to/eoka-server")` passed to `Launch` or `Connect`, if given.
2. The `EOKA_SERVER_BIN` environment variable, if set.
3. `eoka-server` on `PATH`. It must report the pinned version in its handshake, or `Launch` fails with
   `CodeProtocolMismatch` (a binary you name in steps 1 and 2 is trusted as is).
4. A prebuilt binary downloaded from this repo's GitHub Releases, pinned to
   [`v0.65.1`](https://github.com/shrimp-software/eoka-tools/releases/tag/v0.65.1).
   Assets are available for linux/amd64, linux/arm64, darwin/amd64, darwin/arm64
   and windows/amd64. The binary is cached under `os.UserCacheDir()/eoka/` and
   verified against the release's published SHA-256 checksums before installation
   (owner-only, at most 512 MiB, written through a unique temporary file).
   Processes that start together share one download, and a dropped connection
   resumes where it stopped.
   Cached versions no launch has used for a week are removed.
   Every later launch hashes the cached binary again and downloads it afresh
   when it no longer matches, and a downloaded server must report the pinned
   version in its handshake or `Launch` fails with `ProtocolMismatch`.
   Asset availability is not a cross-platform browser compatibility guarantee.
   Pass `eoka.WithNoAutoDownload()` to disable this and get
   `eoka.ErrServerBinaryNotFound` if steps 1–3 do not resolve.

How this differs from the Node SDK, and why: Node never looks on `PATH`
(only `serverPath`, `EOKA_SERVER_BIN` or its packaged binary); Go keeps the
`PATH` lookup for `go install`-style setups and version-checks what it finds.
Node embeds each platform
binary's SHA-256 in its npm package, because npm publishes after the release
binaries exist. A Go module is the tagged source, which is fixed before the
release workflow builds the binaries, so Go cannot embed their hashes and
verifies against the release's `SHA256SUMS` instead. Both SDKs take Chrome
from an explicit path first (`WithExecutablePath` here, `executablePath` in
Node), then from `EOKA_CHROME_PATH`. Without either, Node downloads a pinned
Chrome for Testing, while Go lets eoka-server find an installed Chrome. The Go
SDK has no Chrome installer because it stays dependency-free and archive
extraction with integrity checks per platform would be most of its code; to
use the same pinned Chrome, install it once with the Node SDK's
`installBrowser` and point `EOKA_CHROME_PATH` at it.

A server that does not speak this client's sidecar protocol fails with
`ProtocolMismatch` before browser creation, including guidance to provide a
compatible binary. The resolver does not invent
a newer release or fall back to launching an unverified protocol.
For this development checkout, run `cargo build -p eoka-server --release`
from this repo and use `eoka.WithServerPath` or `EOKA_SERVER_BIN` to select
the resulting server.

## Locators and actions

A target is an `eoka.Locator`, built by `CSS("#email")`, `Text("Sign in")`,
`Role("button").Named("Save")`, `Label("Email")`, `Placeholder("Search")` or
`ID("q")`. `Exact()` turns off the default case-insensitive substring match of
text, label and role names. A zero `Locator`, `Named` on a non-role locator or
`Exact` on CSS, placeholder or ID fails with `CodeInvalidParams` before anything
is sent. `ParseLocator("role:button:Save")` reads the one-line form the CLI and
`AgentControl.Target` use (a line without a prefix fails with
`CodeInvalidParams`), and `Locator.Format` writes it back (`Locator.String`
gives the same line for display). `Nth(i)` picks the i-th match when a locator
matches several elements, and `InFrame(frameID)` searches one frame by an ID
from `page.Frames(ctx)`; the one-line form has no place for them, so `Format`
refuses such a locator with `CodeInvalidParams`.
Expectation targets take the same `Locator`.

`Click`, `DoubleClick`, `Type`, `PressKey`, `Submit` and `Drag` take the
expectation that proves them as a required argument, so it can't be forgotten:

```go
page.Click(ctx, eoka.CSS("#save"), eoka.ExpectText(eoka.CSS("#status"), "Saved"))
page.PressKey(ctx, "Enter", eoka.ExpectURLContains("/results"))
```

Passing `nil` fails with `CodeExpectationRequired` before any input. Other
actions prove themselves (`Fill` reads the value back, `Goto` waits for the
document) and take an optional `Expect` option.

Every action method returns `(eoka.Receipt, error)` and takes functional options:

| Option | Effect |
| --- | --- |
| `Expect(e)` | An extra condition that proves the action worked (for `Fill`, `Hover`, `Goto` and the other actions that are not `Expecting`). Build it with `ExpectText`, `ExpectTextContains`, `ExpectURL`, `ExpectURLContains`, `ExpectValue`, `ExpectVisible`, `ExpectHidden`, `ExpectFocused`, `ExpectEnabled`, `ExpectChecked`, `ExpectSelected`, `ExpectDocumentReady`, `ExpectDownloadStarted` or `ExpectAll`. |
| `Timeout(d)` | The action's budget (default 30s; a sooner `ctx` deadline shortens it). `d <= 0` fails with `CodeInvalidParams`. |
| `MissingTarget(d)` | How long a target that matches nothing may stay missing (default 5s). `d <= 0` fails with `CodeInvalidParams`. |
| `Human()` | Human pointer paths for clicks and hovers; human key rhythm for `Fill` and `Type`. On any other action it fails with `CodeInvalidParams`. |
| `WithInputMode(m)` | `InputHuman` (the default with stealth), `InputSequential` (the default without), or `InputBulk` for `Fill` and `Type`; on any other action it fails with `CodeInvalidParams`. |
| `InNewTab()`, `InCurrentOrNewTab()` | Verify the result in a new tab the action opens. |
| `NoWaitForTarget()` | Fail at once, without input, when the target is missing or not actionable. |
| `WithOperationID(id)` | Use your own operation ID (for example from `NewOperationID`) so you hold it before anything is sent. |

`eoka.ActionOptions{...}` is itself an option, for code that builds options as a value.

The methods are `Goto`, `Click`, `DoubleClick`, `Hover`, `Fill`, `Type`,
`Select` (exactly one option, by value or else visible text, like Node's `select`), `SelectValues` (by value), `Upload`, `PressKey`, `Submit`,
`Drag`, `Focus`, `ScrollIntoView`, `Back`, `Forward` and `Reload`. Each one builds
an `eoka.Action` (`Click{Target, Human, Double}`, `Fill{Target, Value, Mode}`,
`Navigate{URL, Referrer, Headers}`, `History{Delta}`, `SelectText{Target, Text}`
for an option's visible label, and so on) and runs it with
`Page.Do(ctx, action, options...)`, which you can call directly to run a list
of actions. `Page.Perform` dispatches an action and returns its
`OperationRecord` without waiting for verification. `Click`, `Type`,
`PressKey`, `Submit` and `Drag` are not `Action`s on their own: their
`Expecting(expect)` method makes one, so `Do` and `Perform` cannot be handed
them without an expectation (`page.Do(ctx, eoka.Click{Target: t}.Expecting(eoka.ExpectURLContains("/done")))`).
`AgentStepRequest.Action` is an `AgentAction`, which also takes them bare.

An action returns a nil error only when its operation finished, its outcome and
its receipt's outcome are both `verified_complete`, and it carries no error
code. The `Receipt` says what happened: `Outcome`, `Dispatch`, `Verification`,
`Effect`, `TargetID`, `DestinationTargetID`, `DownloadGUID` and `Elapsed()`.
Anything else is an `*eoka.OperationError` whose `Err` is an `*eoka.Error` with
the record's code, so `errors.Is(err, eoka.CodeActionTimeout)` works.
`Uncertain` is false only when nothing was dispatched; otherwise the input may
have landed, and `Operation`/`WaitOperation` recover the record. Actions are
never replayed automatically.

A click, typing, key press, submit or drag with a nil expectation fails
before dispatch with `CodeExpectationRequired`; `NotSent(err)` is true and
`Uncertain` false. The `Expect` option does not apply to them (their
expectation is the argument) and fails with `CodeInvalidParams`.

`NewPage(ctx, url, options...)` opens an empty tab and, when `url` is not empty,
navigates it with a verified `Goto` using `options`. If that navigation fails the
tab is closed and the navigation error is returned (joined with the close error
if closing fails too). If `ctx` ends while `browser.new_page` is in flight, the
late tab is closed in the background; `Close` waits for that cleanup and reports
its failure.

## Deadlines

One rule covers actions, waits, `SolveTurnstile`, `WaitOperation`,
`RunScript` and the agent calls: the budget is the call's `Timeout` (or its
default), and a sooner `ctx` deadline shortens it but never lengthens it.

An action's server budget is its `Timeout`, or 30s without one. When `ctx` has
no deadline the client waits that budget plus a 10s grace. When `ctx` ends
sooner, the budget shrinks to the time remaining less a grace of up to 10s
(half the remaining time for short deadlines), so the server reports a verified
timeout before the context ends; a long `ctx` never stretches the budget past
`Timeout` or 30s. A still-running operation at the deadline returns an uncertain
`OperationError` (`OperationRunning`, or the context's deadline error).

Every other call made with a context that has no deadline gets a 120s default
deadline, extended to any server-side wait it requests plus 10s. Expiry returns
an error that matches `errors.Is(err, context.DeadlineExceeded)` and names the
method. `WithDefaultTimeout(d)` changes the default for `Launch` or `Connect`
(`d <= 0` fails with `CodeInvalidParams`), and `WithoutDefaultTimeout()` turns
it off. `server.shutdown` and `browser.close` never get one.
`WaitUntil(ctx, expectation)` waits for any expectation, such as
`ExpectText(eoka.Text("Total"), "42")`; `WaitForVisible(ctx, locator)`
is `WaitUntil` with `ExpectVisible`. `WaitFor`, `GetText`, `GetAttribute` and
`Exists` take a CSS selector string, because the server reads by CSS. Waits
run for 30s, or for `eoka.Timeout(d)` passed as a trailing option
(`page.WaitForText(ctx, "Done", eoka.Timeout(2*time.Minute))`), ending sooner
when `ctx` does. `RunScript` takes `ScriptRunOptions.Timeout` (default 5m).
`AgentObserve` waits up to 3s for the page to settle and `AgentStep` up to 10s,
less when `ctx` ends sooner.

A `Browser` and its pages are safe to use from several goroutines. Calls on
different pages run at the same time. On one page, `GET` and `HEAD` calls of
`Fetch` run at the same time (up to 32) and so do the reads `Title`, `URL`,
`Text`, `Content`, `GetText`, `GetAttribute`, `Exists` and `Frames` (up to 32 too).
Everything else on that page runs one call at a time in the order sent, except
the calls below. Wait for a fetch whose cookies the next one needs.

`Evaluate` calls that pass arguments to the same function run together. They
start in the order sent, each once the one before it has returned or reached its
first `await`. Any other call sent after them, such as a read, a click or a
different function, starts when all of them have finished. Wait for each call of
a function whose steps after an `await` must not mix with those of the next.

A wait (`WaitFor`, `WaitForVisible`, `WaitForText`, `WaitUntil`) lets calls that
act on the page (clicks and other input, navigation, `Execute`) run while it
waits, so another goroutine can run the call that satisfies it. Everything else
sent after it, such as a read, `Evaluate` or `Fetch`, still waits for it.

## Managed launch options

`Launch` remains headless by default. `WithVisible()` or `WithHeadless(false)`
requests a visible browser. Existing user-agent, timezone, proxy, profile and
viewport options remain available.

| Option | Behavior |
| --- | --- |
| `WithExecutablePath(path)` | Select an absolute Chrome executable path; an invalid explicit executable fails without discovery or fallback. |
| `WithRuntimeDir(path)` | Use an absolute writable runtime root for private per-browser temporary files. The root remains caller-owned; only the owned unique child is removed. |
| `WithSandbox(enabled)` | Chrome sandbox policy, `true` by default. Pass `false` only where the environment cannot provide a sandbox (some containers and CI runners); `EOKA_NO_SANDBOX=1` does the same for every launch. Unsupported sandbox environments fail without retrying unsandboxed. |
| `WithViewport(width, height)` | CSS viewport dimensions, both positive and at most 10000000. |
| `WithDeviceScaleFactor(scale)` | Finite positive DPR, effective default 1. It may be set without supplying dimensions. |
| `WithAutoSolveCloudflare(interval, timeout)` | Have the server watch every tab and solve full-page Cloudflare challenges. Zero durations use 500ms and 30s. Also accepted by `Connect`; requires the `cloudflareAutoSolve` capability. |

Executable/runtime paths, dimensions and DPR are validated before downloading or
starting the sidecar. Runtime storage is separate from the installed-browser
cache and durable operation store. An explicit `WithUserDataDir` profile is
caller-owned and is not deleted on shutdown. Explicit executable/runtime/sandbox
requests that cannot be honored by reusing an active profile fail rather than
silently ignoring the requested policy.

```go
b, err := eoka.Launch(ctx,
    eoka.WithServerPath("/absolute/path/to/eoka-server"),
    eoka.WithExecutablePath("/absolute/path/to/chrome"),
    eoka.WithRuntimeDir("/absolute/path/to/private-runtime"),
    eoka.WithViewport(640, 360),
    eoka.WithDeviceScaleFactor(2),
)
if err != nil {
    log.Fatal(err)
}
defer b.Close(ctx)
```

`Page.SolveTurnstile(ctx)` clicks a Cloudflare Turnstile checkbox
until the page leaves the challenge and returns `TurnstileResult{Clicks, Elapsed}`;
a normal page returns zero clicks. It tries for 30s, or `eoka.Timeout(d)` up
to 2m, ending sooner when `ctx` does.

`Browser.SessionInfo()` returns `BrowserSessionInfo{Ownership, BrowserVersion}`.
Ownership is `BrowserOwnershipOwned` (`"owned"`) or
`BrowserOwnershipBorrowed` (`"borrowed"`), as reported by the actual session.
Launch can be borrowed when a legacy launch reuses an existing profile.
`BrowserVersion` is Chrome's actual CDP product/version, not a spoofed user agent.

## Attach to existing Chrome

`Connect` starts a private sidecar and attaches to a separately running Chrome.
It requires a `ws://host:port/devtools/browser/<id>` browser endpoint; HTTP URLs,
page endpoints and TLS `wss://` endpoints are not supported. Obtain the browser
endpoint from Chrome's DevTools discovery output.

```go
b, err := eoka.Connect(ctx, browserWSEndpoint,
    eoka.WithServerPath("/absolute/path/to/eoka-server"),
)
if err != nil {
    log.Fatal(err)
}
defer b.Close(ctx)

tabs, err := b.Tabs(ctx)
if err != nil {
    log.Fatal(err)
}
if len(tabs) != 0 {
    page := b.Page(tabs[0].ID)
    text, err := page.Text(ctx)
    fmt.Println(text, err)
}
```

`page.Frames(ctx)` lists a page's frames (`FrameInfo{ID, URL, Name}`), and
`page.ClickShadow(ctx, selector, eoka.ClickShadowOptions{FrameID: id})` clicks
through closed shadow roots and returns where it clicked (`ShadowClick`); it is
a primitive, so nothing verifies the click's effect.

Existing page IDs come from `Tabs`. `Browser.Page(pageID)` constructs a local
handle without opening a tab or changing its metrics; the server validates the
ID when a page method is called. Attachment does not alter existing viewports.
`Connect` always reports borrowed ownership. Closing the Go session disconnects
and reaps its sidecar without closing external Chrome or deleting the user profile.
`CloseTab` and `Page.Close` remain deliberate destructive tab operations.

`Launch` takes `LaunchOption`s and `Connect` takes `ConnectOption`s, so a
launch-only option such as `WithHeadless` passed to `Connect` is a compile
error. `WithServerPath`, `WithStderr`, `WithNoAutoDownload`,
`WithDefaultTimeout` and `WithAutoSolveCloudflare` work with both.

## Page viewport control

`Page.SetViewport(ctx, width, height, scale)` explicitly changes CSS dimensions
and DPR on either a launched or borrowed page. Width/height must be positive and
at most 10000000; scale must be finite and positive. Invalid values are rejected
locally before sending a request. Both page viewport methods require advertised
server support.

```go
if err := page.SetViewport(ctx, 640, 360, 2); err != nil {
    log.Fatal(err)
}
png, err := page.Screenshot(ctx)
if err != nil {
    log.Fatal(err)
}
fmt.Println(len(png))
if err := page.ResetViewport(ctx); err != nil {
    log.Fatal(err)
}
```

A 640×360 CSS viewport at DPR 2 produces a 1280×720 viewport PNG.
`ResetViewport` clears emulation and restores native window content dimensions
and DPR, not the configured launch override.

## Errors

Failures from `eoka-server` and from argument checks are `*eoka.Error`, with
`Class` (the protocol's coarse `eoka.ErrorClass`, such as `ClassDialogOpen`),
`Detail` (the precise reason: an `eoka.Code` such as `CodeDialogOpen`, with its
hint and context), `Message` and the raw `Data` (`json.RawMessage`: error
details, operation IDs, receipts and nested CDP errors). Action failures wrap it
in `*eoka.OperationError`.

`ErrorClass` and `Code` values are themselves errors, so `errors.Is` matches
either through any wrapping. Match the `Code` for a specific condition; it is the
same whether a page read or an action reported it:

```go
_, err := page.Click(ctx, eoka.CSS("#save"), eoka.ExpectText(eoka.CSS("#status"), "Saved"))
switch {
case errors.Is(err, eoka.CodeDialogOpen):
    // a dialog is in the way
case errors.Is(err, eoka.CodeActionTimeout):
    // the action ran out of time; check OperationError.Uncertain
case errors.Is(err, eoka.CodeInvalidParams):
    // a local argument check failed before anything was sent
case errors.Is(err, eoka.ErrClosed):
    // the session ended; start a new Browser
}
```

`Code.Hint()` gives the protocol's recovery advice and `Code.Class()` its class.
Both sets of constants are generated from the protocol. `Error.Blocker()`
returns the dialog (type, message) or pending navigation (URL) behind a
`ClassDialogOpen` or `ClassNavigationPending` error. `eoka.NotSent(err)` is true
when the request provably never left the SDK, so repeating it is safe: a
refused argument, a missing capability or method, a context already done, or
a closed session.

Errors the SDK raises itself carry a class and code too: `ClassTransport` with
`CodeSessionClosed` (these also match `eoka.ErrClosed`), `ClassDeadlineExceeded`
with `CodeDeadlineExceeded` (also `context.DeadlineExceeded`), `ClassCancelled`
with `CodeCancelled` (also `context.Canceled`), `ClassCapabilityUnavailable`
with `CodeCapabilityUnavailable`, `ClassProtocol` or `ClassEvaluation` with
`CodeDecodeFailed`, `CodeLaunchFailed` when the server binary cannot be found,
downloaded, verified or started (`ErrServerBinaryNotFound` is one),
`ClassProtocolMismatch` with `CodeProtocolMismatch` for a failed or
incompatible handshake, and `CodeCleanupFailed` or `CodeCleanupUncertain` when
closing a tab or shutting down did not finish; `Close` with a context that ends
first returns `CodeCancelled` or `CodeDeadlineExceeded`. `errors.Unwrap` returns the
underlying cause.

```go
var eErr *eoka.Error
if errors.As(err, &eErr) {
    fmt.Println(eErr.Class, eErr.Code(), eErr.Code().Hint())
}
```

A page that cannot answer is reported promptly by servers advertising the
`pageBlockers` capability, with its own code: `DialogOpen`
(`ClassDialogOpen`) while a JavaScript dialog is open, `NavigationPending`
(`ClassNavigationPending`) while the main frame waits for a navigation
response, and `PageUnresponsive` (`ClassPageUnresponsive`) when the page
answers nothing and neither is known. For the first two, `Data` carries
`blocker`: `{"kind":"dialog","dialogType","message","url","elapsedMs"}` or
`{"kind":"navigation","url","elapsedMs"}`, next to the `detail` that names the
remedy.

Transport-level failures (the server process died, its pipes closed, an invalid
response, unknown/duplicate response ID or mid-message EOF) fail the transport and
reject pending and future calls. Message-limit errors retain `MessageTooLarge`.
The transport correlates replies by safe positive integer IDs, including out-of-order
operation controls, and accepts JSON results including arrays, scalars and null.
Messages are bounded to the smaller of the server's limit and 32 MiB, excluding the
newline. Outstanding requests are bounded to the smaller of the server's limit and
128; cancelling a sent request does not free its remote slot until its reply arrives.

Every method takes a `context.Context`. Cancellation abandons the local waiter.
When `ctx` is cancelled (not timed out) while an action from `Do`, its
shorthands, `Perform` or `AgentStep` may be running, the SDK also sends
`operations.cancel` for it; other calls are not cancelled remotely. A late reply for
that abandoned request is discarded without poisoning unrelated calls.
`*eoka.OperationError` retains `OperationID`, `Record`, `Receipt` when available and
an `Uncertain` flag, and unwraps the original context/protocol/transport error.
Inspect the operation/receipt before another action; a lost response is not proof
that nothing happened. Use `CancelOperation` to cancel an operation by ID.
`Browser.CloseTab` returns an error matching `CodeCleanupFailed` when held-input
cleanup fails after the tab has already closed; treat the tab as closed in that case.

## Protocol and capabilities

`Launch` and `Connect` send `server.hello` with protocol 4.0 before creating
a browser session. The client requires major 4; server/core
package versions are diagnostic information, not substitutes for protocol
compatibility. `Browser.ServerInfo()` returns the negotiated versions, supported
methods, capabilities and server limits. Missing required launch or connect support,
shutdown support or valid session metadata fails with cleanup of the private sidecar.
Every convenience API requires its method to be advertised before transmission.
Optional capabilities are interpreted: durable actions/recovery require
`durableActions`; explicit operation cancellation requires `operationCancellation`.

`Page.Screenshot(ctx)` returns a viewport PNG. `ScreenshotWith(ctx,
ScreenshotOptions{Format, Quality, Clip, FullPage})` returns other formats and
regions, and `ScreenshotToFile(ctx, path, options)` writes the image itself and
returns an `Artifact`; use it past the 16 MiB inline limit
(`ClassScreenshotTooLarge`). `Page.Record(ctx, path, RecordOptions{FPS})`
starts a silent MP4 recording; `Stop` returns its `Artifact`, `Status` and
`Cancel` read or end it. These need the `screenshotOptions`, `screenshotFile`
and `nativeRecording` capabilities. `Browser.Recording(id)` reattaches to a
recording by ID. A failed recording's `*eoka.Error` carries the recording's
class and code, and `Error.Data` holds `recordingId`, the terminal `recording`
record (with its failure stage and cleanup uncertainty), `path` and any
retained `partialPath`.

The `ops` subpackage (`github.com/shrimp-software/eoka-tools/clients/go/ops`)
has a typed method for every `eoka` CLI operation, generated from the protocol
schema: cookies, storage, dialogs, console and page errors, network recording
and interception, downloads, JavaScript policy and more.

```go
client := ops.New(page)
cookies, err := client.Cookies(ctx)
if err != nil {
    log.Fatal(err)
}
fmt.Println(cookies)
answer := "Ada"
if _, err := client.DialogAccept(ctx, ops.DialogAcceptInput{PromptText: &answer}); err != nil {
    log.Fatal(err)
}
entries, err := client.Console(ctx, ops.ConsoleInput{})
if err != nil {
    log.Fatal(err)
}
fmt.Println(entries)
```

Optional input fields are pointers or `omitempty`. Catalog actions such as
`client.Reload` return an `eoka.OperationRecord` without verifying the outcome;
`Page.Reload` is the verified form.

`Page.Invoke(ctx, method, params, &result)` calls any page-scoped server method
by name and adds the page ID, without changing your map. The server serves every `eoka` CLI operation this
way under its catalog name. The `ops` package's `Method*` constants name them (`ops.MethodConsole`,
`ops.MethodCookies`), and `ops.Methods()` lists them all.

`Browser.Operations(ctx, eoka.OperationListOptions{Limit: 20})` lists the
operations the server remembers, newest first.
`Operation` and `WaitOperation` recover an action's record after a lost
response; `WaitOperation` waits 30s, or `eoka.Timeout(d)`, ending sooner when `ctx` does.
Calls on a closed session, or after eoka-server exits, fail with errors that
match `eoka.ErrClosed`.
See [docs/operations.md](../../docs/operations.md) for JSON expectations and durable recovery.

## Shutdown

`Browser.Close` sends `server.shutdown`, rather than treating `browser.close` as
process teardown. It is idempotent: concurrent/repeated calls share one shutdown
and one process reap. Failed or cancelled launch/attachment also requests shutdown
before returning an error.

Cleanup has a 45-second hard grace, allowing the server's protected launch and
owned-Chrome cleanup to finish before forced sidecar termination. An earlier
`Close` caller-context cancellation returns a `CodeCancelled` or `CodeDeadlineExceeded` error (matching `ctx.Err()`) **locally**, while owned
cleanup continues in the background until completion or the hard grace; call
`Close` again with a live context to wait for that same cleanup. Launch/attachment
failure waits for this bounded cleanup even if its context was cancelled.
After the sidecar exits, inherited stderr-pipe draining has a separate one-second
bound so a descendant holding that pipe cannot make process reaping wait forever.
Borrowed Chrome remains external to sidecar process ownership. Graceful shutdown,
EOF and normal failure can run cleanup; forced sidecar termination or an abrupt
SIGKILL cannot guarantee that Rust destructors run or owned temporary files are
removed. Do not infer cleanup success after a hard termination.

## Testing

`go test ./...` requires neither Chrome nor a real `eoka-server`. Most tests use
an in-memory `io.Pipe` server; lifecycle tests launch the Go test executable as a
protocol fixture to exercise actual process shutdown/reaping. Coverage includes
handshake rejection, capability gating, out-of-order waits, split UTF-8 and partial
lines, malformed/unknown/duplicate IDs, message bounds, safe-ID exhaustion,
local cancellation and operation recovery without replay, preserved structured
errors, managed option validation, launch/attachment ownership metadata, existing
tab access, viewport request validation and method gating, cleanup after
failed/cancelled launch or attachment and in-flight waits, and forced
termination/reaping of an unresponsive sidecar. These fixtures do not prove real
Chrome ownership or screenshot dimensions; those require separate browser smoke
coverage.
Use `go test -race ./...` for concurrent transport/lifecycle coverage.
