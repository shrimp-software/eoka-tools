use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn eoka_mcp() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_eoka-mcp"));
    command.env(
        eoka_protocol::env::MCP_FILE_ROOTS,
        std::env::temp_dir().join("eoka-mcp-binary-tests"),
    );
    command
}

#[test]
fn version_flag_prints_the_crate_version() {
    let output = eoka_mcp().arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("eoka-mcp {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_names_the_variables_that_choose_chrome() {
    let output = eoka_mcp().arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    for variable in [
        eoka_protocol::env::CHROME_PATH,
        eoka_protocol::env::NO_SANDBOX,
        eoka_protocol::env::PATCH_BINARY,
    ] {
        assert!(help.contains(variable), "{variable} missing from:\n{help}");
    }
}

#[test]
fn an_unknown_argument_is_a_usage_error() {
    let output = eoka_mcp().arg("serve").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn eoka_mcp_answers_the_mcp_handshake_on_stdio() {
    let mut child = eoka_mcp()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn eoka-mcp");
    let mut stdin = child.stdin.take().unwrap();
    for message in [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"binary-test","version":"0"}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    ] {
        writeln!(stdin, "{message}").unwrap();
    }
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let mut replies = Vec::new();
    while replies.len() < 2 {
        line.clear();
        assert!(
            reader.read_line(&mut line).unwrap() > 0,
            "eoka-mcp closed stdout"
        );
        replies.push(serde_json::from_str::<serde_json::Value>(&line).unwrap());
    }
    drop(stdin);
    let _ = child.wait();
    assert_eq!(
        replies[0]["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "navigate"));
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: a broken server should fail the test"
)]
fn session(command: &mut Command, calls: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn eoka-mcp");
    let mut stdin = child.stdin.take().unwrap();
    let mut messages = vec![
        serde_json::json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"binary-test","version":"0"}}}),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    ];
    for (index, call) in calls.iter().enumerate() {
        messages.push(
            serde_json::json!({"jsonrpc":"2.0","id":index + 1,"method":"tools/call","params":call}),
        );
    }
    for message in messages {
        writeln!(stdin, "{message}").unwrap();
    }
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let mut replies = Vec::new();
    while replies.len() <= calls.len() {
        line.clear();
        assert!(
            reader.read_line(&mut line).unwrap() > 0,
            "eoka-mcp closed stdout"
        );
        replies.push(serde_json::from_str::<serde_json::Value>(&line).unwrap());
    }
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    replies.sort_by_key(|reply| reply["id"].as_u64());
    replies
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: a missing text should fail the test"
)]
fn refusal_text(reply: &serde_json::Value) -> String {
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn local_files_outside_the_allowed_folder_are_refused() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("files");
    let secret = base.path().join("secret.js");
    std::fs::write(&secret, "1").unwrap();
    let replies = session(
        eoka_mcp()
            .env(eoka_protocol::env::MCP_FILE_ROOTS, &root)
            .env_remove(eoka_protocol::env::MCP_TOOLS)
            .env_remove(eoka_protocol::env::MCP_ALL_TOOLS),
        &[
            serde_json::json!({"name":"eval","arguments":{"file": secret}}),
            serde_json::json!({"name":"download_start","arguments":{"url":"https://example.com/a","output": root.join("a")}}),
        ],
    );
    let root = dunce::canonicalize(&root).unwrap();
    let instructions = replies[0]["result"]["instructions"].as_str().unwrap();
    assert!(
        instructions.contains(&root.display().to_string()),
        "{instructions}"
    );
    let outside = refusal_text(&replies[1]);
    assert!(outside.contains("outside the folders"), "{outside}");
    let unlisted = refusal_text(&replies[2]);
    assert!(unlisted.contains("not enabled"), "{unlisted}");
}

#[test]
fn the_default_folder_is_created_under_downloads() {
    let home = tempfile::tempdir().unwrap();
    session(
        eoka_mcp()
            .env("HOME", home.path())
            .env_remove(eoka_protocol::env::MCP_FILE_ROOTS),
        &[],
    );
    assert!(home.path().join("Downloads").join("eoka").is_dir());
}

struct Home {
    child: std::process::Child,
    port: u16,
    token: String,
    _state: tempfile::TempDir,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: a broken server should fail the test"
)]
impl Home {
    fn start() -> Self {
        let state = tempfile::tempdir().unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut child = eoka_mcp()
            .args(["home", "--no-tunnel", "--port", &port.to_string()])
            .env(eoka_protocol::env::STATE_DIR, state.path())
            .env(
                eoka_protocol::env::PROFILE_DIR,
                state.path().join("profiles"),
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to spawn eoka-mcp home");
        let mut banner = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut banner)
            .unwrap();
        assert!(
            banner.contains(&format!("http://127.0.0.1:{port}/mcp")),
            "{banner}"
        );
        let token = std::fs::read_to_string(state.path().join("home-token")).unwrap();
        Self {
            child,
            port,
            token,
            _state: state,
        }
    }

    fn post(&self, path: &str, authorization: Option<&str>, body: &serde_json::Value) -> String {
        use std::io::Read;
        let body = body.to_string();
        let authorization = authorization
            .map(|value| format!("Authorization: {value}\r\n"))
            .unwrap_or_default();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMCP-Protocol-Version: 2025-06-18\r\n{authorization}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    }

    fn call(&self, tool: &str, arguments: serde_json::Value) -> String {
        let bearer = format!("Bearer {}", self.token);
        self.post(
            "/mcp",
            Some(&bearer),
            &serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":arguments}}),
        )
    }
}

#[test]
fn home_answers_mcp_only_to_its_token() {
    let home = Home::start();
    let initialize = serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"binary-test","version":"0"}}});
    for refused in [None, Some("Bearer wrong"), Some(home.token.as_str())] {
        let reply = home.post("/mcp", refused, &initialize);
        assert!(reply.starts_with("HTTP/1.1 401"), "{refused:?}: {reply}");
        assert!(!reply.contains("serverInfo"));
    }
    let bearer = format!("Bearer {}", home.token);
    assert!(home
        .post("/elsewhere", Some(&bearer), &initialize)
        .starts_with("HTTP/1.1 404"));
    let reply = home.post("/mcp", Some(&bearer), &initialize);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.contains("content-type: application/json"), "{reply}");
    assert!(reply.contains("\"serverInfo\""), "{reply}");
}

#[test]
#[ignore = "requires Chrome; the home browser must not reach this machine"]
fn the_home_browser_cannot_open_a_service_on_this_machine() {
    let local = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    local.set_nonblocking(true).unwrap();
    let port = local.local_addr().unwrap().port();
    let home = Home::start();
    for host in ["127.0.0.1", "localhost"] {
        let reply = home.call(
            "navigate",
            serde_json::json!({"url": format!("http://{host}:{port}/")}),
        );
        assert!(reply.contains("navigation_failed"), "{host}: {reply}");
    }
    assert!(local.accept().is_err(), "Chrome reached the local service");
}
