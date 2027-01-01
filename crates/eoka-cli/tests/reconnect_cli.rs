#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::Value;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::{debuggable_browser, Reply, Session, Site};

const COUNTER: &str = "<title>Counter</title><button onclick=\"seen.textContent=++n\">Add</button><p>Seen <output id=seen>0</output></p><script>n=0</script>";

fn route(path: &str) -> Option<Reply> {
    match path {
        "/" => Reply::html(COUNTER),
        _ => Reply::not_found(),
    }
}

struct Relay {
    port: u16,
    links: Arc<Mutex<Vec<TcpStream>>>,
    line: Arc<Line>,
}

struct Line {
    silent: AtomicBool,
    chunks_left: AtomicIsize,
}

fn carry(from: &mut TcpStream, to: &mut TcpStream, line: &Line) -> std::io::Result<()> {
    let mut buffer = vec![0; 65536];
    loop {
        let length = from.read(&mut buffer)?;
        if length == 0 {
            return Ok(());
        }
        if line.chunks_left.fetch_sub(1, Ordering::SeqCst) <= 0 {
            return Ok(());
        }
        while line.silent.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        to.write_all(&buffer[..length])?;
    }
}

impl Relay {
    fn to(chrome: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let links = Arc::new(Mutex::new(Vec::new()));
        let kept = links.clone();
        let line = Arc::new(Line {
            silent: AtomicBool::new(false),
            chunks_left: AtomicIsize::new(isize::MAX),
        });
        let carried_on = line.clone();
        std::thread::spawn(move || {
            for near in listener.incoming().flatten() {
                let Ok(far) = TcpStream::connect(("127.0.0.1", chrome)) else {
                    continue;
                };
                for (mut from, mut to) in [
                    (near.try_clone().unwrap(), far.try_clone().unwrap()),
                    (far.try_clone().unwrap(), near.try_clone().unwrap()),
                ] {
                    let line = carried_on.clone();
                    std::thread::spawn(move || {
                        let _ = carry(&mut from, &mut to, &line);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                kept.lock().unwrap().extend([near, far]);
            }
        });
        Self { port, links, line }
    }

    fn hush(&self, silent: bool) {
        self.line.silent.store(silent, Ordering::SeqCst);
    }

    fn break_after(&self, chunks: isize) {
        self.line.chunks_left.store(chunks, Ordering::SeqCst);
    }

    fn cut(&self) {
        for link in self.links.lock().unwrap().drain(..) {
            let _ = link.shutdown(Shutdown::Both);
        }
    }
}

fn connected(prefix: &str, port: u16) -> Session {
    Session::new(prefix).flags(&["--json", "--cdp", &port.to_string()])
}

fn refused(session: &Session, args: &[&str]) -> Value {
    let (output, response, _) = session.output(args);
    assert!(!output.status.success(), "{args:?}: {response}");
    response["error_detail"].clone()
}

fn page_text(session: &Session) -> String {
    session.run(&["text"]).to_string()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_cut_link_is_named_once_and_the_next_command_goes_on_in_the_same_tab() {
    let (chrome, browser) = debuggable_browser(&[]).await;
    let relay = Relay::to(chrome);
    let site = Site::start(route);
    let session = connected("cut-link", relay.port);
    session.run(&["open", &site.url("/")]);
    session.run(&["eval", "document.querySelector('button').click()"]);
    assert!(page_text(&session).contains("Seen 1"));

    relay.cut();
    let error = refused(&session, &["text"]);
    assert_eq!(error["code"], "browser_lost", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("connection to Chrome dropped"), "{error}");
    assert!(!message.contains("gone"), "{error}");

    let seen = page_text(&session);
    assert!(seen.contains("Seen 1"), "{seen}");
    browser.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_click_on_a_silent_link_blames_the_link_and_keeps_near_its_limit() {
    let (chrome, browser) = debuggable_browser(&[]).await;
    let relay = Relay::to(chrome);
    let site = Site::start(route);
    let session = connected("silent-link", relay.port);
    session.run(&["open", &site.url("/")]);

    relay.hush(true);
    let asked = Instant::now();
    let error = refused(
        &session,
        &[
            "click",
            "text:Add",
            "--expect",
            r#"{"kind":"text","target":"css:#seen","value":"1"}"#,
            "--action-timeout-ms",
            "1000",
        ],
    );
    let took = asked.elapsed();
    relay.hush(false);
    assert_eq!(error["code"], "page_unresponsive", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("Chrome itself does not answer"), "{error}");
    assert!(took < Duration::from_secs(9), "{took:?}");
    let seen = page_text(&session);
    assert!(seen.contains("Seen 0"), "{seen}");
    browser.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_link_that_keeps_breaking_does_not_lose_the_tab() {
    let (chrome, browser) = debuggable_browser(&[]).await;
    let relay = Relay::to(chrome);
    let site = Site::start(route);
    let session = connected("flapping-link", relay.port);
    session.run(&["open", &site.url("/")]);
    session.run(&["eval", "document.querySelector('button').click()"]);
    relay.cut();
    refused(&session, &["text"]);
    for chunks in 0..24 {
        relay.break_after(chunks);
        session.output(&["text"]);
        relay.cut();
    }
    relay.break_after(isize::MAX);
    session.output(&["text"]);
    let seen = page_text(&session);
    assert!(seen.contains("Seen 1"), "{seen}");
    browser.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn no_command_after_a_cut_link_goes_on_in_another_tab() {
    let (chrome, browser) = debuggable_browser(&[]).await;
    let relay = Relay::to(chrome);
    let site = Site::start(|_| Reply::html(COUNTER));
    let session = connected("cut-link-tabs", relay.port);
    session.run(&["open", &site.url("/mine")]);
    for other in ["/second", "/third"] {
        browser.new_page(&site.url(other)).await.unwrap();
    }
    for command in [
        &["snapshot"][..],
        &["emulate", "--width", "500"],
        &["network", "record", "start"],
    ] {
        relay.cut();
        session.run_text(&["status"]);
        let error = refused(&session, command);
        assert_eq!(error["code"], "browser_lost", "{command:?}: {error}");
        let path = session.run(&["eval", "location.pathname"]).to_string();
        assert!(path.contains("/mine"), "{command:?}: {path}");
    }
    browser.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_session_moves_to_the_chrome_restarted_on_its_port() {
    let (port, browser) = debuggable_browser(&[]).await;
    let site = Site::start(route);
    let session = connected("restarted-chrome", port);
    session.run(&["open", &site.url("/")]);

    browser.close().await.unwrap();
    session.run_text(&["status"]);
    let again = eoka::Browser::launch_with(|config| {
        config
            .launch
            .extra_args
            .push(format!("--remote-debugging-port={port}"));
    })
    .await
    .unwrap();

    let error = refused(&session, &["text"]);
    assert_eq!(error["code"], "browser_lost", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("the tab this session used is gone"),
        "{error}"
    );
    session.run(&["tab", "list"]);
    session.run(&["open", &site.url("/")]);
    assert!(page_text(&session).contains("Seen 0"));
    again.close().await.unwrap();
    session.run(&["close"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn an_action_after_chrome_died_says_so() {
    let (port, browser) = debuggable_browser(&[]).await;
    let site = Site::start(route);
    let session = connected("dead-chrome", port);
    session.run(&["open", &site.url("/")]);
    browser.close().await.unwrap();

    let without_port = |args: &[&str]| {
        let output = support::eoka()
            .env(eoka_protocol::env::STATE_DIR, session.state_dir())
            .args(["--json", "--session", &session.name])
            .args(args)
            .output()
            .unwrap();
        support::parse(args, &output)["error_detail"].clone()
    };
    for attempt in ["first", "second"] {
        let error = without_port(&[
            "click",
            "text:Add",
            "--expect",
            r#"{"kind":"text","target":"css:#seen","value":"1"}"#,
        ]);
        assert_eq!(error["code"], "browser_lost", "{attempt}: {error}");
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_command_cut_off_by_its_daemon_dying_says_the_daemon_is_gone() {
    let site = Site::start(route);
    let session = Session::new("dead-daemon").flags(&["--json"]);
    session.run(&["open", &site.url("/")]);
    let pid = std::fs::read_to_string(eoka_sdk::session::pid_path(&session.name)).unwrap();
    let waiting = session
        .tokio_command(&["wait", "--selector", "#never", "--timeout", "20000"])
        .output();
    let killing = async {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        std::process::Command::new("kill")
            .args(["-9", pid.trim()])
            .status()
            .unwrap()
    };
    let (output, killed) = tokio::join!(waiting, killing);
    assert!(killed.success());
    let error = support::parse(&["wait"], &output.unwrap())["error_detail"].clone();
    assert_eq!(error["code"], "transport_error", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("no longer running"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires Chrome"]
async fn a_look_at_a_crashed_tab_names_the_crash() {
    let (port, browser) = debuggable_browser(&[]).await;
    let site = Site::start(route);
    let session = connected("crashed-tab", port);
    session.run(&["open", &site.url("/")]);
    let tab = browser
        .tabs()
        .await
        .unwrap()
        .into_iter()
        .find(|tab| tab.url.starts_with(&site.url("/")))
        .unwrap();
    let page = browser.attach_page(&tab.id).await.unwrap();
    let nothing = serde_json::json!({});
    let crashing = page.session().send::<_, Value>("Page.crash", &nothing);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), crashing).await;
    let error = refused(&session, &["--agent", "view"]);
    assert_eq!(error["code"], "target_crashed", "{error}");
    browser.close().await.unwrap();
}
