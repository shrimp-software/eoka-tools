use super::*;
use tokio::io::BufReader;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixListener;

fn hello(extra: serde_json::Value) -> serde_json::Value {
    let mut hello = serde_json::json!({"protocol": eoka_protocol::sidecar::PROTOCOL_VERSION,"mode":"headless","configurationFingerprint":test_client("fixture").spec.configuration_fingerprint()});
    for (key, value) in extra.as_object().into_iter().flatten() {
        hello[key] = value.clone();
    }
    hello
}

async fn handshake(listener: &UnixListener) {
    handshake_with(listener, serde_json::json!({})).await;
}

async fn handshake_with(listener: &UnixListener, extra: serde_json::Value) {
    let (stream, _) = listener.accept().await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let frame = wire::read_frame(&mut reader).await.unwrap().unwrap();
    assert_eq!(frame["method"], wire::HELLO);
    let reply = wire::reply_frame(&frame["id"], &Response::ok(hello(extra)));
    wire::write_frame(&mut writer, &reply).await.unwrap();
}

struct Conn {
    _reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    id: serde_json::Value,
}

impl Conn {
    async fn reply(&mut self, response: &Response) {
        let frame = wire::reply_frame(&self.id, response);
        wire::write_frame(&mut self.writer, &frame).await.unwrap();
    }
}

async fn next_request(listener: &UnixListener) -> (Conn, Request) {
    let (stream, _) = listener.accept().await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let (id, request) = wire::accept(&mut reader, &mut writer, &hello(serde_json::json!({})))
        .await
        .unwrap()
        .unwrap();
    (
        Conn {
            _reader: reader,
            writer,
            id,
        },
        request,
    )
}

fn fake_daemon(prefix: &str) -> (String, std::path::PathBuf, UnixListener) {
    let session = format!("{prefix}-{}", uuid::Uuid::new_v4());
    session::ensure_runtime_dir().unwrap();
    let socket = session::socket_path(&session);
    let listener = UnixListener::bind(&socket).unwrap();
    (session, socket, listener)
}

#[tokio::test]
async fn a_daemon_that_accepts_but_stays_silent_is_reported_as_unresponsive() {
    let (session, socket, listener) = fake_daemon("silent-daemon");
    let server = tokio::spawn(async move {
        let (held, _) = listener.accept().await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(1500), listener.accept())
                .await
                .is_err(),
            "nothing may be sent after an unanswered handshake"
        );
        drop(held);
    });
    let started = std::time::Instant::now();
    let response = test_client(&session).info().await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "daemon_unresponsive");
    assert!(detail.message.contains("No command was sent"));
    let hint = detail.hint.unwrap();
    assert!(hint.contains(&format!("eoka --session {session} status")));
    assert!(hint.contains(&format!("eoka --session {session} kill")));
    assert_eq!(
        detail.context.unwrap().action_status,
        Some(eoka_protocol::ActionStatus::NotAttempted)
    );
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn an_unanswered_read_times_out_with_the_daemon_activity_and_is_not_replayed() {
    let (session, socket, listener) = fake_daemon("reply-timeout");
    let server = tokio::spawn(async move {
        handshake_with(&listener, serde_json::json!({"commandLimitMs":100})).await;
        let (_held, request) = next_request(&listener).await;
        assert_eq!(request.cmd(), "info");
        handshake_with(
            &listener,
            serde_json::json!({"activity":{"busy":{"cmd":"info","for_ms":400},"queued":0,"blocker":null}}),
        )
        .await;
        assert!(
            tokio::time::timeout(Duration::from_millis(300), listener.accept())
                .await
                .is_err(),
            "an unanswered command must not be sent again"
        );
    });
    let started = std::time::Instant::now();
    let response = test_client(&session).info().await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(!response.ok);
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "reply_timeout");
    assert!(
        detail.message.contains("No reply to `info`"),
        "{}",
        detail.message
    );
    assert!(
        detail.message.contains("still running `info`"),
        "{}",
        detail.message
    );
    assert!(detail.message.contains("Nothing was sent again"));
    assert_eq!(detail.retryable, Some(true));
    assert!(detail.context.is_none());
    assert!(detail.hint.unwrap().contains("status"));
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn an_unanswered_script_reports_that_it_may_have_run() {
    let (session, socket, listener) = fake_daemon("script-timeout");
    let server = tokio::spawn(async move {
        handshake_with(&listener, serde_json::json!({"commandLimitMs":100})).await;
        let (held, request) = next_request(&listener).await;
        assert_eq!(request.cmd(), "exec");
        let (probe, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_millis(1700)).await;
        drop((probe, held));
    });
    let response = test_client(&session)
        .exec(serde_json::from_value(serde_json::json!({"code":"() => 1"})).unwrap())
        .await
        .unwrap();
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "reply_timeout");
    assert!(detail.message.contains("does not answer status probes"));
    assert!(detail
        .message
        .contains("may have run; it was not sent again"));
    assert_eq!(detail.retryable, Some(false));
    assert_eq!(
        detail.context.unwrap().action_status,
        Some(eoka_protocol::ActionStatus::MayHaveExecuted)
    );
    assert!(detail.hint.unwrap().contains("kill"));
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn a_busy_refusal_is_returned_as_is_and_never_replayed() {
    let (session, socket, listener) = fake_daemon("busy-daemon");
    let server = tokio::spawn(async move {
        handshake(&listener).await;
        let (mut conn, _) = next_request(&listener).await;
        let busy = Response::err_detail(
            eoka_protocol::ErrorDetail::new(
                "daemon_busy",
                "Session `work` is busy: `wait` has been running for 9.0 s. `text` was not started.",
            )
            .retryable(true)
            .hint("Run it again once the running command returns."),
        );
        conn.reply(&busy).await;
        assert!(
            tokio::time::timeout(Duration::from_millis(200), listener.accept())
                .await
                .is_err(),
            "a refused command must not be retried by the client"
        );
    });
    let response = test_client(&session).text().await.unwrap();
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "daemon_busy");
    assert!(detail.message.contains("`wait` has been running"));
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn a_missing_session_names_the_command_that_starts_it() {
    let name = format!("absent-{}", uuid::Uuid::new_v4());
    let client = test_client(&name);
    let read = client.info().await.unwrap();
    let detail = read.error_detail.unwrap();
    assert_eq!(detail.code, "session_unavailable");
    assert!(detail.message.contains(&name));
    assert!(detail
        .hint
        .unwrap()
        .contains(&format!("eoka --session {name} open URL")));
    let observed = client
        .agent_observe(Default::default())
        .await
        .unwrap()
        .error_detail
        .unwrap();
    assert_eq!(observed.code, "session_unavailable");
    let step = client
        .agent_step(
            serde_json::from_value(serde_json::json!({"action":{"kind":"press_key","key":"Tab"}}))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(step.data.unwrap()["status"], "not_dispatched");
    assert!(!session::socket_path(&name).exists());
}

#[test]
fn every_request_has_a_reply_deadline_derived_from_its_own_timeout() {
    let request =
        |cmd: &str, args: serde_json::Value| eoka_protocol::request_from_cmd(cmd, args).unwrap();
    let budget = |cmd: &str, args: serde_json::Value, limit: Option<u64>| {
        reply_budget(&request(cmd, args), limit).as_millis() as u64
    };
    let none = serde_json::json!({});
    assert_eq!(
        budget("info", none.clone(), Some(30_000)),
        30_000 + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget("info", none.clone(), Some(90_000)),
        90_000 + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget("info", none.clone(), None),
        UNKNOWN_COMMAND_LIMIT_MS + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget(
            "wait",
            serde_json::json!({"text":"Done","timeout":45_000}),
            Some(30_000)
        ),
        45_000 + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget("wait", serde_json::json!({"ms":2_000}), Some(30_000)),
        2_000 + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget(
            "open",
            serde_json::json!({"url":"https://example.test/","timeout_ms":5_000}),
            None
        ),
        5_000 + LAUNCH_MARGIN_MS + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget(
            "agent_observe",
            serde_json::json!({"timeout_ms":3_000}),
            None
        ),
        4_000
    );
    assert_eq!(
        budget(
            "agent_step",
            serde_json::json!({"action":{"kind":"back"},"timeout_ms":120_000}),
            None
        ),
        61_000
    );
    assert_eq!(
        budget(
            "operation_wait",
            serde_json::json!({"id":"x","timeout_ms":70_000}),
            None
        ),
        70_000 + REPLY_MARGIN_MS
    );
    assert_eq!(
        budget("session_hello", none, None),
        HELLO_LIMIT.as_millis() as u64
    );
}

#[tokio::test]
async fn agent_step_allocates_id_before_transport_and_retains_it_on_disconnect() {
    let (session, socket, listener) = fake_daemon("agent-step");
    let server = tokio::spawn(async move {
        handshake(&listener).await;
        let (_conn, request) = next_request(&listener).await;
        let Request::AgentStep(args) = request else {
            panic!("wrong request")
        };
        args.operation_id.unwrap()
    });
    let request =
        serde_json::from_value(serde_json::json!({"action":{"kind":"press_key","key":"Tab"}}))
            .unwrap();
    let response = test_client(&session).agent_step(request).await.unwrap();
    let id = server.await.unwrap();
    assert!(!response.ok);
    assert!(response.error.unwrap().contains(&id));
    assert_eq!(response.error_detail.unwrap().retryable, Some(false));
    std::fs::remove_file(socket).unwrap();
}

#[test]
fn the_daemon_is_the_eoka_cli_not_whatever_program_uses_the_sdk() {
    let cli = std::path::PathBuf::from("/opt/tools/eoka-renamed");
    assert_eq!(
        daemon_program(Some(&cli), Some("/elsewhere/eoka".into())),
        cli
    );
    assert_eq!(
        daemon_program(None, Some("/elsewhere/eoka".into())),
        std::path::PathBuf::from("/elsewhere/eoka")
    );
    assert_eq!(
        daemon_program(None, Some("".into())),
        std::path::PathBuf::from("eoka")
    );
    assert_eq!(daemon_program(None, None), std::path::PathBuf::from("eoka"));
}

fn spec(proxy: Option<&str>, pool: &[&str], sandbox: bool) -> LaunchSpec {
    LaunchSpec::Launch {
        headless: true,
        from_profile: None,
        clone_state_from: None,
        no_stealth: false,
        proxy: proxy.map(str::to_owned),
        proxy_pool: pool.iter().map(|line| (*line).to_owned()).collect(),
        no_js: false,
        js_allow: Vec::new(),
        js_block: Vec::new(),
        persist: false,
        geo_align: false,
        auto_solve_cloudflare: false,
        sandbox,
    }
}

#[test]
fn disabling_the_sandbox_is_a_creation_setting() {
    assert!(!spec(None, &[], true).has_creation_settings());
    assert!(spec(None, &[], false).has_creation_settings());
    assert_ne!(
        spec(None, &[], true).configuration_fingerprint(),
        spec(None, &[], false).configuration_fingerprint()
    );
}

#[test]
fn only_settings_the_caller_names_must_match_the_running_session() {
    let hello = |running: &LaunchSpec| serde_json::json!({"configurationFingerprint": running.configuration_fingerprint(), "settingFingerprints": running.setting_fingerprints()});
    let running = hello(&spec(Some("http://b:1"), &[], false));
    assert_eq!(conflicting_setting(&spec(None, &[], false), &running), None);
    assert_eq!(
        conflicting_setting(
            &spec(Some("http://a:1"), &["http://a:1", "http://b:1"], false),
            &running
        ),
        None
    );
    assert_eq!(
        conflicting_setting(&spec(Some("http://a:1"), &["http://a:1"], false), &running).as_deref(),
        Some("proxy")
    );
    assert_eq!(
        conflicting_setting(&spec(None, &[], true), &hello(&spec(None, &[], true))),
        None
    );
    let without_sandbox = hello(&spec(None, &[], true));
    assert_eq!(
        conflicting_setting(&spec(None, &[], false), &without_sandbox).as_deref(),
        Some("sandbox")
    );
    let old_daemon = serde_json::json!({"configurationFingerprint": "elsewhere"});
    assert!(conflicting_setting(&spec(None, &[], false), &old_daemon).is_some());
}

fn test_client(session: &str) -> EokaClient {
    EokaClient::new(session, LaunchSpec::launch(true))
}

#[tokio::test]
async fn typed_mouse_down_helper_sends_protocol_request() {
    let (session, socket, listener) = fake_daemon("held-input");

    let server = tokio::spawn(async move {
        handshake(&listener).await;
        let (mut conn, request) = next_request(&listener).await;
        assert_eq!(request.cmd(), "mouse_down");
        assert_eq!(request.args_json()["x"], 10.0);
        assert_eq!(request.args_json()["y"], 20.0);
        assert_eq!(request.args_json()["button"], "left");
        conn.reply(&Response::ok_text("ok")).await;
    });

    let response = test_client(&session)
        .mouse_down(MouseButtonArgs {
            x: 10.0,
            y: 20.0,
            button: eoka_protocol::MouseButton::Left,
        })
        .await
        .unwrap();

    assert!(response.ok);
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn existing_session_requests_never_launch_a_daemon() {
    let name = format!("datadome-missing-{}", std::process::id());
    let response = test_client(&name)
        .captcha_datadome(CaptchaDatadomeArgs::default())
        .await
        .unwrap();
    assert!(!response.ok);
    assert_eq!(response.error_detail.unwrap().code, "session_unavailable");
    assert!(!session::socket_path(&name).exists());
    assert!(!session::pid_path(&name).exists());
    for request in [
        Request::Frames,
        Request::FrameEval(FrameEvalArgs {
            frame: "id:fixture-frame".into(),
            code: Some("1+1".into()),
            file: None,
        }),
    ] {
        let response = test_client(&name).call(request).await.unwrap();
        assert_eq!(response.error_detail.unwrap().code, "session_unavailable");
        assert!(!session::socket_path(&name).exists());
        assert!(!session::pid_path(&name).exists());
    }
    let invalid = test_client(&name)
        .captcha_datadome(CaptchaDatadomeArgs {
            max_attempts: 0,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(invalid.error_detail.unwrap().code, "invalid_input");
}

#[tokio::test]
async fn existing_session_transport_failures_are_not_replayed() {
    for request in [
        Request::CaptchaDatadome(CaptchaDatadomeArgs::default()),
        Request::Frames,
        Request::FrameEval(FrameEvalArgs {
            frame: "id:fixture-frame".into(),
            code: Some("1+1".into()),
            file: None,
        }),
    ] {
        let cmd = request.cmd();
        for error in [None, Some("channel is empty and sending half is closed")] {
            let (session, socket, listener) = fake_daemon(cmd);
            let server = tokio::spawn(async move {
                handshake(&listener).await;
                let (mut conn, request) = next_request(&listener).await;
                assert_eq!(request.cmd(), cmd);
                if let Some(message) = error {
                    conn.reply(&Response::err(message)).await;
                }
                drop(conn);
                assert!(
                    tokio::time::timeout(Duration::from_millis(150), listener.accept())
                        .await
                        .is_err()
                );
            });
            let response = test_client(&session).call(request.clone()).await.unwrap();
            assert!(!response.ok);
            if error.is_none() {
                assert_eq!(
                    response.error_detail.as_ref().unwrap().code,
                    if cmd == "captcha_datadome" {
                        "datadome_transport_error"
                    } else {
                        "frame_transport_error"
                    }
                );
            }
            server.await.unwrap();
            std::fs::remove_file(socket).unwrap();
        }
    }
}

#[tokio::test]
async fn downloads_require_existing_sessions_and_never_replay() {
    let args = eoka_protocol::DownloadStartArgs {
        operation_id: None,
        click: Some("css:#download".into()),
        url: None,
        output: "/tmp/not-created".into(),
        expect_bytes: None,
        start_timeout_ms: 1000,
    };
    let name = format!("download-missing-{}", std::process::id());
    let response = test_client(&name)
        .download_start(args.clone())
        .await
        .unwrap();
    assert_eq!(response.error_detail.unwrap().code, "session_unavailable");
    assert!(!session::pid_path(&name).exists());
    let (session, socket, listener) = fake_daemon("download-transport");
    let server = tokio::spawn(async move {
        handshake(&listener).await;
        let (conn, request) = next_request(&listener).await;
        assert!(
            matches!(request,Request::ActionCommand(ref a) if a.command=="download_start" && !a.operation_id.is_empty())
        );
        drop(conn);
        assert!(
            tokio::time::timeout(Duration::from_millis(150), listener.accept())
                .await
                .is_err()
        );
    });
    let response = test_client(&session).download_start(args).await.unwrap();
    assert_eq!(
        response.error_detail.unwrap().code,
        "download_transport_error"
    );
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn typed_open_helper_sends_protocol_request() {
    let (session, socket, listener) = fake_daemon("typed-open");

    let server = tokio::spawn(async move {
        handshake(&listener).await;
        let (mut conn, request) = next_request(&listener).await;
        assert_eq!(request.cmd(), "open");
        assert_eq!(request.args_json()["url"], "https://example.com");
        conn.reply(&Response::ok_text("ok")).await;
    });

    let response = test_client(&session)
        .open(OpenArgs {
            url: "https://example.com".to_string(),
            ..Default::default()
        })
        .await
        .unwrap();

    assert!(response.ok);
    server.await.unwrap();
    std::fs::remove_file(socket).unwrap();
}

#[tokio::test]
async fn a_daemon_from_another_version_is_reported_as_a_version_mismatch() {
    let (session, socket, listener) = fake_daemon("old-daemon");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut length = [0u8; 4];
        tokio::io::AsyncReadExt::read_exact(&mut stream, &mut length)
            .await
            .unwrap();
        assert!(u32::from_be_bytes(length) > 64 * 1024 * 1024);
    });
    let started = std::time::Instant::now();
    let response = test_client(&session).info().await.unwrap();
    server.await.unwrap();
    let _ = std::fs::remove_file(socket);
    let detail = response.error_detail.unwrap();
    assert_eq!(detail.code, "protocol_mismatch");
    assert!(detail.hint.unwrap().contains("eoka update --kill-daemons"));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn killing_a_daemon_stops_its_process_and_removes_its_files() {
    let (session, socket, listener) = fake_daemon("kill-daemon");
    let mut daemon = StdCommand::new("sleep").arg("30").spawn().unwrap();
    std::fs::write(session::pid_path(&session), daemon.id().to_string()).unwrap();
    let reaper = std::thread::spawn(move || daemon.wait().unwrap());
    let killed = tokio::task::spawn_blocking(move || kill_daemon(&session))
        .await
        .unwrap()
        .unwrap();
    assert!(killed);
    assert!(!reaper.join().unwrap().success());
    assert!(!socket.exists());
    drop(listener);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn killing_a_daemon_nobody_reaps_does_not_wait_for_its_zombie() {
    let (session, socket, listener) = fake_daemon("zombie-daemon");
    let pid_path = session::pid_path(&session);
    let mut daemon = StdCommand::new("sleep").arg("30").spawn().unwrap();
    std::fs::write(&pid_path, daemon.id().to_string()).unwrap();
    let killed = tokio::task::spawn_blocking(move || kill_daemon(&session))
        .await
        .unwrap();
    let pid = libc::pid_t::try_from(daemon.id()).unwrap();
    assert!(signal(pid, 0), "the daemon is still an unreaped zombie");
    assert!(!is_running(pid));
    assert!(killed.unwrap());
    assert!(!socket.exists());
    assert!(!pid_path.exists());
    daemon.wait().unwrap();
    drop(listener);
}

#[tokio::test]
async fn killing_a_daemon_waits_for_the_process_after_its_files_are_gone() {
    let (session, socket, listener) = fake_daemon("slow-exit-daemon");
    let pid_path = session::pid_path(&session);
    let finished = pid_path.with_extension("finished");
    let mut daemon = StdCommand::new("sh")
        .arg("-c")
        .arg(r#"trap 'rm "$1"; sleep 0.5; : > "$2"; exit' TERM; echo $$ > "$1.new"; mv "$1.new" "$1"; while :; do sleep 0.01; done"#)
        .arg("sh")
        .arg(&pid_path)
        .arg(&finished)
        .spawn()
        .unwrap();
    while !pid_path.exists() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let reaper = std::thread::spawn(move || daemon.wait().unwrap());
    let killed = tokio::task::spawn_blocking(move || kill_daemon(&session))
        .await
        .unwrap()
        .unwrap();
    assert!(killed);
    assert!(
        finished.exists(),
        "kill returned while the daemon still ran"
    );
    reaper.join().unwrap();
    std::fs::remove_file(finished).unwrap();
    std::fs::remove_file(socket).unwrap();
    drop(listener);
}

#[cfg(target_os = "linux")]
#[test]
fn only_a_process_with_no_running_thread_counts_as_finished() {
    let stat = |name: &str, state: &str, threads: u32| {
        format!("42 ({name}) {state} 1 42 42 0 -1 4227084 99 0 1 0 0 0 0 0 20 0 {threads} 0 641346 0 0\n")
    };
    assert!(stat_shows_a_finished_process(&stat("eoka", "Z", 1)));
    assert!(stat_shows_a_finished_process(&stat("eoka", "X", 0)));
    assert!(!stat_shows_a_finished_process(&stat("eoka", "Z", 2)));
    for state in ["R", "S", "D", "T"] {
        assert!(!stat_shows_a_finished_process(&stat("a) Z 1", state, 1)));
    }
    assert!(!stat_shows_a_finished_process(""));
}

#[tokio::test(start_paused = true)]
async fn a_starting_daemon_is_reached_soon_after_it_listens() {
    serve_daemons_from("true".into());
    let session = format!("quick-start-{}", uuid::Uuid::new_v4());
    session::ensure_runtime_dir().unwrap();
    let socket = session::socket_path(&session);
    let bound = socket.clone();
    let daemon = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(25)).await;
        UnixListener::bind(bound).unwrap()
    });
    let started = tokio::time::Instant::now();
    start_daemon(&session, &LaunchSpec::launch(true))
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_millis(50));
    drop(daemon.await.unwrap());
    std::fs::remove_file(socket).unwrap();
    let _ = std::fs::remove_file(session::log_path(&session));
}

#[test]
fn a_daemon_that_exits_at_start_is_reported_with_its_own_error() {
    let log = std::env::temp_dir().join(format!("eoka-start-{}.log", uuid::Uuid::new_v4()));
    std::fs::write(
        &log,
        "[eoka] daemon error: Session x already has a running daemon\n[eoka] daemon started\n[eoka] daemon error: path must be shorter than SUN_LEN\n",
    )
    .unwrap();
    assert_eq!(
        last_daemon_error(&log).as_deref(),
        Some("path must be shorter than SUN_LEN")
    );
    std::fs::write(&log, "[eoka] daemon started\n").unwrap();
    assert_eq!(last_daemon_error(&log), None);
    std::fs::remove_file(&log).unwrap();
}

#[test]
fn a_hint_quotes_a_session_name_with_a_space() {
    assert_eq!(super::session_flag("default"), "");
    assert_eq!(super::session_flag("work"), "--session work ");
    assert_eq!(super::session_flag("my work"), "--session 'my work' ");
}

#[tokio::test]
async fn calls_made_together_are_sent_in_order_and_answered_in_any() {
    const CALLS: u64 = 24;
    let (session, socket, listener) = fake_daemon("in-order");
    let (arrived, mut arrivals) = tokio::sync::mpsc::unbounded_channel();
    let server = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let arrived = arrived.clone();
            tokio::spawn(async move {
                let (reader, mut writer) = stream.into_split();
                let mut reader = BufReader::new(reader);
                let greeting = hello(serde_json::json!({}));
                let Ok(Some((id, request))) =
                    wire::accept(&mut reader, &mut writer, &greeting).await
                else {
                    return;
                };
                let Request::Wait(args) = request else {
                    panic!("{request:?}")
                };
                arrived
                    .send((args.ms.unwrap(), id, reader, writer))
                    .unwrap();
            });
        }
    });
    let client = test_client(&session);
    let calls: Vec<_> = (0..CALLS)
        .map(|ms| {
            let client = client.clone();
            tokio::spawn(async move {
                let args = eoka_protocol::WaitArgs {
                    ms: Some(ms),
                    ..Default::default()
                };
                client.wait(args).await.unwrap().data
            })
        })
        .collect();
    let mut waiting = Vec::new();
    for expected in 0..CALLS {
        let call = arrivals.recv().await.unwrap();
        assert_eq!(call.0, expected);
        waiting.push(call);
    }
    for (ms, id, _reader, mut writer) in waiting.into_iter().rev() {
        let reply = wire::reply_frame(&id, &Response::ok(serde_json::json!(ms)));
        wire::write_frame(&mut writer, &reply).await.unwrap();
    }
    for (ms, call) in (0..CALLS).zip(calls) {
        assert_eq!(call.await.unwrap(), Some(serde_json::json!(ms)));
    }
    server.abort();
    std::fs::remove_file(socket).unwrap();
}
