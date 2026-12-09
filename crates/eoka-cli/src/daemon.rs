mod frontdoor;
#[cfg(test)]
#[cfg(unix)]
mod idle_file_tests;

use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use eoka_protocol::LaunchSpec;
use eoka_protocol::{Request, Response};
use eoka_sdk::session;
use eoka_server::engine::Engine;

pub fn idle_timeout() -> Duration {
    let ms = std::env::var(eoka_protocol::env::IDLE_TIMEOUT)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(30 * 60 * 1000);
    Duration::from_millis(ms)
}

#[cfg(unix)]
fn shutdown_signal() -> std::io::Result<impl std::future::Future<Output = &'static str>> {
    use tokio::signal::unix::{signal, SignalKind};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => "SIGTERM",
            _ = interrupt.recv() => "SIGINT",
        }
    })
}

#[cfg(windows)]
fn shutdown_signal() -> std::io::Result<impl std::future::Future<Output = &'static str>> {
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};
    let mut interrupt = ctrl_c()?;
    let mut brk = ctrl_break()?;
    let mut close = ctrl_close()?;
    let mut shutdown = ctrl_shutdown()?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => "Ctrl-C",
            _ = brk.recv() => "Ctrl-Break",
            _ = close.recv() => "console close",
            _ = shutdown.recv() => "system shutdown",
        }
    })
}

fn maintenance_period(idle_timeout: Duration) -> Duration {
    (idle_timeout / 4).clamp(Duration::from_millis(25), Duration::from_secs(1))
}

pub async fn run(session_name: &str, spec: LaunchSpec, timeout: Duration) -> anyhow::Result<()> {
    let _session_lock = session::acquire_daemon_lock(session_name)?;

    let sock_path = session::trusted_socket_path(session_name)?;
    let pid_path = session::pid_path(session_name);

    let listener = eoka_sdk::ipc::Listener::bind(session_name)?;
    session::write_pid_file(session_name)?;

    eprintln!(
        "[eoka] daemon started (session={}, pid={}, mode={})",
        session_name,
        std::process::id(),
        if spec.is_live() { "connect" } else { "launch" }
    );
    eprintln!("[eoka] socket: {}", sock_path.display());

    eoka_server::engine::set_host_version(env!("CARGO_PKG_VERSION"));
    eoka_server::engine::blockers::set_surface(eoka_server::engine::blockers::Surface::Cli);
    let command_limit_ms: u64 = match &spec {
        LaunchSpec::Launch { proxy: Some(_), .. } => 90_000,
        _ => 30_000,
    };
    let mut handler = Engine::new(session_name, spec);
    handler.run_configs_with(eoka_runner::in_session());
    let mut last_activity = Instant::now();
    let mut waiters = tokio::task::JoinSet::new();

    let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
    let shutdown = shutdown_signal()?;
    tokio::spawn(async move {
        let name = shutdown.await;
        eprintln!("[eoka] received {name}");
        let _ = shutdown_tx.send(()).await;
    });

    let mut hello = handler.hello();
    hello.command_limit_ms = Some(command_limit_ms);
    let (accepted, mut incoming) = mpsc::channel(1);
    let board = frontdoor::Board::new(session_name, hello);
    let frontdoor = tokio::spawn(frontdoor::serve(
        listener,
        board.clone(),
        handler.operation_manager(),
        handler.download_manager(),
        accepted,
    ));

    let mut maintenance = tokio::time::interval(maintenance_period(timeout));
    maintenance.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            request = incoming.recv() => {
                let Some(frontdoor::Admitted { mut reader, mut writer, request: req, arguments: args, turn }) = request else { break };
                last_activity = Instant::now();
                if matches!(req, Request::Shutdown) {
                    let _ = handler.handle(Request::Close).await;
                    let resp = Response::ok_text("Daemon shutting down");
                    let _ = writer.send(&resp).await;
                    break;
                }

                if let Request::DownloadWait(args) = req {
                    let manager = handler.download_manager();
                    waiters.spawn(async move {
                        tokio::select! {
                            response = manager.wait(&args.id, args.timeout_ms) => {
                                let _ = writer.send(&Response::answered(response)).await;
                            },
                            () = frontdoor::hung_up(&mut reader) => {},
                        }
                    });
                    continue;
                }
                if let Request::HandoffWait(args) = req {
                    let live = handler.live();
                    waiters.spawn(async move {
                        tokio::select! {
                            response = live.wait(&args) => {
                                let response = response.and_then(eoka_protocol::Reply::json);
                                let _ = writer.send(&Response::answered(response)).await;
                            },
                            () = frontdoor::hung_up(&mut reader) => {},
                        }
                    });
                    continue;
                }
                let (caller_left, left) = tokio::sync::watch::channel(false);
                let watchdog = tokio::spawn(async move {
                    frontdoor::hung_up(&mut reader).await;
                    let _ = caller_left.send(true);
                });
                board.started(req.cmd(), &args);
                // SIGTERM/SIGINT must not wait out the command limit: the
                // command is dropped and the browser closed below.
                let resp = tokio::select! {
                    resp = eoka_server::engine::blockers::abandonable(
                        left,
                        handler.handle(req.clone()),
                    ) => resp,
                    _ = shutdown_rx.recv() => {
                        watchdog.abort();
                        eprintln!("[eoka] shutting down during `{}`", req.cmd());
                        let stopped = eoka_protocol::sidecar::ServerError::coded(
                            eoka_protocol::DetailCode::ShuttingDown,
                            "The daemon was asked to stop before this command finished; its effect is unknown",
                        );
                        let _ = writer.send(&Response::answered(Err(stopped))).await;
                        let _ = handler.handle(Request::Close).await;
                        break;
                    }
                };
                watchdog.abort();
                board.finished(handler.current_page());
                last_activity = Instant::now();
                if let Err(e) = writer.send(&Response::answered(resp)).await {
                    eprintln!("[eoka] caller left before `{}` answered: {}", req.cmd(), e);
                }
                drop(turn);
            }
            _ = maintenance.tick() => {
                last_activity = last_activity.max(board.last_request());
                if board.has_waiters() || !waiters.is_empty() || handler.download_manager().is_active() || handler.operation_manager().is_active() || handler.is_recording() || handler.live().is_busy() { last_activity = Instant::now(); }
                if last_activity.elapsed() > timeout && !handler.is_network_recording().await {
                    eprintln!("[eoka] idle timeout ({}s), shutting down", timeout.as_secs());
                    let _ = handler.handle(Request::Close).await;
                    break;
                }
            }
            _ = waiters.join_next(), if !waiters.is_empty() => { last_activity=Instant::now(); },
            _ = shutdown_rx.recv() => {
                let _ = handler.handle(Request::Close).await;
                break;
            }
        }
    }

    board.finished(None);
    frontdoor.abort();
    let _ = frontdoor.await;
    waiters.shutdown().await;
    drop(board);
    drop(handler);
    #[cfg(unix)]
    let _ = std::fs::remove_file(&sock_path);
    let _ = std::fs::remove_file(&pid_path);
    eprintln!("[eoka] daemon stopped");
    Ok(())
}

#[cfg(test)]
mod wire_tests {
    use eoka_protocol::wire;
    use serde_json::json;

    const ID: &str = "11111111-1111-4111-8111-111111111111";

    fn parsed(cmd: &str, params: serde_json::Value) -> eoka_protocol::Request {
        let frame = wire::request_frame(cmd, params);
        wire::incoming(frame)
            .ok()
            .unwrap()
            .request()
            .unwrap_or_else(|error| panic!("{cmd} is rejected: {}", error.message))
    }

    #[test]
    fn session_frames_reach_the_engine_unchanged() {
        let expect = json!({"kind": "url", "value": "/next", "contains": true});
        let actions = [
            (
                "click",
                json!({"operation_id": ID, "expect": expect, "target": "css:#save"}),
            ),
            (
                "fill",
                json!({"operation_id": ID, "target": "placeholder:Name", "text": "Ada", "input_mode": "sequential"}),
            ),
            (
                "key",
                json!({"operation_id": ID, "timeout_ms": 5000, "key": "Enter"}),
            ),
            ("back", json!({"expect": expect, "timeout_ms": 5000})),
            ("reload", json!(null)),
        ];
        for (command, arguments) in actions {
            let args = json!({"operation_id": ID, "command": command, "arguments": arguments});
            let request = parsed("action_command", args.clone());
            assert_eq!(request.cmd(), "action_command", "{command}");
            assert_eq!(request.args_json(), args, "{command}");
        }
        let direct = [
            (
                "open",
                json!({"url": "https://example.com/", "operation_id": ID}),
            ),
            (
                "agent_step",
                json!({"action": {"kind": "back"}, "operation_id": ID}),
            ),
            (
                "action_perform",
                json!({"operation_id": ID, "action": {"kind": "back"}, "options": {"timeout_ms": 900}}),
            ),
            ("snapshot", json!({"interactive": true})),
        ];
        for (cmd, params) in direct {
            let reached = parsed(cmd, params.clone()).args_json();
            for (field, value) in params.as_object().unwrap() {
                if !value.is_object() {
                    assert_eq!(&reached[field], value, "{cmd} {field}");
                }
            }
        }
        assert_eq!(
            parsed("action_perform", json!({"operation_id": ID, "action": {"kind": "back"}, "options": {"timeout_ms": 900}}))
                .args_json()["options"]["timeout_ms"],
            900
        );
        assert_eq!(parsed("text", json!(null)).cmd(), "text");
        assert_eq!(parsed("tab_new", json!({})).cmd(), "tab_new");
    }
}

#[cfg(test)]
fn headless_launch() -> LaunchSpec {
    LaunchSpec::Launch {
        headless: true,
        from_profile: None,
        clone_state_from: None,
        no_stealth: false,
        proxy: None,
        proxy_pool: Vec::new(),
        no_js: false,
        js_allow: Vec::new(),
        js_block: Vec::new(),
        persist: false,
        geo_align: false,
        auto_solve_cloudflare: false,
        sandbox: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maintenance_wakes_at_most_once_a_second() {
        assert_eq!(maintenance_period(idle_timeout()), Duration::from_secs(1));
        assert_eq!(
            maintenance_period(Duration::from_millis(50)),
            Duration::from_millis(25)
        );
        assert_eq!(
            maintenance_period(Duration::from_secs(2)),
            Duration::from_millis(500)
        );
    }

    #[tokio::test]
    async fn idle_timeout_shuts_daemon_down_with_no_clients() {
        let session_name = format!("eoka-idle-test-{}", std::process::id());
        let result = tokio::time::timeout(
            Duration::from_secs(15),
            run(&session_name, headless_launch(), Duration::from_millis(50)),
        )
        .await;

        assert!(
            result.is_ok(),
            "daemon did not shut itself down within 15s of being idle"
        );
        assert!(result.unwrap().is_ok(), "daemon run() returned an error");
        assert!(!session::socket_path(&session_name).exists());
        assert!(!session::pid_path(&session_name).exists());
    }
}
