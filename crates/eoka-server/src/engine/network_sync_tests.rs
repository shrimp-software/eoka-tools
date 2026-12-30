use super::*;
use futures_util::{SinkExt, StreamExt};
use std::io::{BufRead, Read, Write};
use std::sync::Mutex;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const BODY_BYTES: usize = 100_000;

#[derive(Clone, Copy)]
enum Fault {
    Reject,
    Ignore,
}

struct FaultyCommand {
    method: &'static str,
    session: String,
    fault: Fault,
}

#[derive(Clone, Default)]
struct Relay {
    sent: Arc<Mutex<Vec<(String, String)>>>,
    fault: Arc<Mutex<Option<FaultyCommand>>>,
    upload_events: Arc<Mutex<Vec<(String, usize)>>>,
}

impl Relay {
    async fn before(self, chrome: String) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut client = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut browser, _) = tokio_tungstenite::connect_async(chrome).await.unwrap();
            loop {
                tokio::select! {
                    Some(Ok(message)) = client.next() => {
                        match self.fault_for(&message) {
                            None => browser.send(message).await.unwrap(),
                            Some((_, Fault::Ignore)) => {}
                            Some((id, Fault::Reject)) => {
                                let reply = json!({"id":id,"error":{"code":-32000,"message":"refused"}});
                                client.send(Message::Text(reply.to_string().into())).await.unwrap();
                            }
                        }
                    }
                    Some(Ok(message)) = browser.next() => {
                        self.note_upload(&message);
                        if client.send(message).await.is_err() { break; }
                    }
                    else => break,
                }
            }
        });
        url
    }

    fn note_upload(&self, message: &Message) {
        let Ok(text) = message.to_text() else { return };
        let Ok(event) = serde_json::from_str::<Value>(text) else {
            return;
        };
        if event["method"] == "Network.requestWillBeSent"
            && event["params"]["request"]["method"] == "POST"
        {
            let session = event["sessionId"].as_str().unwrap().to_owned();
            crate::sync::lock(&self.upload_events).push((session, text.len()));
        }
    }

    fn upload_event_bytes(&self, page: &eoka::Page) -> usize {
        let session = page.session().session_id().to_string();
        std::mem::take(&mut *crate::sync::lock(&self.upload_events))
            .into_iter()
            .filter(|(recipient, _)| *recipient == session)
            .map(|(_, bytes)| bytes)
            .sum()
    }

    fn fault_for(&self, message: &Message) -> Option<(Value, Fault)> {
        let command: Value = serde_json::from_str(message.to_text().ok()?).ok()?;
        let method = command["method"].as_str()?;
        let session = command["sessionId"].as_str()?;
        if command["params"]["maxPostDataSize"] != 0 && command["params"]["maxTotalBufferSize"] != 0
        {
            crate::sync::lock(&self.sent).push((session.into(), method.into()));
        }
        let mut fault = crate::sync::lock(&self.fault);
        fault
            .take_if(|faulty| faulty.method == method && faulty.session == session)
            .map(|faulty| (command["id"].clone(), faulty.fault))
    }
}

fn site() -> u16 {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in server.incoming().flatten() {
            std::thread::spawn(move || {
                let mut reader = std::io::BufReader::new(&stream);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) < 3 {
                        break;
                    }
                    let line = line.to_ascii_lowercase();
                    if let Some(value) = line.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                let _ = reader.read_exact(&mut vec![0; length]);
                let page = "<button onclick=\"this.textContent='clicked'\">Go</button>";
                let _ = write!(
                    &stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{page}",
                    page.len()
                );
            });
        }
    });
    port
}

struct Fixture {
    browser: eoka::Browser,
    engine: Engine,
    relay: Relay,
    port: u16,
    tabs: Vec<String>,
    posts: usize,
}

impl Fixture {
    async fn open(tabs: usize) -> Self {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let debugging = free.local_addr().unwrap().port();
        drop(free);
        let browser = eoka::Browser::launch_with(|config| {
            config.launch.chrome_path = std::env::var_os("EOKA_TEST_CHROME_PATH").map(Into::into);
            config.launch.sandbox = false;
            config.launch.extra_args.extend([
                format!("--remote-debugging-port={debugging}"),
                "--no-proxy-server".into(),
                "--site-per-process".into(),
            ]);
        })
        .await
        .unwrap();
        let chrome = eoka::cdp::discover_browser_ws("127.0.0.1", debugging).unwrap();
        let relay = Relay::default();
        let ws_url = relay.clone().before(chrome).await;
        let mut fixture = Self {
            browser,
            engine: Engine::new("tab-sync", LaunchSpec::Connect { ws_url }),
            relay,
            port: site(),
            tabs: Vec::new(),
            posts: 0,
        };
        for _ in 0..tabs {
            fixture.new_tab().await;
        }
        fixture
    }

    async fn new_tab(&mut self) {
        let url = self.url("127.0.0.1", "page");
        let request = eoka_protocol::request_from_cmd("tab_new", json!({ "url": url })).unwrap();
        self.engine.answer_as(None, request).await.unwrap();
        self.remember_current_tab();
    }

    fn remember_current_tab(&mut self) {
        let tab = self.engine.require_tab().unwrap();
        self.tabs.push(tab.page.target_id().to_string());
    }

    fn page(&self, tab: usize) -> eoka::Page {
        let state = self.engine.state.as_ref().unwrap();
        state.tabs.page(&self.tabs[tab]).unwrap()
    }

    fn took(&self) -> (usize, usize) {
        let sessions: Vec<String> = (0..self.tabs.len())
            .map(|tab| self.page(tab).session().session_id().to_string())
            .collect();
        let mut sent = std::mem::take(&mut *crate::sync::lock(&self.relay.sent));
        sent.retain(|(session, _)| sessions.contains(session));
        let count = |method| sent.iter().filter(|(_, sent)| sent == method).count();
        (count("Network.enable"), count("Fetch.enable"))
    }

    fn url(&self, host: &str, path: &str) -> String {
        format!("http://{host}:{}/{path}", self.port)
    }

    async fn on(&mut self, tab: usize, cmd: &str, arguments: Value) -> Answer {
        let request = eoka_protocol::request_from_cmd(cmd, arguments).unwrap();
        self.engine.handle_on(&self.tabs[tab], request, None).await
    }

    async fn visit_every_tab(&mut self) {
        for tab in (0..self.tabs.len()).chain(0..self.tabs.len()) {
            let visited = self.on(tab, "info", json!({})).await;
            assert!(visited.is_ok(), "tab {tab}: {visited:?}");
        }
    }

    async fn post(&mut self, tab: usize) -> Value {
        self.posts += 1;
        let path = format!("post/{}", self.posts);
        let code = format!(
            "fetch('/{path}', {{method:'POST', body:'b'.repeat({BODY_BYTES})}}).then(r => r.text())"
        );
        self.on(tab, "exec", json!({ "code": code })).await.unwrap();
        self.engine
            .network
            .as_ref()
            .unwrap()
            .wait(
                Some(&format!("*/{path}")),
                None,
                Some(200),
                None,
                true,
                5000,
            )
            .await
            .map(|found| serde_json::to_value(found.entry).unwrap()["request_body"].clone())
            .unwrap_or_default()
    }

    async fn assert_each_tab_is_covered(&mut self, after: &str) {
        self.visit_every_tab().await;
        let intercepted = self.engine.intercept.log().len();
        for tab in 0..self.tabs.len() {
            assert_eq!(
                self.post(tab).await["bytes"],
                BODY_BYTES,
                "tab {tab} after {after}"
            );
        }
        assert!(self.engine.settle_fetch_worker().await);
        assert_eq!(
            self.engine.intercept.log().len() - intercepted,
            self.tabs.len(),
            "every request is intercepted after {after}"
        );
    }

    async fn close(mut self) {
        self.engine.release().await;
        self.browser.close().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn tabs_are_configured_once_until_their_settings_change() {
    let mut fixture = Fixture::open(4).await;
    fixture.took();
    let start = |bytes: usize| json!({ "max_body_bytes": bytes });
    fixture
        .on(0, "network_record_start", start(200_000))
        .await
        .unwrap();
    let rule = json!({"url_pattern": "*/post/*"});
    fixture.on(0, "intercept_add", rule).await.unwrap();
    assert_eq!(fixture.took(), (4, 4));
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (0, 0), "nothing changed");

    fixture.new_tab().await;
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (1, 1), "only the new tab");

    let rule = json!({"url_pattern": "*/other/*"});
    fixture.on(1, "intercept_add", rule).await.unwrap();
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (0, 5), "a rule was added");

    fixture
        .on(2, "network_record_start", start(300_000))
        .await
        .unwrap();
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (5, 0), "another body limit");

    fixture
        .on(3, "network_record_stop", json!({}))
        .await
        .unwrap();
    assert_eq!(fixture.took(), (5, 0), "stopped");
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (0, 0), "still stopped");
    fixture
        .on(3, "network_record_start", start(300_000))
        .await
        .unwrap();
    assert_eq!(fixture.took(), (5, 0), "started again");

    let removed = json!({"id": "all"});
    fixture.on(0, "intercept_remove", removed).await.unwrap();
    let rule = json!({"url_pattern": "*/post/*"});
    fixture.on(0, "intercept_add", rule).await.unwrap();
    assert_eq!(fixture.took(), (0, 5), "rules removed and added");

    let headers = json!({"headers_json": "{\"x-a\":\"1\"}"});
    fixture.on(4, "headers", headers).await.unwrap();
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (2, 0), "headers and the repair");
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn every_tab_keeps_recording_whole_bodies_and_intercepting() {
    let mut fixture = Fixture::open(3).await;
    fixture
        .on(0, "network_record_start", json!({}))
        .await
        .unwrap();
    let rule = json!({"url_pattern": "*/post/*"});
    fixture.on(0, "intercept_add", rule).await.unwrap();
    fixture.assert_each_tab_is_covered("the start").await;

    let headers = json!({"headers_json": "{\"x-a\":\"1\"}"});
    fixture.on(1, "headers", headers).await.unwrap();
    fixture.assert_each_tab_is_covered("headers").await;

    let url = fixture.url("127.0.0.1", "again");
    let open = json!({"url": url, "headers": {"x-b": "2"}});
    fixture.on(2, "open", open).await.unwrap();
    fixture.remember_current_tab();
    assert_eq!(fixture.tabs.len(), 4);
    fixture
        .assert_each_tab_is_covered("an open with headers")
        .await;

    let click = json!({
        "target": "css:button",
        "expect": {"kind": "text", "target": {"query": {"kind": "css", "selector": "button"}}, "value": "clicked"},
    });
    fixture.on(1, "click", click).await.unwrap();
    fixture.assert_each_tab_is_covered("a click").await;

    let url = fixture.url("localhost", "elsewhere");
    fixture.page(0).goto(url).await.unwrap();
    fixture.assert_each_tab_is_covered("another site").await;

    let frame = fixture.url("127.0.0.1", "frame");
    let code = format!(
        "new Promise(done => {{ const f = document.createElement('iframe'); f.onload = done; f.src = '{frame}'; document.body.append(f) }})"
    );
    fixture
        .on(0, "exec", json!({ "code": code }))
        .await
        .unwrap();
    fixture
        .assert_each_tab_is_covered("a cross-site frame")
        .await;

    let _ = fixture
        .page(2)
        .session()
        .send::<_, Value>("Page.navigate", &json!({"url": "chrome://kill"}))
        .await;
    assert!(fixture.on(2, "info", json!({})).await.is_err());
    fixture.on(0, "info", json!({})).await.unwrap();
    let url = fixture.url("127.0.0.1", "recovered");
    fixture.page(2).goto(url).await.unwrap();
    fixture.assert_each_tab_is_covered("a crash").await;
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_setup_that_failed_or_was_cancelled_is_repeated() {
    let mut fixture = Fixture::open(3).await;
    fixture
        .on(0, "network_record_start", json!({}))
        .await
        .unwrap();
    let rule = json!({"url_pattern": "*/post/*"});
    fixture.on(0, "intercept_add", rule).await.unwrap();
    for method in ["Network.enable", "Fetch.enable"] {
        for tab in [0, 2] {
            for fault in [Fault::Reject, Fault::Ignore] {
                let session = fixture.page(tab).session().session_id().to_string();
                *crate::sync::lock(&fixture.relay.fault) = Some(FaultyCommand {
                    method,
                    session,
                    fault,
                });
                let change = if method == "Network.enable" {
                    fixture.on(0, "network_record_start", json!({}))
                } else {
                    fixture.on(0, "intercept_add", json!({"url_pattern": "*/other/*"}))
                };
                let _ = tokio::time::timeout(Duration::from_millis(500), change).await;
                assert!(crate::sync::lock(&fixture.relay.fault).is_none());
                fixture
                    .assert_each_tab_is_covered(&format!("{method} went wrong on tab {tab}"))
                    .await;
            }
        }
    }
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn chrome_sends_back_only_the_uploads_that_recording_keeps() {
    const EVENT_WITHOUT_BODY: usize = 10_000;
    let mut fixture = Fixture::open(2).await;
    for (settings, kept) in [
        (json!({"no_bodies": true}), Err("disabled")),
        (
            json!({"max_body_bytes": 0}),
            Err("too large, or sent from a Blob or file"),
        ),
        (
            json!({"max_body_bytes": BODY_BYTES - 1}),
            Err("too large, or sent from a Blob or file"),
        ),
        (json!({"max_body_bytes": BODY_BYTES}), Ok(BODY_BYTES)),
    ] {
        fixture
            .on(0, "network_record_start", settings.clone())
            .await
            .unwrap();
        for tab in [0, 1] {
            let body = fixture.post(tab).await;
            let sent = fixture.relay.upload_event_bytes(&fixture.page(tab));
            match kept {
                Ok(bytes) => {
                    assert_eq!(body["bytes"], bytes, "{settings}");
                    assert!(sent > bytes, "{settings}: {sent}");
                }
                Err(reason) => {
                    assert_eq!(body["omitted"], reason, "{settings}");
                    assert!(
                        (1..EVENT_WITHOUT_BODY).contains(&sent),
                        "{settings}: {sent}"
                    );
                }
            }
        }
    }

    fixture
        .on(0, "network_record_stop", json!({}))
        .await
        .unwrap();
    for tab in [0, 1] {
        fixture
            .on(tab, "exec", json!({"code": format!("fetch('/post/after', {{method:'POST', body:'b'.repeat({BODY_BYTES})}}).then(r => r.text())")}))
            .await
            .unwrap();
        let sent = fixture.relay.upload_event_bytes(&fixture.page(tab));
        assert!(
            (1..EVENT_WITHOUT_BODY).contains(&sent),
            "after the recording: {sent}"
        );
    }
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn stopping_keeps_response_bodies_and_long_scripts_are_not_fetched() {
    let mut fixture = Fixture::open(1).await;
    let script = |path: &str| json!({"code": format!("new Promise(done => {{ const s = document.createElement('script'); s.onload = done; s.src = '/{path}'; document.head.append(s) }})")});
    let start = json!({"max_body_bytes": 10, "patterns": ["*/long"]});
    fixture.on(0, "network_record_start", start).await.unwrap();
    fixture.on(0, "exec", script("long")).await.unwrap();
    let recorder = fixture.engine.network.clone().unwrap();
    recorder.settle(5000).await;
    assert!(!crate::sync::lock(&fixture.relay.sent)
        .iter()
        .any(|(_, method)| method == "Network.getResponseBody"));
    let shown = serde_json::to_value(recorder.show(1, true, None).await).unwrap();
    assert_eq!(shown["entry"]["response"]["body"]["omitted"], "too large");

    let start = json!({"clear": true, "patterns": ["*/kept"]});
    fixture.on(0, "network_record_start", start).await.unwrap();
    fixture
        .on(
            0,
            "exec",
            json!({"code": "fetch('/kept').then(r => r.text())"}),
        )
        .await
        .unwrap();
    fixture
        .on(0, "network_record_stop", json!({}))
        .await
        .unwrap();
    recorder.settle(5000).await;
    let shown = serde_json::to_value(recorder.show(1, true, None).await).unwrap();
    assert!(shown["entry"]["response"]["body"]["text"]
        .as_str()
        .unwrap()
        .starts_with("<button"));
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_stopped_recording_leaves_no_bodies_in_chrome() {
    let mut fixture = Fixture::open(1).await;
    let session = fixture.page(0).session().clone();
    let mut kept = Vec::new();
    for again in [false, true] {
        fixture
            .on(0, "network_record_start", json!({"clear": true}))
            .await
            .unwrap();
        let recorder = fixture.engine.network.clone().unwrap();
        fixture
            .on(
                0,
                "exec",
                json!({"code": "fetch('/kept').then(r => r.text())"}),
            )
            .await
            .unwrap();
        assert!(fixture.wait_for("*/kept").await);
        recorder.settle(5000).await;
        let shown = serde_json::to_value(recorder.show(1, true, None).await).unwrap();
        assert!(shown["entry"]["response"]["body"]["text"].is_string());
        let request = json!({"requestId": shown["entry"]["request_id"]});
        let body = session
            .send::<_, Value>("Network.getResponseBody", &request)
            .await;
        assert!(body.is_ok(), "recording, again: {again}");
        kept.push(request);
        if !again {
            fixture
                .on(0, "network_record_stop", json!({}))
                .await
                .unwrap();
        }
    }
    fixture
        .on(0, "network_record_stop", json!({}))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        for request in &kept {
            while session
                .send::<_, Value>("Network.getResponseBody", request)
                .await
                .is_ok()
            {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    })
    .await
    .unwrap();
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_rule_that_answers_with_a_missing_file_is_refused() {
    let mut fixture = Fixture::open(1).await;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mock.json");
    let rule = json!({"url_pattern": "*/post/*", "respond": path});
    let refused = fixture.on(0, "intercept_add", rule.clone()).await;
    let error = refused.unwrap_err().to_string();
    assert!(error.contains("mock.json: it does not exist"), "{error}");
    assert!(fixture.engine.intercept.is_empty());
    std::fs::write(&path, b"{}").unwrap();
    fixture.on(0, "intercept_add", rule).await.unwrap();
    fixture.close().await;
}

impl Fixture {
    async fn show_alert(&mut self, tab: usize) {
        let code = "setInterval(() => fetch('/alive'), 100); setTimeout(() => alert('stuck'), 0)";
        self.on(tab, "exec", json!({ "code": code })).await.unwrap();
        let page = self.page(tab);
        tokio::time::timeout(Duration::from_secs(30), async {
            while blockers::current(&page).is_none() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the alert opened");
    }

    async fn record(&mut self, tab: usize, bytes: usize) {
        self.on(
            tab,
            "network_record_start",
            json!({ "max_body_bytes": bytes }),
        )
        .await
        .unwrap();
    }

    async fn wait_for(&self, pattern: &str) -> bool {
        let recorder = self.engine.network.as_ref().unwrap();
        recorder
            .wait(Some(pattern), None, None, None, true, 10_000)
            .await
            .is_some()
    }

    fn setups_sent_to(&self, page: &eoka::Page) -> usize {
        let session = page.session().session_id().to_string();
        crate::sync::lock(&self.relay.sent)
            .iter()
            .filter(|(recipient, method)| *recipient == session && method == "Network.enable")
            .count()
    }
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_tab_showing_an_alert_is_set_up_once_and_recorded_when_it_answers() {
    let mut fixture = Fixture::open(3).await;
    fixture.show_alert(0).await;
    let stuck = fixture.page(0);
    fixture.took();
    fixture.record(1, 200_000).await;
    for tab in [2, 1, 2, 1, 2] {
        assert_eq!(fixture.post(tab).await["bytes"], BODY_BYTES, "tab {tab}");
    }
    assert!(
        fixture.setups_sent_to(&stuck) <= 2,
        "not once per change of tab"
    );
    stuck
        .session()
        .send::<_, Value>("Page.handleJavaScriptDialog", &json!({ "accept": true }))
        .await
        .unwrap();
    assert!(fixture.wait_for("*/alive").await, "its requests are kept");
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn the_last_settings_win_on_a_tab_that_answers_late() {
    let mut fixture = Fixture::open(2).await;
    fixture.show_alert(0).await;
    let stuck = fixture.page(0);
    fixture.took();
    fixture.record(1, 10).await;
    fixture.record(1, 200_000).await;
    assert_eq!(fixture.setups_sent_to(&stuck), 2);
    fixture.on(0, "dialog_dismiss", json!({})).await.unwrap();
    assert_eq!(fixture.post(0).await["bytes"], BODY_BYTES);

    fixture.show_alert(0).await;
    fixture.record(1, 200_000).await;
    fixture
        .on(1, "network_record_stop", json!({}))
        .await
        .unwrap();
    fixture.on(0, "dialog_dismiss", json!({})).await.unwrap();
    fixture.relay.upload_event_bytes(&stuck);
    let code = format!(
        "fetch('/post/after', {{method:'POST', body:'b'.repeat({BODY_BYTES})}}).then(r => r.text())"
    );
    fixture
        .on(0, "exec", json!({ "code": code }))
        .await
        .unwrap();
    let sent = fixture.relay.upload_event_bytes(&stuck);
    assert!(
        (1..10_000).contains(&sent),
        "after the recording stopped: {sent}"
    );
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_call_waits_until_its_own_tab_is_recorded() {
    let mut fixture = Fixture::open(3).await;
    let busy = "setTimeout(() => { const end = Date.now() + 3000; while (Date.now() < end); }, 0)";
    fixture
        .on(0, "exec", json!({ "code": busy }))
        .await
        .unwrap();
    fixture.record(1, 200_000).await;
    assert_eq!(fixture.post(0).await["bytes"], BODY_BYTES);
    fixture.took();
    fixture.visit_every_tab().await;
    assert_eq!(fixture.took(), (0, 0), "every tab is confirmed");
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_read_that_skips_the_engine_still_lands_after_the_recording_setup() {
    let mut fixture = Fixture::open(2).await;
    let busy = "setTimeout(() => { const end = Date.now() + 3000; while (Date.now() < end); }, 0)";
    fixture
        .on(0, "exec", json!({ "code": busy }))
        .await
        .unwrap();
    fixture.record(1, 200_000).await;
    let read = format!(
        "fetch('/post/read', {{method:'POST', body:'b'.repeat({BODY_BYTES})}}).then(r => r.text())"
    );
    fixture.page(0).eval::<String>(&read).await.unwrap();
    let recorder = fixture.engine.network.as_ref().unwrap();
    let found = recorder
        .wait(Some("*/post/read"), None, Some(200), None, true, 5000)
        .await
        .unwrap();
    let entry = serde_json::to_value(found.entry).unwrap();
    assert_eq!(entry["request_body"]["bytes"], BODY_BYTES);
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn closing_a_tab_before_it_answers_leaves_the_others_recorded() {
    let mut fixture = Fixture::open(3).await;
    fixture.show_alert(0).await;
    fixture.record(1, 200_000).await;
    let closed = json!({ "tab_id": fixture.tabs[0] });
    fixture.on(1, "tab_close", closed).await.unwrap();
    fixture.tabs.remove(0);
    fixture.took();
    for tab in [1, 0, 1] {
        assert_eq!(fixture.post(tab).await["bytes"], BODY_BYTES, "tab {tab}");
    }
    assert_eq!(fixture.took(), (0, 0));
    fixture.close().await;
}

impl Fixture {
    async fn api_page(&self, page: &str) -> Option<String> {
        let spec = serde_json::from_value(json!({
            "name": "shop", "site": page, "page": page, "endpoints": {},
        }))
        .unwrap();
        let client = self.engine.api_client().unwrap();
        client
            .open_page(&spec)
            .await
            .map(|page| page.target_id().to_string())
    }
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn an_api_call_finds_its_tab_beside_tabs_showing_an_alert() {
    let mut fixture = Fixture::open(4).await;
    let shop = fixture.url("localhost", "shop");
    fixture.page(3).goto(&shop).await.unwrap();
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let unreachable = format!("http://{}/shop", closed.local_addr().unwrap());
    drop(closed);
    let _ = fixture.page(2).goto(&unreachable).await;
    let listed = fixture.engine.state.as_ref().unwrap().list_tabs().await;
    assert!(listed.unwrap().iter().any(|tab| tab.url == unreachable));
    for tab in [0, 1] {
        fixture.show_alert(tab).await;
    }

    let before_a_stuck_tab_is_given_up = Duration::from_secs(9);
    let found = tokio::time::timeout(before_a_stuck_tab_is_given_up, async {
        (
            fixture.api_page(&shop).await,
            fixture.api_page(&unreachable).await,
            fixture.api_page("http://nowhere.invalid/shop").await,
        )
    })
    .await
    .expect("tabs showing an alert were waited for");
    assert_eq!(found, (Some(fixture.tabs[3].clone()), None, None));
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn removing_every_rule_asks_all_tabs_at_once_and_survives_being_cancelled() {
    let mut fixture = Fixture::open(3).await;
    fixture
        .on(0, "network_record_start", json!({}))
        .await
        .unwrap();
    let rule = || json!({"url_pattern": "*/post/*"});
    fixture.on(0, "intercept_add", rule()).await.unwrap();
    let session = fixture.page(1).session().session_id().to_string();
    *crate::sync::lock(&fixture.relay.fault) = Some(FaultyCommand {
        method: "Fetch.disable",
        session,
        fault: Fault::Ignore,
    });
    let removal = fixture.on(0, "intercept_remove", json!({"id": "all"}));
    assert!(tokio::time::timeout(Duration::from_secs(5), removal)
        .await
        .is_err());
    let disabled = crate::sync::lock(&fixture.relay.sent)
        .iter()
        .filter(|(_, method)| method == "Fetch.disable")
        .count();
    assert_eq!(disabled, 3, "one unanswered tab does not hold the others");

    fixture.on(0, "intercept_add", rule()).await.unwrap();
    fixture
        .assert_each_tab_is_covered("a cancelled removal")
        .await;
    let removed = json!({"id": "all"});
    fixture.on(0, "intercept_remove", removed).await.unwrap();
    assert!(fixture.engine.fetch_sessions.is_empty());
    let intercepted = fixture.engine.intercept.log().len();
    fixture.post(1).await;
    assert_eq!(fixture.engine.intercept.log().len(), intercepted);
    fixture.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn closing_a_tab_moves_to_one_without_an_alert() {
    let mut fixture = Fixture::open(5).await;
    fixture.record(4, 200_000).await;
    for tab in 0..3 {
        fixture.show_alert(tab).await;
    }
    let closed = json!({ "tab_id": fixture.tabs[4] });
    fixture.on(4, "tab_close", closed).await.unwrap();
    let landed = fixture.engine.current_page().unwrap();
    assert_eq!(landed.target_id().as_str(), fixture.tabs[3]);
    fixture.close().await;
}
