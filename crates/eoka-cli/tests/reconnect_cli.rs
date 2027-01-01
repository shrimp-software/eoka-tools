#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::Value;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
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
}

impl Relay {
    fn to(chrome: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let links = Arc::new(Mutex::new(Vec::new()));
        let kept = links.clone();
        std::thread::spawn(move || {
            for near in listener.incoming().flatten() {
                let Ok(far) = TcpStream::connect(("127.0.0.1", chrome)) else {
                    continue;
                };
                for (mut from, mut to) in [
                    (near.try_clone().unwrap(), far.try_clone().unwrap()),
                    (far.try_clone().unwrap(), near.try_clone().unwrap()),
                ] {
                    std::thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                kept.lock().unwrap().extend([near, far]);
            }
        });
        Self { port, links }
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
