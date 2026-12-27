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
    let replies = session(&mut eoka_mcp(), &[("tools/list", serde_json::json!({}))]);
    assert_eq!(
        replies[0]["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "navigate"));
}

#[cfg(unix)]
#[test]
fn the_server_answers_while_its_clients_job_is_suspended() {
    use std::os::unix::process::CommandExt;
    let mut job = Command::new("sh")
        .args(["-c", "\"$0\"; exit $?", env!("CARGO_BIN_EXE_eoka-mcp")])
        .env(
            eoka_protocol::env::MCP_FILE_ROOTS,
            std::env::temp_dir().join("eoka-mcp-binary-tests"),
        )
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let group = format!("-{}", job.id());
    let signal_job = |signal: &str| {
        let status = Command::new("kill")
            .args([signal, "--", &group])
            .status()
            .unwrap();
        assert!(status.success());
    };
    let mut stdin = job.stdin.take().unwrap();
    let stdout = BufReader::new(job.stdout.take().unwrap());
    let (reply, replies) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            let _ = reply.send(line);
        }
    });
    let patience = std::time::Duration::from_secs(60);
    writeln!(stdin, "{}", serde_json::json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"binary-test","version":"0"}}})).unwrap();
    replies.recv_timeout(patience).unwrap();
    signal_job("-STOP");
    writeln!(
        stdin,
        "{}\n{}",
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})
    )
    .unwrap();
    let answered = replies.recv_timeout(patience);
    signal_job("-CONT");
    drop(stdin);
    assert!(job.wait().unwrap().success());
    assert!(answered.unwrap().contains("navigate"));
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: a broken server should fail the test"
)]
fn session(
    command: &mut Command,
    requests: &[(&str, serde_json::Value)],
) -> Vec<serde_json::Value> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn eoka-mcp");
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut send = |message: serde_json::Value, id: Option<u64>| {
        writeln!(stdin, "{message}").unwrap();
        let id = id?;
        let mut line = String::new();
        loop {
            line.clear();
            assert!(
                reader.read_line(&mut line).unwrap() > 0,
                "eoka-mcp closed stdout"
            );
            let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == id {
                return Some(reply);
            }
        }
    };
    let mut replies = Vec::from_iter(send(
        serde_json::json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"binary-test","version":"0"}}}),
        Some(0),
    ));
    send(
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        None,
    );
    replies.extend((1..).zip(requests).filter_map(|(id, (method, params))| {
        send(
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
            Some(id),
        )
    }));
    drop(stdin);
    let _ = child.wait();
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
            (
                "tools/call",
                serde_json::json!({"name":"eval","arguments":{"file": secret}}),
            ),
            (
                "tools/call",
                serde_json::json!({"name":"download_start","arguments":{"url":"https://example.com/a","output": root.join("a")}}),
            ),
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

#[cfg(unix)]
fn files_under(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[cfg(unix)]
#[test]
#[ignore = "requires Chrome"]
fn a_page_cannot_save_a_download_outside_the_allowed_folder() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("files");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = [0; 4096];
            let _ = std::io::Read::read(&mut stream, &mut request);
            let body = r#"<a id="a" download="evil.sh" href="data:text/plain,payload">x</a><script>document.getElementById("a").click()</script>"#;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let mut command = eoka_mcp();
    command
        .env("HOME", home.path())
        .env(eoka_protocol::env::MCP_FILE_ROOTS, &root)
        .env(eoka_protocol::env::MCP_TOOLS, "all");
    if let Some(chrome) = std::env::var_os("EOKA_TEST_CHROME_PATH") {
        command.env(eoka_protocol::env::CHROME_PATH, chrome);
    }
    let replies = session(
        &mut command,
        &[
            (
                "tools/call",
                serde_json::json!({"name":"navigate","arguments":{"url": url}}),
            ),
            (
                "tools/call",
                serde_json::json!({"name":"wait_ms","arguments":{"ms": 3000}}),
            ),
        ],
    );
    for reply in &replies {
        assert_ne!(reply["result"]["isError"], true, "{reply}");
    }
    let saved: Vec<_> = files_under(home.path())
        .into_iter()
        .filter(|path| path.to_string_lossy().contains("evil.sh"))
        .collect();
    assert!(saved.is_empty(), "the page saved {saved:?}");
}
