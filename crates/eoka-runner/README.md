# eoka-runner

Config-based browser automation. Define actions in YAML, execute deterministically.

Part of the [eoka-tools](https://github.com/shrimp-software/eoka-tools) workspace.

## Quick Start

```yaml
# automation.yaml
name: "Example"
target:
  url: "https://example.com"
actions:
  - wait_for_network_idle:
      timeout_ms: 5000
  - click:
      text: "More information"
      expect: { kind: url, value: "https://www.iana.org/help/example-domains" }
  - screenshot:
      path: "result.png"
success:
  any:
    - url_contains: "iana.org/help/example-domains"
```

```sh
eoka script run automation.yaml     # the eoka CLI from install.sh, in its browser session
eoka-runner automation.yaml         # standalone: cargo install eoka-runner
```

`eoka script run` runs the file on the session's current tab and starts a
session if none is running; the `browser` block applies only to the standalone
binary. Pass params with `--param KEY=VALUE` there and `-P KEY=VALUE` here.

## Features

- **YAML configs** — define automation flows without writing code
- **Parameterized configs** — `${variable}` substitution for reusable flows
- **35 action types** — navigation, clicking, input, scrolling, cookies, JS, email, conditionals
- **Text targeting** — click by visible text, not just CSS selectors
- **Human-like input** — clicks and typing move and type like a person (the runner launches in stealth mode); `input_mode: sequential` or `bulk` types at machine speed
- **Durable actions** — stable operation IDs, explicit completion evidence, no replay of uncertain input
- **Success conditions** — verify URL or text content after completion
- **Failure screenshots** — capture state on error for debugging

## CLI Usage

```sh
# Run config
eoka-runner config.yaml

# Run with parameters
eoka-runner login.yaml -P email=user@example.com -P password=secret

# Validate without running
eoka-runner config.yaml --check

# Verbose output
eoka-runner config.yaml -v      # info level
eoka-runner config.yaml -vv     # debug level

# Override headless mode
eoka-runner config.yaml --headless

# Quiet (errors only)
eoka-runner config.yaml -q
```

## Config Format

```yaml
name: "Automation Name"

# Parameters (optional) - for reusable configs
params:
  email:
    required: true
    description: "User email"
  timeout:
    default: "5000"
    description: "Wait timeout"

browser:
  headless: false                       # headed by default; headless when Linux has no display
  proxy: "socks5://user:pass@host:port"  # optional
  user_agent: "Custom UA"               # optional
  viewport:                             # optional
    width: 1920
    height: 1080

target:
  url: "https://example.com"

actions:
  # Use ${param_name} for substitution
  - fill:
      selector: "#email"
      value: "${email}"

success:
  any:  # OR conditions
    - url_contains: "/success"
    - text_contains: "Thank you"
  # or use 'all' for AND conditions

on_failure:
  screenshot: "error_{timestamp}.png"
```

Action steps accept `operation_id` and `timeout_ms`. Click, type and key input
require an `expect` condition that is false before the action. Match the examples
to your application; locators are strict. Whole-workflow retries with more than
one attempt are rejected. Use the operation ID to inspect an uncertain result.
See [docs/operations.md](../../docs/operations.md) for the canonical `perform` request and
recovery commands.

Inside `repeat`, a step with an `operation_id` uses that ID on the first turn and
an ID derived from it (UUIDv5, logged) on each later one, so it acts every time.
Running the file again does not repeat a step whose ID already ran: leave
`operation_id` out of files that you run more than once.

`execute`, `assert_text`, `if_text_exists`, `if_selector_exists`, `try_click`,
`try_click_any` and the `text_contains` success condition look at the page once.
After a step that opened a page they first wait, up to 5 s, until its HTML has
all arrived. Content that scripts add later needs its own `wait_for` step.

Unknown keys are errors, at every level: the top level, `browser`, `params`,
`success`, `on_failure`, each action and anything nested in it (`expect`,
`imap`, `filter`, included flows). The error names the key, where it is and
the valid keys, and suggests a near miss:

```text
unknown key `valeu` in `click.expect`; valid keys: `contains`, `kind`, `value`; did you mean `value`?
```

Each action is a list item with exactly one key, and `back`, `forward` and
`reload` take no keys. `click` has no `scroll_into_view` (clicks always scroll
their target into view), and `fill`/`type` have no `human` (use
`input_mode: human`).

## Action Types

### Durable actions
- `perform: { operation_id?, frame?, row?, action, options?, exploratory? }` — Any typed action request, as in [docs/operations.md](../../docs/operations.md); without `operation_id` each run generates a fresh one. `exploratory: true` sends the action without an expectation and counts it done once it was sent (`outcome_unknown`), then waits at most 5 s for the answers to the requests it caused; `eoka script save` writes it for steps recorded without one. `frame: { url?, name?, index? }` addresses an iframe: the runner waits up to the step's `timeout_ms` for the first frame whose URL without query or fragment equals `url` and whose name equals `name` (`index` picks a later match, counted from 0 in page order), and locators with `frame_id: '@frame'` run in it. `eoka script save` writes this for steps taken inside an iframe. `row: [text, ...]` limits a `role:` target to the table row, list item or card that holds every entry exactly; the step fails before acting when no row or several rows do.

### Navigation
- `goto: { url }` — Navigate to URL
- `back` — Browser back
- `forward` — Browser forward
- `reload` — Refresh page

### Waiting
- `wait: { ms }` — Fixed delay
- `wait_for_network_idle: { idle_ms, timeout_ms }`
- `wait_for: { selector, timeout_ms }` — Wait for element
- `wait_for_visible: { selector, timeout_ms }`
- `wait_for_hidden: { selector, timeout_ms }`
- `wait_for_text: { text, timeout_ms }`
- `wait_for_url: { contains, timeout_ms }`
- `wait_for_email: { ... }` — Wait for IMAP email, extract link/code

### Clicking
- `click: { selector | text, human, expect, operation_id?, timeout_ms? }`
- `try_click: { selector | text, expect }` — Skip only a target unavailable before dispatch
- `try_click_any: { selectors?, texts?, expect }` — Try the candidates on the page in order (selectors first) until one completes; stops at the first uncertain result. It does not wait for a candidate to appear, and passes when none is there

### Input
- `fill: { selector | text, value, input_mode?, expect? }` — Replace the value; `input_mode` is `human` (default), `sequential` or `bulk`
- `type: { selector | text, value, input_mode?, expect }` — Append text
- `clear: { selector | text }` — Clear input field
- `select: { selector | text, value }` — Select dropdown option
- `press_key: { key, expect }` — Press key (Enter, Tab, Escape, ArrowDown, etc.)

### Mouse
- `hover: { selector | text }` — Hover over element

### Cookies
- `set_cookie: { name, value, domain?, path? }` — Set a cookie
- `delete_cookie: { name, domain? }` — Delete a cookie

### JavaScript
- `execute: { js }` — Run arbitrary JavaScript

### Scrolling
- `scroll: { direction, amount? }` — `up`, `down`, `left` or `right`, 300px per unit
- `scroll_to: { selector | text }`

### Debug
- `screenshot: { path }`
- `log: { message }`
- `assert_text: { text }`
- `assert_url: { contains }`

### Control Flow
- `if_text_exists: { text, then, else }`
- `if_selector_exists: { selector, then, else }`
- `repeat: { times, actions }`

### Composition
- `include: { path, params? }` — Include another config's actions

## wait_for_email

Waits for an email via IMAP, extracts a link or code, and optionally acts on it.

```yaml
actions:
  - wait_for_email:
      imap:
        host: "imap.gmail.com"
        port: 993
        tls: true
        username: "${imap_user}"
        password: "${imap_pass}"
        mailbox: "INBOX"
      filter:
        from: "no-reply@example.com"
        subject_contains: "Confirm your email"
        unseen_only: true
        since_minutes: 10
        mark_seen: true
      timeout_ms: 120000
      poll_interval_ms: 2000
      extract:
        link:
          allow_domains: ["example.com"]
      action:
        open_link: {}
```

```yaml
actions:
  - wait_for_email:
      imap:
        host: "imap.gmail.com"
        username: "${imap_user}"
        password: "${imap_pass}"
      filter:
        subject_contains: "Your verification code"
        unseen_only: true
      extract:
        code:
          regex: "(\\d{6})"
      action:
        fill:
          selector: "input[name=code]"
```

## Reusable Flows with Include

Create reusable building blocks:

```yaml
# flows/dismiss_cookies.yaml
name: "Dismiss Cookies"
target:
  url: "about:blank"
actions:
  - try_click_any:
      texts: ["Accept", "Accept All", "OK", "Got it"]
      expect: { kind: hidden, target: "css:#cookie-banner" }
```

```yaml
# flows/login.yaml
name: "Login"
params:
  email: { required: true }
  password: { required: true }
target:
  url: "about:blank"
actions:
  - fill: { selector: "#email", value: "${email}" }
  - fill: { selector: "#password", value: "${password}" }
  - click: { text: "Sign In", expect: { kind: url, value: "/dashboard", contains: true } }
```

Compose them in your main config:

```yaml
name: "Checkout Flow"
target:
  url: "https://shop.example.com"
actions:
  - include: { path: "flows/dismiss_cookies.yaml" }
  - include:
      path: "flows/login.yaml"
      params:
        email: "user@example.com"
        password: "secret"
  - click: { text: "Checkout", expect: { kind: url, value: "/checkout", contains: true } }
```

Include paths are relative to the config file's directory.

## Library Usage

```rust
use eoka_runner::{Config, Params, Runner};

// Simple usage
let config = Config::load("automation.yaml")?;
let mut runner = Runner::new(&config.browser).await?;
let result = runner.run(&config).await?;
println!("Success: {}", result.success);
runner.close().await?;

// With parameters
let params = Params::new()
    .set("email", "user@example.com")
    .set("password", "secret");
let config = Config::load_with_params("login.yaml", &params)?;
```

## Examples

See the `configs/` directory in this crate for example YAML configs.
