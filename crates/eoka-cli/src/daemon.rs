mod frontdoor;
#[cfg(test)]
#[cfg(unix)]
mod idle_file_tests;
#[cfg(test)]
#[cfg(unix)]
mod rest_tests;

use std::collections::VecDeque;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use eoka_protocol::LaunchSpec;
use eoka_protocol::{Request, Response};
use eoka_sdk::session;
use eoka_server::engine::Engine;
use eoka_server::rest::Rest;

pub fn idle_timeout() -> Duration {
    let ms = std::env::var(eoka_protocol::env::IDLE_TIMEOUT)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(30 * 60 * 1000);
    Duration::from_millis(ms)
}

fn maintenance_period(idle_timeout: Duration) -> Duration {
    (idle_timeout / 4).clamp(Duration::from_millis(25), Duration::from_secs(1))
}

async fn stop(
    handler: &mut Engine,
    board: &frontdoor::Board,
    loading: &mut VecDeque<frontdoor::LoadingTab>,
    apart_calls: &mut tokio::task::JoinSet<()>,
) {
    frontdoor::stop_loading(loading).await;
    frontdoor::stop_apart(board, apart_calls).await;
    let _ = handler.handle(Request::Close).await;
}

pub async fn run(
    session_name: &str,
    spec: LaunchSpec,
    timeout: Duration,
    rest: Rest,
) -> anyhow::Result<()> {
    let session_lock = session::acquire_daemon_lock(session_name)?;
    session::remove_stale_sessions();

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
    let mut apart_calls = tokio::task::JoinSet::new();
    let mut loading = VecDeque::new();

    let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
    let shutdown = eoka_server::shutdown::signal()?;
    tokio::spawn(async move {
        let name = shutdown.await;
        eprintln!("[eoka] received {name}");
        let _ = shutdown_tx.send(()).await;
    });

    let mut hello = handler.hello();
    hello.command_limit_ms = Some(command_limit_ms);
    let (accepted, mut incoming) = mpsc::channel(1);
    let board = frontdoor::Board::new(session_name, hello, handler.connected_chrome(), rest);
    board.load_tabs_together(handler.loads_tabs_together().await);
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
                let Some(frontdoor::Admitted { mut reader, mut writer, request: req, arguments: args, turn, start }) = request else { break };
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
                let (pass, tab_load) = match start {
                    frontdoor::Start::Now(pass) => (Some(pass), None),
                    frontdoor::Start::TabLoad(queued) => (None, Some(queued)),
                    frontdoor::Start::Apart(queued) => {
                        if let Some(apart) = handler.begin_apart(&req, None) {
                            drop(turn);
                            apart_calls.spawn(frontdoor::answer_apart(board.clone(), reader, writer, queued, apart));
                            continue;
                        }
                        (Some(queued.ready().await), None)
                    }
                };
                let command = frontdoor::Command {
                    writer,
                    request: req,
                    arguments: args,
                    caller: frontdoor::watch_caller(reader),
                    pass,
                    turn,
                };
                if let Some(queued) = tab_load {
                    if frontdoor::begin_tab(&mut handler, &board, &mut loading, command, queued, &mut shutdown_rx).await.is_break() {
                        stop(&mut handler, &board, &mut loading, &mut apart_calls).await;
                        break;
                    }
                    continue;
                }
                if frontdoor::answer(&mut handler, &board, command, None, &mut shutdown_rx).await.is_break() {
                    stop(&mut handler, &board, &mut loading, &mut apart_calls).await;
                    break;
                }
                last_activity = Instant::now();
            }
            (command, loaded) = frontdoor::next_loaded(&mut loading) => {
                if frontdoor::answer(&mut handler, &board, command, loaded, &mut shutdown_rx).await.is_break() {
                    stop(&mut handler, &board, &mut loading, &mut apart_calls).await;
                    break;
                }
                last_activity = Instant::now();
            }
            () = board.rest.due() => {
                let pages = handler.pages_to_rest().await;
                board.rest.park(pages).await;
            }
            _ = maintenance.tick() => {
                last_activity = last_activity.max(board.last_request());
                if board.has_waiters() || !waiters.is_empty() || !apart_calls.is_empty() || !loading.is_empty() || handler.download_manager().is_active() || handler.operation_manager().is_active() || handler.is_recording() || handler.live().is_busy() { last_activity = Instant::now(); }
                if last_activity.elapsed() > timeout && !handler.is_network_recording().await {
                    eprintln!("[eoka] idle timeout ({}s), shutting down", timeout.as_secs());
                    let _ = handler.handle(Request::Close).await;
                    break;
                }
            }
            _ = waiters.join_next(), if !waiters.is_empty() => { last_activity=Instant::now(); },
            _ = apart_calls.join_next(), if !apart_calls.is_empty() => { last_activity=Instant::now(); },
            _ = shutdown_rx.recv() => {
                stop(&mut handler, &board, &mut loading, &mut apart_calls).await;
                break;
            }
        }
    }

    board.finished(None);
    frontdoor.abort();
    let _ = frontdoor.await;
    waiters.shutdown().await;
    apart_calls.shutdown().await;
    frontdoor::stop_loading(&mut loading).await;
    drop(board);
    drop(handler);
    #[cfg(unix)]
    let _ = std::fs::remove_file(&sock_path);
    let _ = std::fs::remove_file(&pid_path);
    eprintln!("[eoka] daemon stopped");
    session_lock.release(session_name);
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
            run(
                &session_name,
                LaunchSpec::launch(true),
                Duration::from_millis(50),
                Rest::default(),
            ),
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
