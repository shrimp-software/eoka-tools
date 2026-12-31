# eoka-tools

[![CI](https://github.com/shrimp-software/eoka-tools/actions/workflows/ci.yml/badge.svg)](https://github.com/shrimp-software/eoka-tools/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/eoka-cli.svg?label=eoka-cli)](https://crates.io/crates/eoka-cli)
[![npm](https://img.shields.io/npm/v/@cbxss/eoka.svg?label=%40cbxss%2Feoka)](https://www.npmjs.com/package/@cbxss/eoka)
[![Go Reference](https://pkg.go.dev/badge/github.com/shrimp-software/eoka-tools/clients/go.svg)](https://pkg.go.dev/github.com/shrimp-software/eoka-tools/clients/go)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Browser automation for AI agents, built on [eoka](https://github.com/shrimp-software/eoka), a low-level CDP library for real Chrome.

One shared engine drives every interface: a CLI with an agent skill, an MCP server, Node, Go, Python and Rust SDKs, and a YAML runner. Actions are durable and verified against the outcome you expect: the CLI and SDKs refuse a click or key press without one, and MCP runs it but reports `outcome_unknown` instead of success. Each action gets an operation ID; send your own and a lost response can be recovered without acting twice.

![eoka filling a signup form and verifying the result](docs/assets/demo.gif)

```mermaid
flowchart LR
    agent["AI agent"] --> cli["eoka CLI + skill"]
    agent --> mcp["eoka-mcp"]
    code["Your code"] --> node["Node SDK"]
    code --> go["Go client"]
    code --> python["Python SDK"]
    code --> rust["Rust SDK"]
    code --> runner["YAML runner"]
    node -- "sidecar protocol" --> server["eoka-server engine"]
    go -- "sidecar protocol" --> server
    python -- "sidecar protocol" --> server
    cli --> server
    mcp --> server
    rust -- "session daemon" --> cli
    runner --> server
    server -- "CDP" --> chrome["Chrome"]
    solvers["eoka-solvers (optional)"] -.-> server
```

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.sh | sh
eoka skill install
```

On Windows (x64), in PowerShell:

```powershell
irm https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.ps1 | iex
eoka skill install
```

The scripts install the latest `eoka` and `eoka-mcp` release binaries for Linux, macOS or Windows and verify them against the release `SHA256SUMS`, which proves a download is intact but not who built it. Release assets from 0.29.1 on also carry GitHub build provenance: `gh attestation verify eoka-x86_64-unknown-linux-gnu.tar.gz --repo shrimp-software/eoka-tools` proves a file was built by this repository's release workflow. `eoka skill install` writes the agent skill for Claude Code, Codex and other agents. `eoka update` keeps both current. From source (Rust 1.94 or newer): `cargo install --locked eoka-cli eoka-mcp`; `--locked` builds the dependency versions CI tested.

## Quick start

**CLI**, for agents and interactive use:

```sh
eoka --session demo open https://example.com
eoka --session demo view
eoka --session demo step '{"action":{"kind":"click","target":"role:link"},"expect":{"kind":"url","value":"iana.org","contains":true}}'
```

A target is a reference from `view` or a locator: `text:Sign in` (or bare
text), `role:button:Save`, `label:Email`, `placeholder:Search`, `css:#id` or
`id:login`. Expectations take the same locators, such as
`{"kind":"text","target":"css:#status","value":"Saved"}`.

An agent can save what it just did and replay it later without a model. The
browser session records navigations and actions that succeeded (never `eval`,
coordinates or failed steps); `script save` writes them as eoka-runner YAML,
with view references turned into `role:<role>:<name>` locators and typed text
turned into required `${params}`. `script save --name` keeps it in a local
script library, and `open` lists the kept scripts for that site, so the next
agent runs the task in one call instead of a dozen. `script run` replays it in
the current session and stops at the first step that fails, reporting the
step, its error, the steps not run and a fresh view so the agent can finish by
hand and save again:

```sh
eoka --session demo script save --name "Log in"
eoka --session demo script run log-in --param email=ada@example.com --param password="$PASSWORD"
eoka script list
```

`script save login.yaml` writes a file instead, and `script run login.yaml`
runs one.

A replay clicks and types at a person's pace, about four characters a second,
because bot-protected sites refuse faster input: typing a name and an email
takes 8 s. On your own apps and other sites without bot protection, `script run
NAME --fast` sends the same input at machine speed with stealth still on. The
ten tasks of [`eval/replay`](eval/replay/README.md) take 7 s instead of
32 s that way. It pauses 0.5 s after each typed field; don't use it on a page
that takes longer than that to notice typing.

`--inline-values` writes typed text and URL secrets, passwords included, into
the file instead of params; `--from-step N` starts the script at a later recorded step;
`script clear` forgets the recording. MCP and the SDKs offer the same recording
as the `script_save`, `script_run`, `script_list`, `script_show` and
`script_clear` tools and the `script.*` sidecar methods; `script_save` returns
the YAML text, and keeps it by name with `keep`.

A level below scripts, eoka can turn the site's own JSON calls into typed
endpoints. Record the network while doing the task once, then compile:

```sh
eoka network record start
# ... do the task once ...
eoka api compile --name shop
eoka api call shop search q=lamp page=2
```

Each XHR or fetch call becomes an endpoint with typed params (typed text and
ids required, other values defaulting to what the page sent). CSRF and bearer
tokens are traced to their cookie, meta tag, input or storage key and read
fresh on every call, and page, offset or cursor pagination is detected, so a
call also returns the args for the next page. Calls go out from a tab on the
site, with Chrome's cookies and TLS, and nothing renders. A 401, 403 or 419 loads
the page once to refresh the session, then the call is sent again. `eoka-mcp`
lists every kept endpoint as its own tool, such as `shop_search(q, page)`.
`eoka api export shop` prints the API as an OpenAPI document, and
`--format typescript` as typed functions that call it through the Node SDK.

When the agent hits something only a person can do (an MFA code, a login, a
captcha that will not solve), it can hand the browser over. `live handoff`
starts a live view on `127.0.0.1` and prints its URL; the person opens it,
sees the page as it is, uses mouse and keyboard, and presses **Hand back**.
`live wait` returns once they have, with any note they typed:

```sh
eoka --session demo live handoff "Enter the SMS code"
eoka --session demo live wait --timeout-ms 300000
```

`live start` shows the same view without a handoff (watch only, or
`--control`), and `live stop` ends it. MCP has the `handoff`, `handoff_wait`,
`live_view` and `live_stop` tools; Node has `page.handoff()`,
`page.waitForHandback()`, `page.startLiveView()` and `page.stopLiveView()`, Go
the matching `Page` methods. See [the CLI guide](docs/cli.md#live-view-and-handoff).

**MCP**, with `eoka-mcp` installed by the same script:

```sh
claude mcp add eoka -- eoka-mcp
```

**Node / TypeScript** (`npm install @cbxss/eoka`):

```js
import { Browser } from "@cbxss/eoka";

const browser = await Browser.launch();
const page = await browser.newPage("https://example.com");
console.log(await page.title());
await browser.close();
```

**Go:** `go get github.com/shrimp-software/eoka-tools/clients/go@latest` (releases are tagged `clients/go/vX.Y.Z`, so `@vX.Y.Z` pins one). See the [Go client](clients/go/README.md).

**Python** (3.11+, async and sync APIs): not on PyPI yet, so `pip install "eoka @ git+https://github.com/shrimp-software/eoka-tools#subdirectory=clients/python"`. See the [Python client](clients/python/README.md).

**Rust:** see the [Rust SDK](crates/eoka-sdk/README.md).

**YAML runner** (`eoka script run automation.yaml`, or standalone with its own browser: `cargo install eoka-runner`, then `eoka-runner automation.yaml`):

```yaml
name: Example
target:
  url: https://example.com
actions:
  - click:
      text: More information
      expect:
        kind: url
        value: https://www.iana.org/help/example-domains
```

## Components

| Component | Purpose |
|---|---|
| [**eoka-mcp**](crates/eoka-mcp) | Stdio MCP server binary for browser tools, `eoka-mcp` |
| [**eoka-cli**](crates/eoka-cli) | Interactive shell CLI for browser automation and debugging |
| [**eoka-server**](crates/eoka-server) | Shared browser runtime and browser helper primitives |
| [**eoka-protocol**](crates/eoka-protocol) | Shared daemon protocol types and tool catalog metadata |
| [**eoka-sdk**](crates/eoka-sdk) | Rust SDK for typed Eoka browser sessions |
| [**eoka-tack**](crates/eoka-tack) | Tack `ToolSet` adapter generated from the Eoka protocol catalog |
| [**@cbxss/eoka**](clients/node) | Node/TypeScript SDK for private sidecar sessions: `npm install @cbxss/eoka` |
| [**eoka** (Python)](clients/python) | Python SDK, async and sync, for private sidecar sessions (PyPI release pending) |
| [**eoka-runner**](crates/eoka-runner) | Declarative YAML automation runner |
| [**eoka-solvers**](crates/eoka-solvers) | Optional CAPTCHA plugins: Anti-Captcha provider and local DataDome slider |
| [**eoka-email**](crates/eoka-email) | IMAP helpers for OTP and verification-link flows |
| [**eoka-amazon**](crates/eoka-amazon) | Example MCP server: search and order on Amazon in a persistent profile (not published) |

## Plugins

CAPTCHA solving and Tack scripting are cargo features. The released binaries include all of them; leave them out for a smaller build:

| Feature | Adds | Crates |
|---|---|---|
| `anti-captcha` | `eoka captcha solve`, MCP `solve_captcha`, sidecar `page.solve_captcha` | eoka-cli, eoka-mcp, eoka-server |
| `datadome` | `eoka captcha datadome`, `captcha.datadome` | eoka-cli, eoka-mcp, eoka-server |
| `tack` | `eoka tack` | eoka-cli |

The CLI and MCP server read the Anti-Captcha key from `ANTI_CAPTCHA_KEY`, so it
never has to pass through an agent's conversation.

```sh
cargo install eoka-cli --no-default-features
cargo install eoka-cli --no-default-features --features datadome
```

A build without a plugin leaves its operations out of `server.hello`, the MCP tool list and `eoka tools manifest`, and answers `feature_unavailable` if one is called anyway. Turnstile clicking, CAPTCHA detection and token injection need no extra crates and are always built in.

## Documentation

- [Agent browsing](docs/agent-browsing.md): the `view` / `step` loop, references and blocked tabs
- [Durable operations](docs/operations.md): operation IDs, expectations and recovery
- [CLI guide](docs/cli.md): frames, held input, DataDome, page evidence, safety defaults and environment variables
- [Downloads and fetch](docs/downloads.md)
- [Sidecar protocol](docs/protocol.md)
- [Development](docs/development.md)
- Per-component guides: [CLI skill](crates/eoka-cli/skill/SKILL.md), [MCP](crates/eoka-mcp/README.md), [Node](clients/node/README.md), [Go](clients/go/README.md), [Python](clients/python/README.md), [runner](crates/eoka-runner/README.md)

## License

MIT
