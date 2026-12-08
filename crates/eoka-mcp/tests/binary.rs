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
            serde_json::json!({"name":"extract","arguments":{"file": secret}}),
            serde_json::json!({"name":"download_start","arguments":{"url":"https://example.com/a","output": root.join("a")}}),
        ],
    );
    let root = std::fs::canonicalize(&root).unwrap();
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
