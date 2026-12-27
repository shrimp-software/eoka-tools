#![expect(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka_protocol::{AgentObserveArgs, ExtractArgs, ReadArgs};
use eoka_server::agent::AgentSession;
use eoka_server::eoka::{Browser, Mode, Page};
use eoka_server::extract::{extract, read};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio_tungstenite::tungstenite::Message;

const REPLY_DELAY: Duration = Duration::from_millis(40);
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
}

impl Traffic {
    fn command(&mut self, message: &Value) {
        let method = message["method"].as_str().unwrap();
        *self.sent.entry(method.to_owned()).or_default() += 1;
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
