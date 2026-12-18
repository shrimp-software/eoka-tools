# eoka-mcp

Stdio MCP server for Eoka browser automation, shipped as the `eoka-mcp` binary. It supports MCP `2026-07-28` with stateless `server/discover` requests. Shared browser primitives live in `eoka-server`.

Part of the [eoka-tools](https://github.com/shrimp-software/eoka-tools) workspace.

## MCP Server

The install script puts `eoka-mcp` beside the `eoka` CLI (prebuilt binaries for Linux and macOS, no Rust needed), then register it:

```sh
curl -fsSL https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.sh | sh
claude mcp add eoka -- eoka-mcp
```

From source (Rust 1.94 or newer): `cargo install --locked eoka-mcp`. `eoka update` keeps it current with the CLI. Rust programs can call `eoka_mcp::run_server()` to serve it themselves.

Includes CAPTCHA tools. For AWS WAF, provide `website_key`, `iv`, and `context` from `window.gokuProps`; use the returned `token` as the `aws-waf-token` cookie and retain the returned `user_agent`.

## Choosing Chrome

`eoka-mcp` launches the same Chrome the `eoka` CLI finds. Set
`EOKA_CHROME_PATH` to launch a specific executable, `EOKA_NO_SANDBOX=1` when
Chrome runs as root in a container, and `EOKA_HEADLESS=0` for a visible window.
Binary patching stays off unless `EOKA_PATCH_BINARY=1`. `eoka-mcp --help` lists
every variable it reads. A launch failure comes back as a tool error with a
hint, not as a protocol error.

```sh
claude mcp add eoka -e EOKA_CHROME_PATH=/opt/google/chrome/chrome -- eoka-mcp
```

## Tools

By default the server lists a core set of about 28 tools, around 6k tokens of
schema: `navigate`, `back`, `reload`, `agent_observe`, `agent_step`,
`page_text`, `screenshot`, `click`, `fill`, `select`, `type_key`, `hover`,
`wait`, `read`, `extract`, `eval`, the tab and dialog tools, `cookies`, `operation_wait`,
`script_save`, `script_run`, `script_list` and `close`. `EOKA_MCP_TOOLS` picks another set,
separated by commas: `standard` lists every tool except the opt-in ones,
`all` (or `EOKA_MCP_ALL_TOOLS=1`) adds those, and tool names add single tools,
as in `EOKA_MCP_TOOLS=core,fetch,download_start,download_wait`.

Schemas are kept short: a target is a locator string (`css:#flash`,
`text:Log in`, `label:Email`, `role:button:Save`), and an expectation lists
its kinds and their fields in one description.

The standard set exposes every operation in the shared catalog that has no tool
of its own under its catalog name, running on the current tab through the same
engine as the `eoka` CLI: `content`, `get_text`, `get_attribute`, `exists`,
`emulate`, `frames`, the `network_*`, `intercept_*`, `js_*` and `wasm_*`
families, and more. A few established names are aliases over a catalog
operation: `navigate` is `open`, `batch` is
`actions.batch`, the `local_storage_*` and `session_storage_*` tools fix
`session_storage`, the `wait_*` tools show only their own `wait` fields,
`screenshot` is an annotated inline capture returned as an image, and
`click_intercept_nav` is `click` with `intercept_nav`.

The opt-in set includes recording, shadow-root clicks, and the operations that
reach outside the page: `clone_from` (copies cookies and storage from another
local Chrome), `fake_camera`, and interception rules that capture to or respond
from local files. Catalog tools need an open page; `navigate` first. Action
tools generate an operation ID when none is given and return the operation
record.

Navigations and actions that succeeded are recorded as the agent works,
including clicks sent without `expect`, with the answer to any dialog
(`accept_dialog`/`dismiss_dialog`) a step waited on. `script_save` returns them as
eoka-runner YAML (typed text, URL passwords and token-like URL query values
become required params unless `inline_values` is set); a click without `expect` is saved with the URL it led to, or as an
`exploratory` step when the URL stayed the same, and listed in `warnings`.
With a `name` and `keep: true` it also keeps the script in a local library:
`navigate` then lists the kept scripts for that site, and `script_list` lists
them all. `script_run` replays YAML, or a kept script by `name`, with new
`params`, ending with an observation of the page it reached, or stopping at the
first step that fails with the steps left and a fresh observation. `script_run` also runs any other eoka-runner YAML on the
current tab; `script_show` and `script_clear` read and reset the recording.

Every endpoint of an API kept with `api_compile` is listed as a tool of its
own, named `<api>_<endpoint>` (such as `shop_search`), with the endpoint's
params as its typed input. It calls the site's JSON API from the browser with
its cookies and fresh tokens, without rendering, and returns the response and
`next`, the args for the next page. `navigate` lists the kept APIs for the site.
`api_call` and `api_list` are in the standard set; `api_compile` is opt-in with
`network_record_start`, which must run before the task it compiles, and
`api_export` (OpenAPI or TypeScript text) is opt-in. The tool
list changes when an API is compiled.

When the agent is stuck on something only a person can do (MFA, a login, a
captcha), `handoff` returns a local live-view URL for the agent to give the
person; they control the current tab and press Hand back, and `handoff_wait`
returns with `handoff.state` `returned` and their note (untrusted text). The
opt-in `live_view` and `live_stop` tools show the browser without a handoff.
The URL holds a secret token and works only on this machine.

## Serve your home browser to remote agents

`eoka-mcp home` lets an agent running somewhere else (a cloud session, a
server) drive a browser on this machine, so sites see your home connection and
a real computer instead of a datacenter.

```bash
eoka-mcp home
```

It starts an HTTP MCP server on `127.0.0.1:7717`, publishes it through a
tunnel, and prints the line to paste on the agent's side:

```bash
claude mcp add --transport http eoka-home https://<address>/mcp --header "Authorization: Bearer <token>"
```

- **Tunnel.** With Tailscale running it uses Tailscale Funnel: the address
  stays the same and only this machine can read the traffic. Otherwise it uses
  a Cloudflare quick tunnel through `cloudflared`, which needs no account; its
  address changes on every start and Cloudflare can read the traffic. No router
  ports are opened either way. `--no-tunnel` serves on loopback only, for a
  tunnel of your own.
- **Token.** Every request must carry the token; anything else gets `401`. It
  is kept in `home-token` under the state directory, readable by you only.
  `eoka-mcp home --new-token` replaces it. Anyone holding it can drive the
  browser, so treat it like a password.
- **Browser.** It keeps its own profile (`home`), not your personal Chrome.
  All its traffic goes through a local relay that refuses this machine and
  private network addresses, so a page or an agent cannot reach your router or
  local services. It closes after 15 idle minutes and reopens on the next call.
- **Sharing.** Every connected agent drives the same browser, one call at a
  time.

## Local files

Page content can steer an agent, so the server keeps local files in one folder.
Tools that read or write a path (downloads, `save_state`/`load_state`, script
files, recordings, HAR exports, interception files) and `upload` actions accept
only paths under `~/Downloads/eoka`, which is created on start. Anything else,
including a symlink that leads out, fails with `invalid_input` and names the allowed folders. Set
`EOKA_MCP_FILE_ROOTS` to other folders, separated like `PATH`, or to `*` to lift
the limit. Each folder must belong to you and not be writable by everyone, or the
server refuses to start: paths are checked when a tool is called, so someone else
who could write there could swap in a symlink after the check. `script_run` scripts follow the same rule, and they can't open `file:`
URLs unless `EOKA_ALLOW_FILE_URLS=1` or use `wait_for_email`, which would
connect to a mail server from the MCP server itself, outside the browser and its
proxy (`*` lifts that too). The server only runs the tools it lists, so a tool
left out of `EOKA_MCP_TOOLS` can't be called either.

## Action defaults

- `operation_id` is optional. One is generated when omitted and returned as `id`. Send your own UUID to retry safely after a lost response.
- `click`, double click and `type_key` can omit `expect`. They then run unverified and return `status: outcome_unknown` with a `note`, so read the page next and do not repeat the action blindly.
- `fill` and `select` find fields by label. Several matches return `ambiguous_target` instead of a guess.
- `agent_step` accepts the same targets as `click` and `fill`, as well as refs.
- `eval` and `exec` accept a function (called with `arguments`), an expression such as `document.title`, or statements run as an async function body (`return` gives the value). Syntax is checked before the code runs, so it runs exactly once. `raw=true` sends the code to CDP unchanged.
