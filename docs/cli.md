# CLI guide

Feature notes for the `eoka` CLI. Run `eoka <command> --help` for every flag.

Plain output is for people: an action prints one line such as
`click: verified_complete (42 ms)`, and `view` prints the title, headings and
one line per control (`TARGET role "name" [flags]`). Programs and agents pass
`--agent` (or `--json`) for the full JSON record.

## Install, update and the agent skill

Install the latest released `eoka` and `eoka-mcp` binaries without a Rust
toolchain (Linux and macOS). The script verifies the release's
`eoka-<target>.tar.gz` against its `SHA256SUMS`;
set `EOKA_VERSION` to pin a release and `EOKA_INSTALL_DIR` to change the
destination (default `~/.local/bin`):

```sh
curl -fsSL https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.sh | sh
```

Update an installed CLI to the latest GitHub release (Linux and macOS, x86_64
and aarch64). The download is verified against the release `SHA256SUMS` before
`eoka-mcp` beside the running binary and then the running binary are replaced. Installed copies of the agent skill are then
rewritten to match the installed binary. `SHA256SUMS` comes from the same
release, so the script and `eoka update` prove the download is intact, not who
built it; to check that, run
`gh attestation verify eoka-<target>.tar.gz --repo shrimp-software/eoka-tools`
on the archive, which proves this repository's release workflow built it:

```sh
eoka update --check   # report installed and latest versions, and a stale skill
eoka update           # install; add --kill-daemons to stop old session daemons
eoka upgrade          # the same command
```

The binary carries its own agent skill. `eoka skill refresh` rewrites the
installed copies on its own, for example after `cargo install`; it looks under
`~/.agents/skills`, `~/.claude/skills`, `~/.codex/skills`, `~/.pi/agent/skills`,
`~/.config/opencode/skills`, `~/.cursor/skills` and `~/.gemini/skills`, and
under `$CODEX_HOME/skills` and `$CLAUDE_CONFIG_DIR/skills`. Only the skill's
own files are rewritten. `eoka update --keep-skill` leaves the copies alone.

Install the skill from the binary, without Node. With no directory it writes
`~/.agents/skills/eoka`, which Codex and other agents that read
`~/.agents/skills` use, and `~/.claude/skills/eoka` for Claude Code when
`~/.claude` exists. Name a directory for any other agent or for a
project-local copy:

```sh
eoka skill install
eoka skill install .claude/skills/eoka
```

Or install the Codex skill with the open skills CLI:

```sh
npx skills add https://github.com/shrimp-software/eoka-tools/tree/main/crates/eoka-cli/skill --skill eoka --global -a codex -y
```

Either way, `eoka update` keeps the installed copies current afterwards.

## Sessions share one Chrome

Sessions (`--session`, and `eoka-mcp` servers) launched with the same Chrome
settings run as separate browser contexts in one shared Chrome, so ten
sessions use about half the memory of ten browsers. Each context keeps its own
cookies, storage, proxy and identity. A small `eoka --chrome-host` process owns
that Chrome (state under `EOKA_STATE_DIR/chrome/`) and exits 30 s after its
last session closes. `--persist` and `--from-profile` sessions keep a Chrome of
their own. If Chrome dies, every session sharing it gets `browser_lost` and the
next `open` starts a new one.

A session connected with `--cdp` gets `browser_lost` once when its link to
Chrome is cut. The next command connects again and goes on in the same tab; set
emulation, extra headers and network recording again. If Chrome was restarted
on the same port, its old tabs are gone and `open` goes on in the new Chrome.

## Blocked and busy sessions

No CLI command blocks indefinitely. A tab with an open JavaScript dialog, or one
waiting for a server that never answers, is reported within about half a second
as `dialog_open` or `navigation_pending` with the command that clears it, instead
of a 30-second protocol timeout per command. A navigation that gets no response
before its deadline is stopped and reported as `navigation_timeout`, leaving the
tab on its previous page. Commands on one tab run in the order they arrive. A
`GET` or `HEAD` fetch, wait or page read that is still running does not hold up
commands on other tabs, and those fetches and simple reads (`text`, `info`,
`exists` and the like) also overlap on the same tab. While `wait` or
`network wait` waits, commands that act on its tab run beside it, so a click from
another shell can end the wait
([details](agent-browsing.md#blocked-and-busy-sessions)). A fetch
with any other method, such as `POST`, runs alone in the session. Several
`tab new URL` commands started together load pages of different sites together. A command that
has to wait waits at most 5 s and is then refused with `daemon_busy`, naming the
running command. `eoka status` reports what a session is running and
what blocks its tab. MCP tools and Tack receive the same codes. See [agent browsing](agent-browsing.md#blocked-and-busy-sessions).

## Page evidence and download diagnostics

`view` is the one page read: the selected page URL/title, document readiness
(when not complete), visible headings and status/alert messages, every control
with its `@eN` reference, and up to 2,000 characters of visible text. A control
without a name, or with a name others share, also says which table row, list item
or card it is in (`button "Actions" in "Lamp 3"`; `row` in the JSON). When the
page does not fit, the controls and text of an open dialog, menu or list box
come first.
Document readiness does not establish that an application has finished loading.
Context is best effort; it covers the top document, its open shadow roots and up
to eight iframes with visible text, and excludes hidden text, closed shadow
roots and form values (controls carry those). The `observe` command was removed; `view --json` gives
the structured form and `snapshot` the full accessibility tree. With `--agent`
the tree is printed 40000 characters at a time (`--max-chars`, `--offset`);
`snapshot --json` is always whole.

Download failures can include `error_detail.context`: optional `page`,
`download_id`, and `action_status` (`not_attempted` or `may_have_executed`). Missing,
hidden, disabled and stale controls are rejected before clicking. Resolution
failures retain their own error code instead of becoming missing-target errors.
No native start includes page evidence without asserting that the link expired.
Download diagnostic URLs omit credentials, query strings and fragments.

Normal terminal errors show the code, page evidence, known job state/paths and a
follow-up command. JSON retains its envelope and existing job fields. A lost wait
response retains the known job ID without claiming a current state. Wait timeouts
leave jobs running; inspect or wait for the same job instead of starting again.

## Frame evaluation

```sh
eoka --session demo frames
eoka --session demo frame-eval 'iframe#login' 'document.title'
eoka --session demo frame-eval 'id:FRAME_ID_FROM_FRAMES' 'document.title'
```

Frame operations require an existing session and selected tab. CSS selectors must
match exactly one frame in the top document; use `id:` for explicit or nested
selection. Bare URLs and numeric indices are not accepted. Cross-origin/OOPIF
execution uses CDP isolated worlds: DOM access works, but page-owned JavaScript
globals are unavailable. Reacquire frame IDs after navigation. These commands do
not open the iframe in a new tab, restart the browser, or replay uncertain requests.
Upgrade an older running daemon explicitly to use the corrected evaluation path.

## Held input

The CLI, MCP server, Tack tools, Rust SDK, and JSON-RPC server support `mouse_down`, `mouse_move`, `mouse_up`, `key_down`, `key_up`, and `release_all_inputs`. Pointer coordinates are viewport CSS pixels and mouse buttons are `left`, `middle`, `right`, `back`, or `forward`. Always release held input explicitly when a drag or chord is complete; tab and session shutdown also attempt cleanup.

```sh
eoka mouse-down 100 120
eoka mouse-move 220 120
eoka mouse-up 220 120
eoka key-down Shift
eoka key-up Shift
```

## Local DataDome on the current tab

Build/install with `mise run install-cli`. On a challenged page in an existing session:

```sh
eoka --session demo captcha datadome
eoka --session demo snapshot
```

The command uses the existing session and selected tab, brings that tab to the
foreground, and leaves the browser open. No API key, model, separate browser or
cookie transfer is used. Default: one attempt and a 60-second solve budget;
`--max-attempts 1..4` and `--timeout-ms 5000..120000` are optional. Allow up to five
additional seconds for cleanup. JSON output is available through `--json`.

`challenge_cleared` is widget clearance, not login proof. `not_present` is a
successful no-op. Blocks, bans, failed clearance and errors exit nonzero. No
session is launched/restarted and no preceding application action is replayed.
See [the DataDome guide](../crates/eoka-solvers/DATADOME.md) for details.

## Live view and handoff

`live start` serves a live view of the current tab on `127.0.0.1` (a free
port) and prints its URL. The page streams over a WebSocket from Chrome's
screencast, which runs only while a viewer is connected, and follows the tab
the session is on. A view is watch-only unless started with `--control`.

`live handoff REASON` asks a person to take over: it starts the view if
needed, shows REASON at the top, and gives viewers mouse and keyboard until
they press **Hand back** (with an optional note). Text they pasted just before
is typed to the end first. `live wait` blocks until then
(`--timeout-ms`, default 30000, at most 600000) and prints the view with
`handoff.state`: `returned` (continue, and observe the page first: it may have
changed), `with_human` (timed out, wait again) or `cancelled` (`live stop` ran
or the browser closed). While a person is connected or a handoff is open the
daemon does not idle out. `live stop` disconnects viewers and cancels an open
handoff.

The URL carries a 256-bit token after `#`, which the browser never sends to a
server; the viewer page moves it into the WebSocket request and removes it from
the address bar. The server answers only loopback `Host` headers on its own
port, refuses WebSocket upgrades from any other `Origin`, and serves the page
with a CSP that allows nothing but its own inline script. Anyone with the URL
can control the tab, so share it only with the person who should. To watch a
remote machine, forward the port over SSH (`ssh -L PORT:127.0.0.1:PORT host`).

Input from the view reaches the page as native, trusted CDP input events, the
same kind eoka's own actions send: mouse moves, presses, wheel and keys, with
pasted text typed one key at a time. Nothing is injected into the page, and
the screencast uses its own CDP session.

## Save and replay

The browser session keeps the last 500 steps in memory, whichever
surface sent them (the CLI, MCP or a sidecar SDK):
`open` navigations and actions sent through `step`, `action`, `click`, `fill`,
`select`, `hover`, `key`, `dblclick`, `back`, `forward` and `reload` whose
outcome is `verified_complete`, and exploratory actions (`step` with
`mode: "explore"`, MCP clicks and keys without `expect`) that were sent and
returned `outcome_unknown`. Raw JavaScript, coordinate and held input, and
failed steps are never recorded. `script save` warns about each action that was
sent but did not verify, such as a fill that ended in `value_mismatch`, because
the script lacks it. A JavaScript dialog answered (`dialog
accept`, `dialog accept --prompt-text`, `dialog dismiss`) while an action waits
on it is recorded on that action: `script save` writes `dialog: accept`,
`dialog: dismiss` or `dialog: {prompt: TEXT}` (the text becomes a `${prompt}`
param unless `--inline-values`), and replay answers the dialog the step opens
the same way, then waits for the step to verify. eoka-runner refuses such a
step. `script show` prints the
recording with typed text redacted; `script clear` forgets it. The CLI commands
are clients of the catalog operations `script.save`, `script.run`,
`script.list`, `script.show` and `script.clear`, which return the YAML text and
the run report to MCP and the SDKs as well.

`script save --name NAME` without a file keeps the script in this machine's
script library (`scripts/` under the state directory, `EOKA_STATE_DIR`), as
`KEY.yaml` where the key is the name lowercased with other characters turned
into `-` ("Log in" is `log-in`); a kept script of the same key is replaced, and
the file is private (0600). `script run KEY` runs it; `script list` lists the
kept scripts with their start URL and required params (`--url` keeps those of
one site: same host, ignoring `www.` and the port). With `--agent`, `open`
ends with the kept scripts for the page's site, so an agent repeating a task
runs the script instead of redoing it, and a complete `script run` ends with a
view of the page it reached. Over MCP, `script_save` with `keep: true` keeps the
script, `navigate` lists the site's kept scripts, `script_run` takes `name`
instead of `yaml` and returns the final observation, and `script_list` lists
them.

`script save FILE` writes the recording as eoka-runner YAML: `target.url` is the
first URL, and every later step is a `goto` or a `perform` without an
`operation_id`, so each run uses fresh IDs. Targets are made replayable:

- A reference from `view` becomes `role:<role>:<name>` from that view.
- When other controls share the name, or the name begins or ends in a number, the step also gets the text
  of the `row` the control sits in (table row, list item or card), one entry per
  piece of text. Replay acts only in the row that holds every entry exactly. If
  no row does, or several do, the step fails with `target_unavailable` before
  anything is clicked, and lists the rows on the page now. The row keeps only the
  entries that repeat the control's name or a value the script typed, when those
  are enough; otherwise it keeps all of them, so delete an entry that changes
  between runs, such as a time. Steps with a `row` have no `fallback`.
- A shared name outside any row is saved with an ID or link address that only
  it has, or else with a match index and a warning that replay picks it by
  position.
- `fill`/`select` text targets that the daemon resolved by field name become the
  matching field's role and name, or `label:<text>`.
- Live targets (`label:`, `role:`, `placeholder:`, `css:`, `text:`) are kept.
- A target inside an iframe (a `view` reference with `frame`, or a locator with
  a `frame_id`) is saved with its role and name among that iframe's controls,
  `frame_id: '@frame'`, and a `frame` address on the step. Frame IDs change on
  every load, so the address names the iframe by what stays the same: its URL
  without query or fragment, the iframe's `name` only when the URL is shared or
  unusable (`about:blank`, `blob:`, `data:`), and an `index` among the
  remaining matches in page order. Nested iframes are found the same way, by
  their own URL. Expectation targets in the same iframe get `'@frame'` too.

```yaml
- perform:
    frame:
      url: https://auth.example.com/login
    action:
      kind: fill
      target:
        query: { kind: role, role: textbox, name: Email }
        frame_id: '@frame'
      value: ${email}
```

Each saved target also gets up to three `fallback` locators for the same
element, recorded when the step ran: its test id (`data-testid`, `data-test`,
`data-qa`, `data-cy`), an `id` or form `name` that does not look generated, its
placeholder, and its label or text. A fallback is kept only when it matched that
element and nothing else.

A target taken from a `view` is saved with `exact: true` when, as the step ran,
its whole name found that control and nothing else, and so are its label and text
fallbacks. "Save" then never presses "Save and send". Other names, and scripts
saved earlier, match any control whose name contains the text.

```yaml
- perform:
    action:
      kind: click
      target:
        query: { kind: role, role: button, name: Sign in }
    fallback:
    - css:#signin
    - text:Sign in
```

```yaml
- perform:
    action:
      kind: click
      target:
        query: { kind: role, role: button, name: Actions }
    row:
    - Lamp 3
    - 2 left
```

A step whose target cannot be replayed (an unknown reference, an unnamed control
among several that no row tells apart, a control in one of several rows that read the same, an iframe with neither a stable URL nor a name, a step acting in
two iframes) is listed and refused; `--allow-unstable` saves it anyway. Filled and typed text becomes a required param named after the field
(`${email}`), also where an expectation repeats it. A password in a URL
(`${url_password}`) and token-like query or fragment values such as
`?reset_token=` or `#access_token=` become params the same way. `--inline-values`
writes them literally instead, and the file is then created owner-only. `--from-step N` starts at
a later step, taking the page it ran on as `target.url`.

An exploratory step has no expectation of its own. When the page URL (without
query or fragment) changed after it, the step is saved with
`expect: {kind: url, value: <that URL>, contains: true}`; otherwise it is saved
with `exploratory: true` on its `perform`, and replay (both `script run` and
eoka-runner) only checks that it was sent. Both kinds are listed as warnings
when the file is saved; add an `expect` to verify them.

After such a step, and before a key press that follows typing, replay waits
until the requests that the step caused are answered, at most 5 s. Requests that
the page repeats or keeps open by itself (polls, long polls, streams) do not
count.

A `tab switch` to the tab that the last exploratory step opened saves that step
with the new tab's URL as its `expect` and `destination: new_tab`, so replay
moves there too. A step in a tab that no step leads to is refused, because replay
would run it in the earlier tab: repeat the click that opens the tab with an
`expect`, save from the first step in that tab with `--from-step`, or save it
anyway with `--allow-unstable`.

`script run FILE --param NAME=VALUE` (or a kept script's name) checks the whole script first: every required
param must be given. With no session running it starts one. A file holding
only `goto` and `perform` steps (what `script save` writes) is replayed step by
step as below; any other eoka-runner YAML runs through the runner on the
session's current tab (its `browser` settings are ignored, the session's apply),
and a failure reports the step, its operation record and a fresh `view` the
same way. For a saved script, `script run` clears the recording, opens
`target.url` and performs each step with a fresh operation ID and its recorded
expectation. A step with a `frame` first waits, up to its own `timeout_ms`, for a
matching iframe and sends the action with that iframe's current frame ID; if
none appears the step fails with `frame_not_found`, naming the address and the
iframes on the page. When a step has fallbacks, replay tries its target and then
each fallback, 500 ms at a time, until one matches or the step's
`missing_target_ms` (5 s) runs out. While the page still waits for an answer, it
does not try a fallback, because the old page's control could match. A step that
ran on a fallback is listed in `retargeted` (step, recorded and used target):
the page changed, so update the script. When nothing matched, the step fails
with `target_unavailable`, naming every target it tried and the controls of the
same role on the page now.
At the first step that is not verified it stops and reports
`failed_step` (index, action, locator, frame, operation ID, status, error and the
operation record), `completed`, the `remaining` steps and a fresh `view`
observation; the exit code is the failed step's (1 not dispatched, 4 outcome
unknown). Continue by hand from that step and `script save` again (`script save
--name NAME` for a kept script).
`script.run` also bounds the whole run with `timeout_ms` (default 300000).

In a stealth session (the default) a replay clicks, hovers and types at a
person's pace, about four characters a second. `script run --fast` (`fast: true`
on `script.run` and MCP `script_run`) does it at machine speed. Stealth's other
measures stay on, and typing still sends real key presses.

- A step that names a `pace` (`human`, `native`) or an `input_mode` (`human`,
  `sequential`, `bulk`) keeps it.
- After each field typed at machine speed the run waits 0.5 s, so a page that
  reads or checks a field a moment after typing (a debounce) has done so before
  the next step. Without the wait such a page can submit an empty or old value
  while the step still verifies.
- The recording that a fast run leaves behind names no pace the script did not
  name, so saving it again keeps the default.

Do not use `--fast`:

- on sites with bot protection, which can block or challenge input this fast;
- on a page that reacts to typing later than 0.5 s, unless the next step waits
  for that reaction (a target or `expect` that appears only then);
- on a field whose list opens only on a mouse click, because fast typing focuses
  the field without clicking it. Set `input_mode: human` on that step.

## Site APIs

`api compile --name NAME` turns the JSON calls (XHR and fetch, 2xx) that
`network record` captured on the current page's site into a kept API under
`EOKA_STATE_DIR/apis/NAME.yaml`. Calls to other sites, failed calls and
non-JSON answers are left out and counted in `warnings`.

- Each method and path template is one endpoint. Path segments that look like
  ids become path params named after the segment before them
  (`/products/{product_id}`); GraphQL calls split by `operationName`.
- Query, JSON and form body fields become params. A value the session typed,
  a path id or a field named like an id is required. The rest default to what
  the page sent. A field missing from some calls is optional with no default.
  A param sent several times in one request (`tag=a&tag=b`) takes a list. A path
  id whose name is also a query or body field becomes `path_NAME`.
- A header, query or body value found in a cookie, a `<meta>` tag, a named
  `<input>` or a storage key (also after `Bearer `) is a token. Tokens are read
  fresh on each call: cookies and storage from the browser, meta and input
  values from the API's page, fetched without rendering and cached until a
  call is refused.
- Pagination: a param whose value appeared in an earlier response is a cursor
  (the response's JSON pointer is saved), unless the answer to that very call
  holds the same value there, as an echoed page size or a total does; `page`/`p` and `offset`/`start`/`skip`
  integers are page numbers and offsets.
- `returns` is a JSON Schema inferred from the responses.

Compiling again under the same name adds or replaces endpoints. `api call NAME
ENDPOINT KEY=VALUE...` types each value by its param, sends the request as the
API's page would (like `fetch --from`, without loading that page), and prints
`status`, `data` and `next`. On a 401, 403 or 419 it loads the page once to
refresh cookies and tokens and sends the call again (`refreshed: true`); if
that is refused too it fails with `api_refused`. `api list [--url URL]` needs
no session.

`api export NAME` prints the API as an OpenAPI 3.1 document, with tokens as
security schemes that say where each value is read from. Endpoints that share a
method and path (GraphQL operations) are keyed `/path#endpoint`.
`--format typescript` prints a module with typed args and responses and one
function per endpoint, sent through the Node SDK's `api.call` so cookies,
tokens and refreshes still apply; it throws `ApiError` on a non-2xx answer:

```ts
import { shopApi } from "./shop.js";
const shop = shopApi(page.ops);
const { data, next } = await shop.search({ q: "lamp" });
```

Neither needs a session; export again after compiling more endpoints.

## Local safety defaults

These apply to the CLI and MCP server:

- `file:` URLs are blocked unless `EOKA_ALLOW_FILE_URLS=1` is set. For the CLI, the session daemon reads this when it starts.
- State files are written owner-only (`0600`). The path must end in `.json`, and a save can only replace an empty file or an earlier state file. Symlinks are refused.
- Saved storage is only restored on its saved origin. Otherwise it is skipped with a warning.
- The CLI runtime directory is `$XDG_RUNTIME_DIR/eoka`, or `$TMPDIR/eoka-<uid>` (default `/tmp/eoka-<uid>`) as a fallback. It is owner-only, and a directory owned by another user is refused.
- On Linux, the local forwarder for authenticated HTTP proxies refuses connections from other users. Other processes run by the same user can still use it, and other platforms do not check the caller.

## Environment variables

Every `EOKA_*` variable the Rust crates read, generated from
[`eoka-protocol`'s registry](../crates/eoka-protocol/src/env.rs). The Node SDK
and Go client document their own (`EOKA_SERVER_BIN`, `EOKA_CHROME_PATH`, ...)
in their READMEs. A flag given on the command line overrides its variable.

<!-- generated:env -->
<!-- Generated from crates/eoka-protocol/src/env.rs; update with EOKA_UPDATE_LOCKS=1 cargo test -p eoka-protocol env::. Do not edit. -->

| Variable | Read by | Purpose |
| --- | --- | --- |
| `EOKA_CDP` | eoka-cli | Connect to Chrome by DevTools port or WebSocket URL (`--cdp`) |
| `EOKA_AUTO_CONNECT` | eoka-cli | Auto-discover a running Chrome on ports 9222-9229 (`--auto-connect`) |
| `EOKA_FROM_PROFILE` | eoka-cli | Launch with a copy of an existing Chrome profile directory, `auto` or a path (`--from-profile`) |
| `EOKA_NO_STEALTH` | eoka-cli | Disable stealth CDP filtering and evasion script injection (`--no-stealth`) |
| `EOKA_PERSIST` | eoka-cli | Keep a durable Chrome profile for the session across restarts (`--persist`) |
| `EOKA_GEO_ALIGN` | eoka-cli | Match timezone and language to the exit IP, looked up at ipwho.is (`--geo-align`; off by default) |
| `EOKA_NO_GEO_ALIGN` | eoka-cli | Kept for older scripts: geo alignment is off unless `--geo-align` is given (`--no-geo-align`) |
| `EOKA_NO_SANDBOX` | eoka-cli, eoka-mcp, eoka-runner, eoka-server | Disable Chrome's sandbox, only for containers and CI that cannot run it (`--no-sandbox`; the MCP server, eoka-runner and the SDKs' eoka-server take any value but `0` or `false`) |
| `EOKA_NO_JS` | eoka-cli | Start with JavaScript blocked by default (`--no-js`) |
| `EOKA_AUTO_SOLVE_CLOUDFLARE` | eoka-cli, eoka-mcp | Solve full-page Cloudflare challenges in every tab (`--auto-solve-cloudflare`; the MCP server takes `1` or `true`) |
| `EOKA_PROXY` | eoka-cli, eoka-mcp | Proxy for a launched browser (`--proxy`): a URL or `host:port:user:pass`, optionally followed by its two-letter country, which sets the browser's timezone, languages and geolocation |
| `EOKA_PROXY_FILE` | eoka-cli, eoka-mcp | File of proxies, one per line in `--proxy` form (country optional); each launch picks one of its non-empty, non-`#` lines (`--proxy-file`). The MCP server prefers it over `EOKA_PROXY` |
| `EOKA_IDLE_TIMEOUT` | eoka-cli | Milliseconds a session daemon with no clients stays up (default 1800000) |
| `EOKA_QUEUE_WAIT_MS` | eoka-cli | Milliseconds a command waits for a busy session before `daemon_busy` (default 5000; read when the daemon starts) |
| `EOKA_REPLY_TIMEOUT_MS` | eoka-sdk | Reply deadline in milliseconds for daemon commands without their own timeout (CLI and Rust SDK) |
| `EOKA_BIN` | eoka-sdk | `eoka` binary the Rust SDK starts as the session daemon when the host program is not the CLI (default `eoka` on `PATH`) |
| `EOKA_MCP_TOOLS` | eoka-mcp | Tools the MCP server lists, separated by `,`: `core` (default, about 25 tools), `standard` (every tool but the opt-in ones), `all`, or tool names added to `core` |
| `EOKA_MCP_ALL_TOOLS` | eoka-mcp | List every tool, opt-in ones included, like `EOKA_MCP_TOOLS=all` (any value but `0` or `false`) |
| `EOKA_HEADLESS` | eoka-mcp | Launch the MCP browser headless (default); `0` or `false` launches it headed |
| `EOKA_PROFILE_DIR` | eoka-protocol | Base directory for `--persist` profiles (default `$XDG_STATE_HOME/eoka/profiles`, `%LOCALAPPDATA%\eoka\profiles` on Windows) |
| `EOKA_STATE_DIR` | eoka-server | Directory for operation and download history (default `$XDG_STATE_HOME/eoka` or the platform's user state directory) |
| `EOKA_MCP_FILE_ROOTS` | eoka-mcp | Folders the MCP server may read and write local files in, separated like `PATH` (default `~/Downloads/eoka`, created on start); `*` lifts the limit. Paths outside them, uploads included, are refused |
| `EOKA_ALLOW_FILE_URLS` | eoka-server | Allow `file:` URLs (`1` or `true`); the CLI session daemon reads it when it starts |
| `EOKA_PATCH_BINARY` | eoka-server | Patch the Chrome binary when the launch does not decide (`1` or `true`; default off) |
| `EOKA_CHROME_PATH` | eoka-server | Chrome executable to launch instead of the discovered one |
| `EOKA_CHROME_ARGS` | eoka-server | Extra Chrome command-line arguments, separated by `:` |
| `EOKA_WARM_BROWSERS` | eoka-server | Set to 1 so an `eoka-server` sidecar launches its browser as soon as it starts, ready for a default `browser.launch` (default 0). A sidecar runs one browser, so higher numbers act as 1 |
<!-- /generated:env -->
