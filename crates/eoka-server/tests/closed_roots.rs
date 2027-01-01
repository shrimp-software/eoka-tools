#![expect(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka_protocol::launch_spec::LaunchSpec;
use eoka_protocol::{
    AgentObservation, AgentObserveArgs, AttributeArgs, ExtractArgs, ReadArgs, Request, SelectorArgs,
};
use eoka_server::agent::AgentSession;
use eoka_server::engine::Engine;
use eoka_server::eoka::{Browser, Mode, Page};
use eoka_server::extract::{extract, read};
use eoka_server::operations::OperationManager;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio_tungstenite::tungstenite::Message;

const REPLY_DELAY: Duration = Duration::from_millis(100);
const LOOKUPS: [&str; 2] = ["DOM.resolveNode", "DOM.getFrameOwner"];

const ADD_ROOTS: &str = "function addRoots(document, label, count) {
    for (let i = 0; i < count; i++) {
        const host = document.createElement('x-host');
        host.style.display = 'block';
        host.attachShadow({mode: 'closed'}).innerHTML = `<p>${label} text ${i}</p><button>${label} button ${i}</button>`;
        document.body.append(host);
    }
}
if (!customElements.get('x-host')) customElements.define('x-host', class extends HTMLElement {});";

#[derive(Default)]
struct Traffic {
    sent: HashMap<String, usize>,
    in_flight: HashSet<u64>,
    most_in_flight: usize,
    waits: usize,
    depths: HashMap<u64, usize>,
    answered: usize,
    round_trips: usize,
}

impl Traffic {
    fn command(&mut self, message: &Value) {
        let method = message["method"].as_str().unwrap();
        *self.sent.entry(method.to_owned()).or_default() += 1;
        if method != "Runtime.releaseObjectGroup" {
            self.round_trips = self.round_trips.max(self.answered + 1);
        }
        self.depths
            .insert(message["id"].as_u64().unwrap(), self.answered + 1);
        if LOOKUPS.contains(&method) {
            if self.in_flight.is_empty() {
                self.waits += 1;
            }
            self.in_flight.insert(message["id"].as_u64().unwrap());
            self.most_in_flight = self.most_in_flight.max(self.in_flight.len());
        }
    }

    fn reply(&mut self, message: &Value) {
        if let Some(id) = message["id"].as_u64() {
            self.in_flight.remove(&id);
            let depth = self.depths.remove(&id).unwrap_or_default();
            self.answered = self.answered.max(depth);
        }
    }

    fn sent(&self, method: &str) -> usize {
        self.sent.get(method).copied().unwrap_or_default()
    }
}

struct Remote {
    _chrome: Browser,
    browser: Browser,
    page: Page,
    traffic: Arc<Mutex<Traffic>>,
}

impl Remote {
    async fn start(setup: &str) -> Self {
        let chrome = Browser::launch_with(|config| config.mode = Mode::Plain)
            .await
            .unwrap();
        let traffic = Arc::new(Mutex::new(Traffic::default()));
        let relay = relay(chrome.endpoint().unwrap().to_owned(), traffic.clone()).await;
        let browser = Browser::connect(relay).await.unwrap();
        let page = browser.new_blank_page().await.unwrap();
        page.eval(&format!("{ADD_ROOTS}\n{setup}"))
            .discard()
            .await
            .unwrap();
        Self {
            _chrome: chrome,
            browser,
            page,
            traffic,
        }
    }

    async fn view(&self, agent: &AgentSession) -> anyhow::Result<AgentObservation> {
        agent
            .observe(&self.browser, &self.page, AgentObserveArgs::default())
            .await
    }

    fn take_traffic(&self) -> Traffic {
        std::mem::take(&mut *self.traffic.lock().unwrap())
    }
}

async fn relay(upstream: String, traffic: Arc<Mutex<Traffic>>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let client = tokio_tungstenite::accept_async(socket).await.unwrap();
        let (chrome, _) = tokio_tungstenite::connect_async(upstream).await.unwrap();
        let (mut to_client, mut from_client) = client.split();
        let (mut to_chrome, mut from_chrome) = chrome.split();
        let commands = traffic.clone();
        tokio::spawn(async move {
            while let Some(Ok(message)) = from_client.next().await {
                if let Message::Text(text) = &message {
                    let command = serde_json::from_str(text).unwrap();
                    commands.lock().unwrap().command(&command);
                }
                if to_chrome.send(message).await.is_err() {
                    break;
                }
            }
        });
        let (delayed, mut due) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(Ok(message)) = from_chrome.next().await {
                let at = tokio::time::Instant::now() + REPLY_DELAY;
                if delayed.send((at, message)).is_err() {
                    break;
                }
            }
        });
        while let Some((at, message)) = due.recv().await {
            tokio::time::sleep_until(at).await;
            if let Message::Text(text) = &message {
                let reply = serde_json::from_str(text).unwrap();
                traffic.lock().unwrap().reply(&reply);
            }
            if to_client.send(message).await.is_err() {
                break;
            }
        }
    });
    format!("ws://{address}/devtools/browser/relay")
}

fn assert_in_order(text: &str, needles: impl Iterator<Item = String>) {
    let mut from = text;
    for needle in needles {
        let found = from.split_once(&needle);
        assert!(found.is_some(), "{needle:?} missing or misplaced:\n{text}");
        let (_, rest) = found.unwrap();
        from = rest;
    }
}

const FRAMED: &str = "addRoots(document, 'top', 20);
for (let i = 0; i < 12; i++) {
    const frame = document.createElement('iframe');
    document.body.append(frame);
    addRoots(frame.contentDocument, `frame ${i}`, 2);
}
document.body.append('The end of the page');";

#[tokio::test]
#[ignore = "requires Chrome; closed shadow root round trips"]
async fn reading_iframes_and_closed_roots_takes_a_few_round_trips() {
    let remote = Remote::start(FRAMED).await;
    remote.take_traffic();
    let text = read(&remote.page, ReadArgs::default()).await.unwrap().text;
    let traffic = remote.take_traffic();
    assert_in_order(
        &text,
        (0..20)
            .map(|i| format!("top text {i}"))
            .chain((0..12).flat_map(|i| (0..2).map(move |j| format!("frame {i} text {j}"))))
            .chain(["The end".to_owned()]),
    );
    assert_eq!(traffic.sent("DOM.getDocument"), 1);
    assert!(traffic.waits <= 6, "{} waits for nodes", traffic.waits);

    extract(&remote.page, ExtractArgs::default()).await.unwrap();
    let traffic = remote.take_traffic();
    assert_eq!(traffic.sent("DOM.getDocument"), 1);
    assert!(traffic.waits <= 6, "{} waits for nodes", traffic.waits);
}

#[tokio::test]
#[ignore = "requires Chrome; closed shadow root round trips"]
async fn a_page_with_many_closed_roots_is_read_whole_with_bounded_lookups() {
    let remote = Remote::start("addRoots(document, 'row', 700)").await;
    remote.take_traffic();
    let args = ReadArgs {
        max_chars: 1_000_000,
        ..ReadArgs::default()
    };
    let text = read(&remote.page, args).await.unwrap().text;
    let traffic = remote.take_traffic();
    assert_in_order(
        &format!("{text}\n"),
        (0..700).map(|i| format!("row text {i}\n")),
    );
    assert!(
        (2..=256).contains(&traffic.most_in_flight),
        "{} lookups at once",
        traffic.most_in_flight
    );
}

#[tokio::test]
#[ignore = "requires Chrome; closed shadow root round trips"]
async fn viewing_closed_roots_takes_a_few_round_trips() {
    let remote = Remote::start("addRoots(document, 'top', 40)").await;
    remote.take_traffic();
    let view = AgentSession::default()
        .observe(&remote.browser, &remote.page, AgentObserveArgs::default())
        .await
        .unwrap();
    let traffic = remote.take_traffic();
    assert_eq!(view.total_controls, 40);
    let names: Vec<_> = view
        .controls
        .iter()
        .map(|control| control.name.clone())
        .collect();
    let expected: Vec<_> = (0..names.len())
        .map(|i| format!("top button {i}"))
        .collect();
    assert_eq!(names, expected);
    assert!(traffic.waits <= 6, "{} waits for nodes", traffic.waits);
}

#[tokio::test]
#[ignore = "requires Chrome; closed shadow root round trips"]
async fn a_page_that_keeps_replacing_iframes_and_closed_roots_is_still_read() {
    let remote = Remote::start(
        "addRoots(document, 'top', 3);
        const churn = document.createElement('div');
        churn.style.display = 'none';
        document.body.append(churn, 'The end of the page');
        setInterval(() => {
            const frame = document.createElement('iframe');
            const host = document.createElement('x-host');
            host.attachShadow({mode: 'closed'}).innerHTML = '<p>gone</p>';
            churn.append(frame, host);
            while (churn.children.length > 8) churn.firstChild.remove();
        }, 5);",
    )
    .await;
    for _ in 0..5 {
        let text = read(&remote.page, ReadArgs::default()).await.unwrap().text;
        assert_in_order(
            &text,
            (0..3)
                .map(|i| format!("top text {i}"))
                .chain(["The end".to_owned()]),
        );
        assert!(!text.contains("gone"), "{text}");
        extract(&remote.page, ExtractArgs::default()).await.unwrap();
    }
}

fn names(view: &AgentObservation) -> Vec<&str> {
    view.controls
        .iter()
        .map(|control| control.name.as_str())
        .collect()
}

#[tokio::test]
#[ignore = "requires Chrome; view round trips"]
async fn viewing_a_page_again_takes_a_few_round_trips() {
    let remote = Remote::start(
        "for (let i = 0; i < 20; i++) {
            const button = document.createElement('button');
            button.textContent = `Row ${i}`;
            const open = document.createElement('div');
            open.style.height = '9px';
            document.body.append(button, open);
        }",
    )
    .await;
    let agent = AgentSession::default();
    let first = remote.view(&agent).await.unwrap();
    remote.take_traffic();
    let again = remote.view(&agent).await.unwrap();
    let traffic = remote.take_traffic();
    assert_eq!(first.controls, again.controls);
    assert_eq!(again.controls.len(), 20);
    assert!(
        traffic.round_trips <= 4,
        "{} round trips: {:?}",
        traffic.round_trips,
        traffic.sent
    );
}

#[tokio::test]
#[ignore = "requires Chrome; view round trips"]
async fn vanished_controls_are_checked_together() {
    let remote = Remote::start(
        "const go = document.createElement('button');
        go.textContent = 'Clear';
        go.onclick = () => document.querySelectorAll('.row').forEach((row, i) => i % 2 ? row.remove() : 0);
        document.body.append(go);
        for (let i = 0; i < 60; i++) {
            const row = document.createElement('button');
            row.className = 'row';
            row.textContent = `Row ${i}`;
            document.body.append(row);
        }",
    )
    .await;
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let before = remote.view(&agent).await.unwrap();
    let target = |name: &str| {
        let control = before.controls.iter().find(|control| control.name == name);
        control.unwrap().target.clone()
    };
    let shown = before.controls.len() - 1;
    let step = serde_json::json!({
        "action": {"kind": "click", "target": target("Clear")},
        "mode": "explore",
        "timeout_ms": 20_000,
    });
    remote.take_traffic();
    let result = agent
        .step(
            &remote.browser,
            &remote.browser,
            &remote.page,
            &operations,
            serde_json::from_value(step).unwrap(),
        )
        .await
        .unwrap();
    let traffic = remote.take_traffic();
    let gone: Vec<String> = (0..shown)
        .filter(|i| i % 2 == 1)
        .map(|i| target(&format!("Row {i}")))
        .collect();
    assert!(gone.len() >= 15, "{shown} rows shown");
    assert_eq!(result.changes.unwrap().removed, gone);
    assert!(traffic.waits <= 12, "{} waits for nodes", traffic.waits);
}

#[tokio::test]
#[ignore = "requires Chrome; view round trips"]
async fn closed_roots_inside_closed_roots_are_viewed_in_scan_order() {
    let remote = Remote::start(
        "const nest = (host, depth) => {
            host.style.display = 'block';
            const root = host.attachShadow({mode: 'closed'});
            root.innerHTML = `<button>Level ${depth}</button>`;
            if (depth < 3) {
                const inner = document.createElement('x-host');
                root.append(inner);
                nest(inner, depth + 1);
            }
        };
        const outer = document.createElement('x-host');
        document.body.append(outer);
        nest(outer, 1);
        document.body.insertAdjacentHTML('beforeend', '<button>Light</button>');",
    )
    .await;
    let view = remote.view(&AgentSession::default()).await.unwrap();
    assert_eq!(names(&view), ["Light", "Level 1", "Level 2", "Level 3"]);
}

#[tokio::test]
#[ignore = "requires Chrome; view round trips"]
async fn a_view_racing_a_navigation_never_mixes_documents() {
    let remote = Remote::start("").await;
    let document = |name: &str| {
        format!(
            "data:text/html,<title>{name}</title><body>{}",
            format!("<button>{name}</button><div style=height:9px></div>").repeat(30)
        )
    };
    let documents = [document("old"), document("new")];
    let agent = AgentSession::default();
    let mut viewed = 0;
    for round in 0..16_u64 {
        let [from, to] = if round % 2 == 0 { [0, 1] } else { [1, 0] };
        if round == 0 {
            remote.page.goto(&documents[from]).await.unwrap();
        }
        remote.view(&agent).await.unwrap();
        let (view, navigated) = tokio::join!(remote.view(&agent), async {
            tokio::time::sleep(Duration::from_millis(round * 40)).await;
            remote.page.goto(&documents[to]).await
        });
        navigated.unwrap();
        let Ok(view) = view else { continue };
        viewed += 1;
        let first = view.controls[0].name.clone();
        assert!(names(&view).iter().all(|name| *name == first));
        if let Some(page) = &view.page {
            assert_eq!(page.title, first, "round {round}");
        }
        let after = remote.view(&agent).await.unwrap();
        let reused = view.controls[0].target == after.controls[0].target;
        assert_eq!(reused, first == after.controls[0].name, "round {round}");
    }
    assert!(viewed > 0);
}

fn text_of(selector: &str) -> Request {
    Request::GetText(SelectorArgs {
        selector: selector.into(),
    })
}

fn attribute_of(selector: &str, name: &str) -> Request {
    Request::GetAttribute(AttributeArgs {
        selector: selector.into(),
        name: name.into(),
    })
}

async fn answered(engine: &mut Engine, request: Request) -> Value {
    let answer = engine.answer_as(None, request).await;
    answer.unwrap().into_value().unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; read round trips"]
async fn reading_one_value_takes_two_round_trips() {
    let chrome = Browser::launch_with(|config| config.mode = Mode::Plain)
        .await
        .unwrap();
    let traffic = Arc::new(Mutex::new(Traffic::default()));
    let ws_url = relay(chrome.endpoint().unwrap().to_owned(), traffic.clone()).await;
    let mut engine = Engine::new("reads", LaunchSpec::Connect { ws_url });
    let build = |html: &str| -> Request {
        let code = format!("document.body.innerHTML = {}", Value::from(html));
        serde_json::from_value(serde_json::json!({"cmd":"exec","args":{"code":code}})).unwrap()
    };
    answered(
        &mut engine,
        serde_json::from_value(serde_json::json!({"cmd":"open","args":{"url":"about:blank"}}))
            .unwrap(),
    )
    .await;
    answered(
        &mut engine,
        build("<title>Reads</title><p class=a data-k='one'>first <b>bold</b></p><p class=a>second</p>"),
    )
    .await;
    answered(&mut engine, text_of(".a")).await;
    for (request, expected, allowed) in [
        (text_of(".a"), Value::from("first bold"), 2),
        (text_of("text:second"), Value::from("second"), 4),
        (
            attribute_of(".a", "data-k"),
            serde_json::json!({"value":"one"}),
            2,
        ),
        (
            attribute_of(".a", "data-none"),
            serde_json::json!({"value":null}),
            2,
        ),
        (
            Request::Info,
            serde_json::json!({"url":"about:blank","title":"Reads"}),
            1,
        ),
    ] {
        *traffic.lock().unwrap() = Traffic::default();
        assert_eq!(answered(&mut engine, request).await, expected);
        let trips = traffic.lock().unwrap().round_trips;
        assert!(trips <= allowed, "{trips} round trips for {expected}");
    }
    for selector in [".missing", "p["] {
        let refused = engine.answer_as(None, text_of(selector)).await;
        assert!(refused.is_err(), "{selector}");
    }

    answered(
        &mut engine,
        serde_json::from_value(serde_json::json!({"cmd":"exec","args":{"code":format!(
            "{ADD_ROOTS}; const host = document.createElement('div');
            document.body.prepend(host);
            host.attachShadow({{mode:'open'}}).innerHTML = '<p class=a data-k=shadow>in the shadow</p>';
            addRoots(document, 'closed', 1);"
        )}}))
        .unwrap(),
    )
    .await;
    assert_eq!(answered(&mut engine, text_of(".a")).await, "in the shadow");
    assert_eq!(
        answered(&mut engine, attribute_of(".a", "data-k")).await["value"],
        "shadow"
    );
    assert_eq!(
        answered(&mut engine, text_of("x-host button, button")).await,
        "closed button 0"
    );
    chrome.close().await.unwrap();
}
