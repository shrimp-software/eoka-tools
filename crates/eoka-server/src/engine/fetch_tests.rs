use super::*;
use futures_util::{SinkExt, StreamExt};
use std::sync::{atomic::Ordering, Arc};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

fn request(cmd: &str, arguments: Value) -> Request {
    eoka_protocol::request_from_cmd(cmd, arguments).unwrap()
}

struct PausePeer {
    transport: Arc<eoka::cdp::Transport>,
    events: tokio::sync::mpsc::Sender<String>,
    seen: tokio::sync::mpsc::Receiver<Value>,
    resolutions: Arc<std::sync::Mutex<HashMap<String, usize>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for PausePeer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl PausePeer {
    async fn start(mode: &'static str) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (events, mut events_rx) = tokio::sync::mpsc::channel::<String>(128);
        let (seen_tx, seen) = tokio::sync::mpsc::channel(256);
        let resolutions = Arc::new(std::sync::Mutex::new(HashMap::new()));
        let consumed = resolutions.clone();
        let task = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
            let mut delayed = None;
            let mut held = Vec::new();
            loop {
                tokio::select! {
                    Some(request) = events_rx.recv() => {
                        ws.send(Message::Text(json!({"method":"Fetch.requestPaused","sessionId":"fixture-session","params":{"requestId":request,"request":{"url":format!("http://fixture.test/accepted/{request}"),"method":"GET","headers":{"X-Client-Data":"strip","Other":"keep"}}}}).to_string().into())).await.unwrap();
                    }
                    message = ws.next() => {
                        let Some(Ok(Message::Text(text))) = message else { break; };
                        let command: Value = serde_json::from_str(&text).unwrap();
                        let duplicate = if let Some(id) = command["params"]["requestId"].as_str() {
                            let mut consumed = consumed.lock().unwrap();
                            let count = consumed.entry(id.to_string()).or_insert(0);
                            *count += 1;
                            *count > 1
                        } else { false };
                        seen_tx.send(command.clone()).await.unwrap();
                        if duplicate {
                            ws.send(Message::Text(json!({"id":command["id"],"error":{"code":-32000,"message":"pause already consumed"}}).to_string().into())).await.unwrap();
                            continue;
                        }
                        if mode == "hold" {
                            if command["method"] == "Fixture.disconnect" { break; }
                            if command["method"] != "Fixture.release" {
                                held.push(command["id"].clone());
                                continue;
                            }
                            for id in held.drain(..).rev() {
                                ws.send(Message::Text(json!({"id":id,"result":{}}).to_string().into())).await.unwrap();
                            }
                        }
                        if command["params"]["requestId"] == "first" {
                            if mode == "drop" { continue; }
                            if mode == "late" { delayed = Some(command["id"].clone()); continue; }
                            if mode == "error" {
                                ws.send(Message::Text(json!({"id":command["id"], "error":{"code":-32000,"message":"resolution status unavailable"}}).to_string().into())).await.unwrap();
                                continue;
                            }
                        }
                        if command["method"] == "Fixture.stillConnected" {
                            if let Some(id) = delayed.take() {
                                ws.send(Message::Text(json!({"id":id,"result":{}}).to_string().into())).await.unwrap();
                            }
                        }
                        ws.send(Message::Text(json!({"id":command["id"],"result":{}}).to_string().into())).await.unwrap();
                    }
                }
            }
        });
        let transport = Arc::new(
            eoka::cdp::Transport::connect(
                &url,
                Duration::from_secs(30),
                eoka::cdp::CommandFilter::BlockDetectable,
            )
            .await
            .unwrap(),
        );
        Self {
            transport,
            events,
            seen,
            resolutions,
            task,
        }
    }

    async fn queue(
        &self,
        failures: &Arc<std::sync::atomic::AtomicU64>,
        intercept: SharedIntercept,
    ) -> FetchQueue {
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.transport
            .install_request_route(
                &eoka::SessionId::from("fixture-session"),
                sender,
                failures.clone(),
            )
            .unwrap();
        self.events.send("first".into()).await.unwrap();
        self.events.send("second".into()).await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            while receiver.len() != 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        FetchQueue {
            receiver,
            context: FetchContext {
                transport: self.transport.clone(),
                failures: failures.clone(),
                intercept,
            },
        }
    }

    async fn next(&mut self) -> Value {
        tokio::time::timeout(Duration::from_secs(2), self.seen.recv())
            .await
            .unwrap()
            .unwrap()
    }

    async fn assert_progress_without_duplicate_resolution(&mut self) {
        self.transport
            .remove_request_route(&eoka::SessionId::from("fixture-session"));
        self.events.send("future".into()).await.unwrap();
        self.transport
            .send::<_, Value>("Fixture.stillConnected", &json!({}))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            while !self.resolutions.lock().unwrap().contains_key("future") {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let counts = self.resolutions.lock().unwrap();
        for id in ["first", "second", "future"] {
            assert_eq!(counts.get(id), Some(&1), "{id}: {counts:?}");
        }
    }
}

fn intercept_at(respond: Option<std::path::PathBuf>) -> SharedIntercept {
    let mut state = InterceptState::new();
    state.add_rule("*/accepted/*".into(), None, respond, 200);
    state.shared()
}

#[tokio::test]
async fn ambiguous_resolution_is_not_replayed_and_queued_pauses_progress() {
    for respond in [true, false] {
        for (mode, cancel) in [
            ("drop", false),
            ("late", false),
            ("error", false),
            ("drop", true),
        ] {
            let files = tempfile::tempdir().unwrap();
            let path = files.path().join("response");
            std::fs::write(&path, b"fixture").unwrap();
            let mut peer = PausePeer::start(mode).await;
            let failures = Arc::new(std::sync::atomic::AtomicU64::new(0));
            let queue = peer
                .queue(&failures, intercept_at(respond.then_some(path)))
                .await;
            let (stop, settles) = tokio::sync::mpsc::unbounded_channel();
            let worker = tokio::spawn(run_fetch_worker(queue, settles));
            let first = peer.next().await;
            assert_eq!(first["params"]["requestId"], "first");
            assert_eq!(
                first["method"],
                if respond {
                    "Fetch.fulfillRequest"
                } else {
                    "Fetch.continueRequest"
                }
            );
            if cancel {
                worker.abort();
            } else {
                drop(stop);
            }
            let result = tokio::time::timeout(Duration::from_secs(4), worker)
                .await
                .unwrap();
            if cancel {
                assert!(result.err().unwrap().is_cancelled());
            } else {
                assert!(result.ok().unwrap().receiver.is_empty());
            }
            assert_ne!(failures.load(Ordering::Relaxed), 0);
            peer.assert_progress_without_duplicate_resolution().await;
        }
    }
}

#[tokio::test]
async fn cancellation_before_resolution_dispatch_hands_off_owned_and_queued_pauses() {
    let mut peer = PausePeer::start("normal").await;
    let failures = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("response");
    std::fs::write(&path, b"fixture").unwrap();
    let _permit = intercept_files::FILE_SLOT
        .clone()
        .acquire_owned()
        .await
        .unwrap();
    while tokio::time::timeout(
        Duration::from_millis(1),
        intercept_files::FILE_READ_STARTED.notified(),
    )
    .await
    .is_ok()
    {}
    let queue = peer.queue(&failures, intercept_at(Some(path))).await;
    let (_stop, settles) = tokio::sync::mpsc::unbounded_channel();
    let worker = tokio::spawn(run_fetch_worker(queue, settles));
    tokio::time::timeout(
        Duration::from_secs(2),
        intercept_files::FILE_READ_STARTED.notified(),
    )
    .await
    .unwrap();
    assert!(peer.resolutions.lock().unwrap().is_empty());
    worker.abort();
    assert!(worker.await.err().unwrap().is_cancelled());
    for _ in 0..2 {
        let command = peer.next().await;
        assert_eq!(command["method"], "Fetch.continueRequest");
        assert!(command["params"].get("headers").is_none());
    }
    assert_ne!(failures.load(Ordering::Relaxed), 0);
    peer.assert_progress_without_duplicate_resolution().await;
}

#[tokio::test]
async fn settling_the_worker_resolves_and_logs_every_pause_already_delivered() {
    let mut peer = PausePeer::start("normal").await;
    let failures = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut state = InterceptState::new();
    let worker = FetchWorker::spawn(FetchContext {
        transport: peer.transport.clone(),
        failures: failures.clone(),
        intercept: state.shared(),
    });
    peer.transport
        .install_request_route(
            &eoka::SessionId::from("fixture-session"),
            worker.sender.clone(),
            failures.clone(),
        )
        .unwrap();
    peer.events.send("first".into()).await.unwrap();
    assert_eq!(peer.next().await["params"]["requestId"], "first");
    state.add_rule("*/accepted/*".into(), None, None, 200);
    peer.events.send("second".into()).await.unwrap();
    assert_eq!(peer.next().await["params"]["requestId"], "second");
    assert!(worker.settler().settle().await);
    let logs = state.log();
    assert_eq!(
        logs.len(),
        1,
        "only the pause after the rule was added matches"
    );
    assert_eq!(logs[0].action, "continued");
    worker.stop().await;
    assert_eq!(failures.load(Ordering::Relaxed), 0);
    peer.assert_progress_without_duplicate_resolution().await;
}

struct HeldAnswers {
    peer: PausePeer,
    worker: FetchWorker,
    failures: Arc<std::sync::atomic::AtomicU64>,
    state: InterceptState,
}

impl HeldAnswers {
    async fn start(capture: Option<std::path::PathBuf>, respond: std::path::PathBuf) -> Self {
        let peer = PausePeer::start("hold").await;
        let failures = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let mut state = InterceptState::new();
        state.add_rule("*/accepted/*".into(), capture, Some(respond), 200);
        let worker = FetchWorker::spawn(FetchContext {
            transport: peer.transport.clone(),
            failures: failures.clone(),
            intercept: state.shared(),
        });
        peer.transport
            .install_request_route(
                &eoka::SessionId::from("fixture-session"),
                worker.sender.clone(),
                failures.clone(),
            )
            .unwrap();
        Self {
            peer,
            worker,
            failures,
            state,
        }
    }

    async fn pause(&self, count: usize) {
        for id in 0..count {
            self.peer.events.send(id.to_string()).await.unwrap();
        }
    }

    async fn expect_answers(&mut self, ids: std::ops::Range<usize>) {
        for id in ids {
            let command = self.peer.next().await;
            assert_eq!(command["method"], "Fetch.fulfillRequest");
            assert_eq!(command["params"]["requestId"], id.to_string());
        }
    }

    async fn expect_no_answer(&mut self) {
        assert!(
            tokio::time::timeout(Duration::from_millis(100), self.peer.seen.recv())
                .await
                .is_err()
        );
    }

    async fn release(&mut self) {
        self.peer
            .transport
            .send::<_, Value>("Fixture.release", &json!({}))
            .await
            .unwrap();
        assert_eq!(self.peer.next().await["method"], "Fixture.release");
    }

    fn logged(&self) -> Vec<(String, String)> {
        self.state
            .log()
            .into_iter()
            .map(|entry| (entry.url, entry.action))
            .collect()
    }
}

fn logged_in_arrival_order(count: usize, action: &str) -> Vec<(String, String)> {
    (0..count)
        .map(|id| {
            (
                format!("http://fixture.test/accepted/{id}"),
                action.to_string(),
            )
        })
        .collect()
}

#[tokio::test]
async fn unanswered_pauses_do_not_hold_up_others_and_keep_arrival_order() {
    let files = tempfile::tempdir().unwrap();
    let respond = files.path().join("mock.json");
    std::fs::write(&respond, b"{}").unwrap();
    let mut held = HeldAnswers::start(None, respond).await;
    held.pause(100).await;
    held.expect_answers(0..64).await;
    held.expect_no_answer().await;
    held.release().await;
    held.expect_answers(64..100).await;
    held.release().await;
    assert!(held.worker.settler().settle().await);
    assert_eq!(held.logged(), logged_in_arrival_order(100, "responded"));
    assert_eq!(held.failures.load(Ordering::Relaxed), 0);
    held.worker.stop().await;
}

#[tokio::test]
async fn a_capture_file_keeps_the_last_request_to_arrive() {
    let files = tempfile::tempdir().unwrap();
    let respond = files.path().join("mock.json");
    let capture = files.path().join("capture.json");
    std::fs::write(&respond, b"{}").unwrap();
    let mut held = HeldAnswers::start(Some(capture.clone()), respond).await;
    for id in 0..5 {
        held.peer.events.send(id.to_string()).await.unwrap();
        held.expect_answers(id..id + 1).await;
        held.release().await;
    }
    assert!(held.worker.settler().settle().await);
    let captured: Value = serde_json::from_slice(&std::fs::read(&capture).unwrap()).unwrap();
    assert_eq!(captured["url"], "http://fixture.test/accepted/4");
    assert_eq!(held.failures.load(Ordering::Relaxed), 0);
    held.worker.stop().await;
}

#[tokio::test]
async fn large_mocked_bodies_are_sent_a_bounded_number_of_bytes_at_a_time() {
    let files = tempfile::tempdir().unwrap();
    let respond = files.path().join("mock.bin");
    std::fs::write(&respond, vec![0; 200 * 1024]).unwrap();
    let mut held = HeldAnswers::start(None, respond.clone()).await;
    held.pause(4).await;
    held.expect_answers(0..2).await;
    held.expect_no_answer().await;
    std::fs::write(&respond, vec![0; 2 * 1024 * 1024]).unwrap();
    held.release().await;
    held.expect_answers(2..3).await;
    held.release().await;
    held.expect_answers(3..4).await;
    held.release().await;
    assert!(held.worker.settler().settle().await);
    assert_eq!(held.logged(), logged_in_arrival_order(4, "responded"));
    held.worker.stop().await;
}

#[tokio::test]
async fn stopping_with_many_pauses_unanswered_resolves_each_exactly_once() {
    let files = tempfile::tempdir().unwrap();
    let respond = files.path().join("mock.json");
    std::fs::write(&respond, b"{}").unwrap();
    let mut held = HeldAnswers::start(None, respond).await;
    held.pause(100).await;
    held.expect_answers(0..64).await;
    let HeldAnswers {
        mut peer, worker, ..
    } = held;
    peer.transport
        .remove_request_route(&eoka::SessionId::from("fixture-session"));
    let transport = peer.transport.clone();
    let ((), ()) = tokio::join!(worker.stop(), async {
        for id in 64..100 {
            assert_eq!(peer.next().await["params"]["requestId"], id.to_string());
        }
        transport
            .send::<_, Value>("Fixture.release", &json!({}))
            .await
            .unwrap();
    });
    let counts = peer.resolutions.lock().unwrap();
    assert_eq!(counts.len(), 100);
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
}

#[tokio::test]
async fn a_connection_dropped_with_fifty_pauses_unanswered_settles_at_once() {
    let files = tempfile::tempdir().unwrap();
    let respond = files.path().join("mock.json");
    std::fs::write(&respond, b"{}").unwrap();
    let mut held = HeldAnswers::start(None, respond).await;
    held.pause(50).await;
    held.expect_answers(0..50).await;
    assert!(held
        .peer
        .transport
        .send::<_, Value>("Fixture.disconnect", &json!({}))
        .await
        .is_err());
    assert!(held.worker.settler().settle().await);
    assert_eq!(
        held.logged(),
        logged_in_arrival_order(50, "response unconfirmed")
    );
    assert_eq!(held.failures.load(Ordering::Relaxed), 50);
    held.worker.stop().await;
}

#[tokio::test]
#[ignore = "local Chrome idle-entry integrity regression"]
async fn idle_file_failure_during_datadome_entry_cannot_become_a_clean_baseline() {
    let port_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = port_listener.local_addr().unwrap().port();
    drop(port_listener);
    let browser = eoka::Browser::launch_with(|config| {
        config.launch.extra_args.extend([
            format!("--remote-debugging-port={port}"),
            "--host-resolver-rules=MAP * 127.0.0.1".into(),
            "--no-proxy-server".into(),
        ]);
    })
    .await
    .unwrap();
    let fixture = eoka_solvers::datadome::fixture::Fixture::scenario("simple").await;
    let page = browser.new_page(&fixture.url).await.unwrap();
    let ws_url = eoka::cdp::discover_browser_ws("127.0.0.1", port).unwrap();
    let mut handler = Engine::new("entry-integrity", LaunchSpec::Connect { ws_url });
    assert!(
        handler
            .respond(request("tab_attach", json!({"tab_id":page.target_id()})))
            .await
            .ok
    );
    let files = tempfile::tempdir().unwrap();
    let removed = files.path().join("missing");
    std::fs::write(&removed, b"{}").unwrap();
    assert!(
        handler
            .respond(request(
                "intercept_add",
                json!({"url_pattern":"*/idle", "respond":removed})
            ))
            .await
            .ok
    );
    std::fs::remove_file(&removed).unwrap();
    let permit = intercept_files::FILE_SLOT
        .clone()
        .acquire_owned()
        .await
        .unwrap();
    while tokio::time::timeout(
        Duration::from_millis(1),
        intercept_files::FILE_READ_STARTED.notified(),
    )
    .await
    .is_ok()
    {}
    page.eval("fetch('/idle').then(()=>document.body.dataset.idle='done'); void 0")
        .no_await()
        .discard()
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(2),
        intercept_files::FILE_READ_STARTED.notified(),
    )
    .await
    .unwrap();
    assert_eq!(handler.fetch_dropped.load(Ordering::Relaxed), 0);
    let command = handler.respond(request("captcha_datadome", json!({"timeout_ms":20000})));
    let release = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        drop(permit);
    };
    let (result, ()) = tokio::join!(command, release);
    assert!(page
        .eval::<bool>(
            "document.body.dataset.restored==='true' && document.body.dataset.idle==='done'"
        )
        .no_await()
        .await
        .unwrap());
    assert_eq!(
        result.error_detail.as_ref().map(|e| e.code.as_str()),
        Some("datadome_cleanup_failed"),
        "{result:?}"
    );
    assert!(handler.respond(Request::Close).await.ok);
    browser.close().await.unwrap();
}

#[test]
fn a_command_is_small_enough_to_run_on_a_worker_thread_stack() {
    let mut engine = Engine::new("stack", LaunchSpec::Reuse);
    let command = engine.respond(Request::Info);
    assert!(std::mem::size_of_val(&command) < 16 * 1024);
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn rules_cover_the_first_load_of_every_page_opened_on_a_connected_chrome() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = [0u8; 2048];
            let _ = std::io::Read::read(&mut stream, &mut request);
            let _ = std::io::Write::write_all(
                &mut stream,
                b"HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: 39\r\nconnection: close\r\n\r\n<script src=/api/a></script><p>site</p>",
            );
        }
    });
    let port_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = port_listener.local_addr().unwrap().port();
    drop(port_listener);
    let browser = eoka::Browser::launch_with(|config| {
        config.launch.chrome_path = std::env::var_os("EOKA_TEST_CHROME_PATH").map(Into::into);
        config.launch.sandbox = false;
        config.launch.extra_args.extend([
            format!("--remote-debugging-port={port}"),
            "--no-proxy-server".into(),
        ]);
    })
    .await
    .unwrap();
    let ws_url = eoka::cdp::discover_browser_ws("127.0.0.1", port).unwrap();
    let mut engine = Engine::new("first-load", LaunchSpec::Connect { ws_url });
    let files = tempfile::tempdir().unwrap();
    let mocked = files.path().join("mocked.js");
    std::fs::write(&mocked, b"window.mocked = true").unwrap();
    for (command, arguments) in [
        ("open", json!({"url":"about:blank"})),
        (
            "intercept_add",
            json!({"url_pattern":"*/api/*", "respond":mocked}),
        ),
        ("open", json!({"url":format!("{origin}/one")})),
        ("tab_new", json!({"url":format!("{origin}/two")})),
        ("open", json!({"url":format!("{origin}/three")})),
    ] {
        let response = engine.respond(request(command, arguments)).await;
        assert!(response.ok, "{command}: {response:?}");
    }
    engine.settle_fetch_worker().await;
    let actions: Vec<String> = engine
        .intercept
        .log()
        .into_iter()
        .map(|entry| entry.action)
        .collect();
    assert_eq!(actions, ["responded"; 3]);
    assert!(engine.respond(Request::Close).await.ok);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn network_wait_sees_a_response_mocked_while_it_waits() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = [0u8; 2048];
            let _ = std::io::Read::read(&mut stream, &mut request);
            let _ = std::io::Write::write_all(
                &mut stream,
                b"HTTP/1.1 500 Internal Server Error\r\ncontent-type: text/html\r\ncontent-length: 4\r\nconnection: close\r\n\r\nreal",
            );
        }
    });
    let port_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = port_listener.local_addr().unwrap().port();
    drop(port_listener);
    let browser = eoka::Browser::launch_with(|config| {
        config.launch.chrome_path = std::env::var_os("EOKA_TEST_CHROME_PATH").map(Into::into);
        config.launch.sandbox = false;
        config.launch.extra_args.extend([
            format!("--remote-debugging-port={port}"),
            "--no-proxy-server".into(),
        ]);
    })
    .await
    .unwrap();
    let page = browser.new_page("about:blank").await.unwrap();
    let ws_url = eoka::cdp::discover_browser_ws("127.0.0.1", port).unwrap();
    let mut engine = Engine::new("mocked-wait", LaunchSpec::Connect { ws_url });
    for (command, arguments) in [
        ("tab_attach", json!({"tab_id":page.target_id()})),
        ("open", json!({"url":format!("{origin}/page")})),
        ("network_record_start", json!({})),
    ] {
        let response = engine.respond(request(command, arguments)).await;
        assert!(response.ok, "{command}: {response:?}");
    }
    let files = tempfile::tempdir().unwrap();
    let mocked = files.path().join("mocked.json");
    std::fs::write(&mocked, br#"{"mocked":true}"#).unwrap();
    let added = engine
        .respond(request(
            "intercept_add",
            json!({"url_pattern":"*/api/x*", "respond":mocked, "status":200}),
        ))
        .await;
    assert!(added.ok, "{added:?}");
    let scheduled = engine
        .respond(request(
            "exec",
            json!({"code":"setTimeout(() => fetch('/api/x'), 300); void 0"}),
        ))
        .await;
    assert!(scheduled.ok, "{scheduled:?}");
    let started = std::time::Instant::now();
    let waited = engine
        .respond(request(
            "network_wait",
            json!({"pattern":"*/api/x*", "status":200, "timeout":5000}),
        ))
        .await;
    assert!(waited.ok, "{waited:?} after {:?}", started.elapsed());
    let log = engine.respond(request("intercept_log", json!({}))).await;
    assert!(
        serde_json::to_string(&log.data)
            .unwrap()
            .contains("responded"),
        "{log:?}"
    );
    assert!(engine.respond(Request::Close).await.ok);
    browser.close().await.unwrap();
}
