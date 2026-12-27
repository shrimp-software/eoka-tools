#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variable {
    pub name: &'static str,
    pub read_by: &'static [&'static str],
    pub description: &'static str,
}

macro_rules! variables {
    ($($constant:ident = $name:literal, [$($reader:literal),+], $description:literal;)*) => {
        $(pub const $constant: &str = $name;)*

        pub const ALL: &[Variable] = &[$(Variable {
            name: $constant,
            read_by: &[$($reader),+],
            description: $description,
        }),*];
    };
}

variables! {
    CDP = "EOKA_CDP", ["eoka-cli"], "Connect to Chrome by DevTools port or WebSocket URL (`--cdp`)";
    AUTO_CONNECT = "EOKA_AUTO_CONNECT", ["eoka-cli"], "Auto-discover a running Chrome on ports 9222-9229 (`--auto-connect`)";
    FROM_PROFILE = "EOKA_FROM_PROFILE", ["eoka-cli"], "Launch with a copy of an existing Chrome profile directory, `auto` or a path (`--from-profile`)";
    NO_STEALTH = "EOKA_NO_STEALTH", ["eoka-cli"], "Disable stealth CDP filtering and evasion script injection (`--no-stealth`)";
    PERSIST = "EOKA_PERSIST", ["eoka-cli"], "Keep a durable Chrome profile for the session across restarts (`--persist`)";
    GEO_ALIGN = "EOKA_GEO_ALIGN", ["eoka-cli"], "Match timezone and language to the exit IP, looked up at ipwho.is (`--geo-align`; off by default)";
    NO_GEO_ALIGN = "EOKA_NO_GEO_ALIGN", ["eoka-cli"], "Kept for older scripts: geo alignment is off unless `--geo-align` is given (`--no-geo-align`)";
    NO_SANDBOX = "EOKA_NO_SANDBOX", ["eoka-cli", "eoka-mcp", "eoka-runner", "eoka-server"], "Disable Chrome's sandbox, only for containers and CI that cannot run it (`--no-sandbox`; the MCP server, eoka-runner and the SDKs' eoka-server take any value but `0` or `false`)";
    NO_JS = "EOKA_NO_JS", ["eoka-cli"], "Start with JavaScript blocked by default (`--no-js`)";
    AUTO_SOLVE_CLOUDFLARE = "EOKA_AUTO_SOLVE_CLOUDFLARE", ["eoka-cli", "eoka-mcp"], "Solve full-page Cloudflare challenges in every tab (`--auto-solve-cloudflare`; the MCP server takes `1` or `true`)";
    PROXY = "EOKA_PROXY", ["eoka-cli", "eoka-mcp"], "Proxy for a launched browser (`--proxy`): a URL or `host:port:user:pass`, optionally followed by its two-letter country, which sets the browser's timezone, languages and geolocation";
    PROXY_FILE = "EOKA_PROXY_FILE", ["eoka-cli", "eoka-mcp"], "File of proxies, one per line in `--proxy` form (country optional); each launch picks one of its non-empty, non-`#` lines (`--proxy-file`). The MCP server prefers it over `EOKA_PROXY`";
    IDLE_TIMEOUT = "EOKA_IDLE_TIMEOUT", ["eoka-cli"], "Milliseconds a session daemon with no clients stays up (default 1800000)";
    QUEUE_WAIT_MS = "EOKA_QUEUE_WAIT_MS", ["eoka-cli"], "Milliseconds a command waits for a busy session before `daemon_busy` (default 5000; read when the daemon starts)";
    REPLY_TIMEOUT_MS = "EOKA_REPLY_TIMEOUT_MS", ["eoka-sdk"], "Reply deadline in milliseconds for daemon commands without their own timeout (CLI and Rust SDK)";
    BIN = "EOKA_BIN", ["eoka-sdk"], "`eoka` binary the Rust SDK starts as the session daemon when the host program is not the CLI (default `eoka` on `PATH`)";
    MCP_TOOLS = "EOKA_MCP_TOOLS", ["eoka-mcp"], "Tools the MCP server lists, separated by `,`: `core` (default, about 25 tools), `standard` (every tool but the opt-in ones), `all`, or tool names added to `core`";
    MCP_ALL_TOOLS = "EOKA_MCP_ALL_TOOLS", ["eoka-mcp"], "List every tool, opt-in ones included, like `EOKA_MCP_TOOLS=all` (any value but `0` or `false`)";
    HEADLESS = "EOKA_HEADLESS", ["eoka-mcp"], "Launch the MCP browser headless (default); `0` or `false` launches it headed";
    PROFILE_DIR = "EOKA_PROFILE_DIR", ["eoka-protocol"], "Base directory for `--persist` profiles (default `$XDG_STATE_HOME/eoka/profiles`, `%LOCALAPPDATA%\\eoka\\profiles` on Windows)";
    STATE_DIR = "EOKA_STATE_DIR", ["eoka-server"], "Directory for operation and download history (default `$XDG_STATE_HOME/eoka` or the platform's user state directory)";
    MCP_FILE_ROOTS = "EOKA_MCP_FILE_ROOTS", ["eoka-mcp"], "Folders the MCP server may read and write local files in, separated like `PATH` (default `~/Downloads/eoka`, created on start); `*` lifts the limit. Paths outside them, uploads included, are refused";
    ALLOW_FILE_URLS = "EOKA_ALLOW_FILE_URLS", ["eoka-server"], "Allow `file:` URLs (`1` or `true`); the CLI session daemon reads it when it starts";
    PATCH_BINARY = "EOKA_PATCH_BINARY", ["eoka-server"], "Patch the Chrome binary when the launch does not decide (`1` or `true`; default off)";
    CHROME_PATH = "EOKA_CHROME_PATH", ["eoka-server"], "Chrome executable to launch instead of the discovered one";
    CHROME_ARGS = "EOKA_CHROME_ARGS", ["eoka-server"], "Extra Chrome command-line arguments, separated by `:`";
    WARM_BROWSERS = "EOKA_WARM_BROWSERS", ["eoka-server"], "Set to 1 so an `eoka-server` sidecar launches its browser as soon as it starts, ready for a default `browser.launch` (default 0). A sidecar runs one browser, so higher numbers act as 1";
}

pub fn no_sandbox() -> bool {
    std::env::var(NO_SANDBOX).is_ok_and(|value| value != "0" && value != "false")
}

#[cfg(test)]
mod tests;
