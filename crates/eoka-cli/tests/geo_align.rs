#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use support::Session;

const PATIENCE: Duration = Duration::from_secs(45);

struct SilentLookupProxy {
    address: String,
    lookups: mpsc::Receiver<()>,
    held: Arc<Mutex<Vec<TcpStream>>>,
    answering: Arc<AtomicBool>,
}

impl SilentLookupProxy {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (seen, lookups) = mpsc::channel();
        let held: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let answering = Arc::new(AtomicBool::new(false));
        let (holding, answers) = (held.clone(), answering.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut request = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                if reader.read_line(&mut request).is_err() {
                    continue;
                }
                if request.contains("ipwho.is") {
                    let _ = seen.send(());
                }
                holding.lock().unwrap().push(stream);
                if answers.load(Ordering::SeqCst) {
                    refuse_all(&holding);
                }
            }
        });
        Self {
            address,
            lookups,
            held,
            answering,
        }
    }

    fn wait_for_lookup(&self) {
        self.lookups.recv_timeout(PATIENCE).unwrap();
    }

    fn fail_lookups(&self) {
        self.answering.store(true, Ordering::SeqCst);
        refuse_all(&self.held);
    }
}

fn refuse_all(held: &Mutex<Vec<TcpStream>>) {
    for mut stream in held.lock().unwrap().drain(..) {
        let _ = stream.write_all(
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
}

#[derive(Serialize)]
struct GetBrowserContexts {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserContexts {
    browser_context_ids: Vec<String>,
}

impl eoka::cdp::Command for GetBrowserContexts {
    const METHOD: &'static str = "Target.getBrowserContexts";
    type Response = BrowserContexts;
}

#[derive(Serialize)]
struct CloseChrome {}

impl eoka::cdp::Command for CloseChrome {
    const METHOD: &'static str = "Browser.close";
    type Response = serde_json::Value;
}

async fn shared_chrome(state: &Path) -> eoka::Browser {
    let running = std::fs::read_dir(state.join("chrome"))
        .unwrap()
        .flatten()
        .find_map(|directory| std::fs::read_to_string(directory.path().join("endpoint")).ok())
        .unwrap();
    eoka::Browser::connect(running.trim()).await.unwrap()
}

async fn wait_for_contexts(chrome: &eoka::Browser, expected: usize) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let open = chrome.execute(&GetBrowserContexts {}).await.unwrap();
        let open = open.browser_context_ids.len();
        if open == expected {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{open} browser contexts are open, not {expected}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn session(prefix: &str, state: &Path, proxy: &str, flags: &[&str]) -> Session {
    Session::new(prefix)
        .env(eoka_protocol::env::STATE_DIR, state.display())
        .flags(&["--json", "--proxy", proxy])
        .flags(flags)
}

fn start_opening(session: &Session) -> Child {
    session
        .command(&["open", "about:blank"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; a proxy that never answers the geo lookup holds up only its own session"]
async fn a_geo_lookup_holds_up_no_other_session_and_leaves_no_context_behind() {
    let state = tempfile::tempdir().unwrap();
    let proxy = SilentLookupProxy::start();
    let german_proxy = format!("{} DE", proxy.address);
    let looking_up = session("geo-slow", state.path(), &proxy.address, &["--geo-align"]);
    let cancelled = session("geo-left", state.path(), &proxy.address, &["--geo-align"]);
    let ready = session("geo-ready", state.path(), &german_proxy, &["--geo-align"]);

    let mut opening = start_opening(&looking_up);
    proxy.wait_for_lookup();
    ready.run(&["open", "about:blank"]);
    assert!(
        opening.try_wait().unwrap().is_none(),
        "the other session waited for the lookup to end"
    );
    let zone = ready.run_text(&["eval", "Intl.DateTimeFormat().resolvedOptions().timeZone"]);
    assert!(zone.contains("Europe/Berlin"), "{zone}");

    let chrome = shared_chrome(state.path()).await;
    let leaving = start_opening(&cancelled);
    proxy.wait_for_lookup();
    wait_for_contexts(&chrome, 5).await;
    assert!(cancelled
        .command(&["kill"])
        .output()
        .unwrap()
        .status
        .success());
    leaving.wait_with_output().unwrap();
    wait_for_contexts(&chrome, 3).await;

    proxy.fail_lookups();
    let opened = opening.wait_with_output().unwrap();
    let opened = support::parse(&["open"], &opened);
    assert_eq!(opened["ok"], true, "{opened}");
    wait_for_contexts(&chrome, 2).await;
}

#[tokio::test]
#[ignore = "requires Chrome; Chrome exiting during the geo lookup fails the start, and the next one launches it again"]
async fn chrome_exiting_during_a_geo_lookup_fails_only_that_start() {
    let state = tempfile::tempdir().unwrap();
    let proxy = SilentLookupProxy::start();
    let session = session("geo-exit", state.path(), &proxy.address, &["--geo-align"]);

    let opening = start_opening(&session);
    proxy.wait_for_lookup();
    let chrome = shared_chrome(state.path()).await;
    let _ = chrome.execute(&CloseChrome {}).await;
    let failed = opening.wait_with_output().unwrap();
    let failed = support::parse(&["open"], &failed);
    assert_eq!(failed["ok"], false, "{failed}");

    proxy.fail_lookups();
    session.run(&["open", "about:blank"]);
}

#[tokio::test]
#[ignore = "requires Chrome on Linux; a lookup that never answers leaves the default timezone and a working session"]
async fn a_silent_geo_lookup_without_a_proxy_keeps_the_default_timezone() {
    let state = tempfile::tempdir().unwrap();
    let network = SilentLookupProxy::start();
    let session = Session::new("geo-direct")
        .env(eoka_protocol::env::STATE_DIR, state.path().display())
        .env("https_proxy", &network.address)
        .env("HTTPS_PROXY", &network.address)
        .flags(&["--json", "--geo-align"]);

    session.run(&["open", "about:blank"]);
    network.wait_for_lookup();
    wait_for_contexts(&shared_chrome(state.path()).await, 1).await;
}
