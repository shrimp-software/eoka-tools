use super::*;
use crate::engine::Engine;
use crate::state::AppState;
use eoka_protocol::LaunchSpec;
use std::io::{Read, Write};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

const MINUTE: Duration = Duration::from_mins(1);
const PATIENCE: Duration = Duration::from_mins(1);
const BUSY: &str = "<title>busy</title><button id=b>Go</button><script>
    const report = () => fetch('/' + document.title + '-' + document.visibilityState);
    document.addEventListener('visibilitychange', report);
    (function draw() {
        const until = performance.now() + 3;
        while (performance.now() < until);
        b.style.opacity = 0.5 + Math.random() / 2;
        requestAnimationFrame(draw);
    })();
</script>";
const SPINNER: &str = "<title>spinner</title><style>
    @keyframes turn { to { transform: rotate(360deg) } }
    p::before { content: ''; display: block; width: 40px; height: 40px; background: red;
        animation: turn 1s linear infinite }
</style><p></p><script>
    document.addEventListener('visibilitychange', () => fetch('/spinner-' + document.visibilityState));
</script>";
const STILL: &str = "<title>still</title><style>
    @keyframes turn { to { transform: rotate(360deg) } }
    div { width: 40px; height: 40px; background: red; animation: turn 1s linear infinite }
    p { animation: turn linear; animation-timeline: scroll() }
</style><p>Quiet</p><time id=clock></time>
<div style='visibility: hidden'></div><div style='opacity: 0'></div>
<div style='margin-top: 9000px'></div><script>
    setInterval(() => clock.textContent = Date(), 1000);
    document.addEventListener('visibilitychange', () => fetch('/still-' + document.visibilityState));
</script>";

const DRAWS_ON: &str = "new Promise(drawn => {
    let frames = 0;
    (function next() {
        if (++frames > 3) drawn(true);
        else requestAnimationFrame(next);
    })();
})";

struct Site {
    origin: String,
    seen: mpsc::UnboundedReceiver<String>,
}

impl Site {
    fn start() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (report, seen) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = [0; 4096];
                let read = stream.read(&mut request).unwrap_or_default();
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let page = match path {
                    "/busy" => BUSY,
                    "/spinner" => SPINNER,
                    "/still" => STILL,
                    _ => "",
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
                if path.ends_with("-hidden") || path.ends_with("-visible") {
                    let _ = report.send(path.trim_start_matches('/').to_owned());
                }
            }
        });
        Self { origin, seen }
    }

    fn url(&self, page: &str) -> String {
        format!("{}/{page}", self.origin)
    }

    async fn next(&mut self) -> String {
        timeout(PATIENCE, self.seen.recv()).await.unwrap().unwrap()
    }
}

fn headless() -> LaunchSpec {
    let mut spec = LaunchSpec::launch(true);
    if let LaunchSpec::Launch { sandbox, .. } = &mut spec {
        *sandbox = !eoka_protocol::env::no_sandbox();
    }
    spec
}

struct Session {
    engine: Engine,
    site: Site,
}

impl Session {
    async fn open(pages: &[&str]) -> Self {
        let mut session = Self {
            engine: Engine::new("rest", headless()),
            site: Site::start(),
        };
        for (index, page) in pages.iter().enumerate() {
            let command = if index == 0 { "open" } else { "tab_new" };
            let url = session.site.url(page);
            session.run(command, json!({ "url": url })).await;
        }
        session
    }

    async fn run(&mut self, command: &str, arguments: Value) {
        let request = eoka_protocol::request_from_cmd(command, arguments).unwrap();
        let response = self.engine.respond(request).await;
        assert!(response.ok, "{command}: {:?}", response.error_detail);
    }

    async fn pages(&self) -> Vec<Page> {
        let pages = self.engine.pages_to_rest().await;
        assert!(!pages.is_empty());
        pages
    }

    async fn page(&self, title: &str) -> Page {
        for page in self.pages().await {
            if page.title().await.unwrap() == title {
                return page;
            }
        }
        panic!("no page titled {title}");
    }

    async fn close(mut self) {
        self.run("close", json!({})).await;
    }
}

async fn park_at_once(rest: &Rest, pages: Vec<Page>) {
    let mut parked = rest.shared.parked.lock().await;
    let windows = parked.windows.clone();
    parked.parking = Some(tokio::spawn(async move {
        join_all(pages.iter().map(|page| minimize(page, &windows))).await;
    }));
}

async fn parked(rest: &Rest) {
    timeout(PATIENCE, async {
        loop {
            let done = {
                let parked = rest.shared.parked.lock().await;
                parked.parking.as_ref().is_none_or(JoinHandle::is_finished)
            };
            if done {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn visibility(page: &Page) -> String {
    page.eval("document.visibilityState").await.unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_session_is_due_once_it_has_been_idle_long_enough() {
    let rest = Rest::after(MINUTE);
    assert!(timeout(10 * MINUTE, rest.due()).await.is_err());

    let started = Instant::now();
    drop(rest.wake().await);
    rest.due().await;
    assert_eq!(started.elapsed(), MINUTE);
    rest.due().await;
    assert_eq!(started.elapsed(), 2 * MINUTE);
}

#[tokio::test(start_paused = true)]
async fn a_running_command_keeps_the_session_awake() {
    let rest = Rest::after(MINUTE);
    let long = rest.wake().await;
    drop(rest.wake().await);
    assert!(timeout(10 * MINUTE, rest.due()).await.is_err());

    drop(long);
    let due = rest.due();
    tokio::pin!(due);
    assert!(timeout(MINUTE / 2, &mut due).await.is_err());
    drop(rest.wake().await);
    let since_the_last_command = Instant::now();
    due.await;
    assert_eq!(since_the_last_command.elapsed(), MINUTE);
}

#[test]
fn only_headless_browsers_nobody_else_can_join_may_rest() {
    let args = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert!(suits(true, &args(&["--mute-audio"])));
    assert!(!suits(false, &args(&[])));
    assert!(!suits(true, &args(&["--remote-debugging-port=9222"])));
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn only_pages_that_keep_drawing_are_put_to_rest() {
    let mut session = Session::open(&["still", "busy", "spinner"]).await;
    let rest = Rest::after(MINUTE);
    rest.park(session.pages().await).await;
    let mut resting = [session.site.next().await, session.site.next().await];
    resting.sort();
    assert_eq!(resting, ["busy-hidden", "spinner-hidden"]);
    parked(&rest).await;
    assert_eq!(visibility(&session.page("still").await).await, "visible");

    let _awake = rest.wake().await;
    let mut awake = [session.site.next().await, session.site.next().await];
    awake.sort();
    assert_eq!(awake, ["busy-visible", "spinner-visible"]);
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_command_that_arrives_while_a_page_goes_to_rest_finds_it_visible() {
    let session = Session::open(&["busy", "busy", "still"]).await;
    let pages = session.pages().await;
    let rest = Rest::after(MINUTE);
    for arrival in 0..60 {
        park_at_once(&rest, pages.clone()).await;
        if arrival % 3 == 0 {
            parked(&rest).await;
        } else {
            sleep(Duration::from_micros(150 * arrival)).await;
        }
        let commands = pages.iter().map(|page| async {
            let _awake = rest.wake().await;
            let state = visibility(page).await;
            page.eval::<bool>(DRAWS_ON).await.unwrap();
            state
        });
        assert_eq!(
            join_all(commands).await,
            ["visible"; 3],
            "arrival {arrival}"
        );
    }
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn an_interrupted_wake_is_finished_by_the_next_command() {
    let session = Session::open(&["busy"]).await;
    let page = session.page("busy").await;
    let rest = Rest::after(MINUTE);
    park_at_once(&rest, vec![page.clone()]).await;
    parked(&rest).await;
    assert_eq!(visibility(&page).await, "hidden");

    assert!(futures_util::FutureExt::now_or_never(rest.wake()).is_none());
    let _awake = rest.wake().await;
    assert_eq!(visibility(&page).await, "visible");
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_tab_that_closes_or_crashes_at_rest_leaves_the_others_to_wake() {
    let session = Session::open(&["busy", "busy", "still"]).await;
    let pages = session.pages().await;
    let still = session.page("still").await;
    let mut others = pages
        .iter()
        .filter(|page| page.target_id() != still.target_id());
    let (closed, crashed) = (others.next().unwrap(), others.next().unwrap());
    let rest = Rest::after(MINUTE);
    park_at_once(&rest, pages.clone()).await;
    parked(&rest).await;
    let _ = closed
        .session()
        .send::<_, Value>("Page.close", &json!({}))
        .await;
    let _ = crashed
        .session()
        .send::<_, Value>("Page.navigate", &json!({"url": "chrome://kill"}))
        .await;

    let _awake = timeout(ANSWER_LIMIT * 5, rest.wake()).await.unwrap();
    assert_eq!(visibility(&still).await, "visible");
    crashed.goto(session.site.url("still")).await.unwrap();
    assert_eq!(visibility(crashed).await, "visible");
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_popup_left_alone_in_a_resting_window_wakes_with_it() {
    let session = Session::open(&["busy"]).await;
    let opener = session.page("busy").await;
    let open = json!({"expression": "void window.open('/still')", "userGesture": true});
    opener
        .session()
        .send::<_, Value>("Runtime.evaluate", &open)
        .await
        .unwrap();
    let transport = opener.session().transport().clone();
    let popup = timeout(PATIENCE, async {
        loop {
            let targets: Value = transport
                .send("Target.getTargets", &json!({}))
                .await
                .unwrap();
            let popup = targets["targetInfos"]
                .as_array()
                .unwrap()
                .iter()
                .find(|target| target["title"] == "still")
                .map(|target| target["targetId"].clone());
            if let Some(popup) = popup {
                return popup;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let rest = Rest::after(MINUTE);
    park_at_once(&rest, vec![opener.clone()]).await;
    parked(&rest).await;
    let _ = opener
        .session()
        .send::<_, Value>("Page.close", &json!({}))
        .await;

    let _awake = rest.wake().await;
    let window: Value = transport
        .send("Browser.getWindowForTarget", &json!({ "targetId": popup }))
        .await
        .unwrap();
    assert_eq!(window["bounds"]["windowState"], "normal");
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_watched_session_never_rests() {
    let mut session = Session::open(&["busy"]).await;
    let directory = tempfile::tempdir().unwrap();
    let recording_id = uuid::Uuid::new_v4().to_string();
    let recording =
        json!({ "path": directory.path().join("rest.mp4"), "recording_id": recording_id });
    let watching = [
        ("network_record_start", json!({}), "network_record_stop"),
        (
            "intercept_add",
            json!({"url_pattern": "*/none"}),
            "intercept_remove",
        ),
        ("live_view", json!({}), "live_stop"),
        ("recording_start", recording, "recording_cancel"),
    ];
    for (start, arguments, stop) in watching {
        session.run(start, arguments).await;
        assert!(session.engine.pages_to_rest().await.is_empty(), "{start}");
        let stopping = match stop {
            "intercept_remove" => json!({"id": "all"}),
            "recording_cancel" => json!({ "recording_id": recording_id }),
            _ => json!({}),
        };
        session.run(stop, stopping).await;
        assert!(!session.engine.pages_to_rest().await.is_empty(), "{stop}");
    }

    let tabs = session.engine.tabs();
    tabs.watch_cloudflare(MINUTE, MINUTE);
    assert!(session.engine.pages_to_rest().await.is_empty());
    tabs.take_cloudflare().unwrap().stop().await;
    drop(tabs);

    let video = directory.path().join("camera.webm");
    std::fs::write(&video, b"").unwrap();
    session.run("fake_camera", json!({ "file": video })).await;
    assert!(session.engine.pages_to_rest().await.is_empty());
    session.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn an_attached_browser_never_rests() {
    let mut config = eoka::BrowserConfig::default();
    config
        .launch
        .extra_args
        .push("--remote-debugging-port=0".into());
    let browser = eoka::Browser::launch().config(config).await.unwrap();
    let spec = LaunchSpec::Connect {
        ws_url: browser.endpoint().unwrap().to_owned(),
    };
    let mut session = Session {
        engine: Engine::new("rest", spec),
        site: Site::start(),
    };
    let url = session.site.url("busy");
    session.run("open", json!({ "url": url })).await;
    assert!(session.engine.current_page().is_some());
    assert!(session.engine.pages_to_rest().await.is_empty());
    session.close().await;
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_sidecar_session_rests_between_requests_and_wakes_for_the_next() {
    let mut site = Site::start();
    let (server, client) = tokio::io::duplex(1 << 20);
    let (requests, replies) = tokio::io::split(server);
    let served = tokio::spawn(crate::runtime::serve(
        BufReader::new(requests),
        replies,
        AppState::resting_after(Duration::from_millis(100)),
    ));
    let (from_server, mut to_server) = tokio::io::split(client);
    let mut lines = BufReader::new(from_server).lines();
    let mut calls = 0;
    let mut call = async |method: &str, params: Value| -> Value {
        calls += 1;
        let request = json!({"id": calls, "method": method, "params": params});
        to_server
            .write_all(format!("{request}\n").as_bytes())
            .await
            .unwrap();
        let line = timeout(PATIENCE, lines.next_line()).await.unwrap();
        let reply: Value = serde_json::from_str(&line.unwrap().unwrap()).unwrap();
        assert!(reply["error"].is_null(), "{reply}");
        reply["result"].clone()
    };
    call("browser.launch", json!({})).await;
    let page = call("browser.new_page", json!({"url": site.url("busy")})).await["pageId"].clone();
    assert_eq!(site.next().await, "busy-hidden");

    let look = json!({"pageId": page, "code": "document.visibilityState"});
    assert_eq!(call("eval", look).await, "visible");
    assert_eq!(site.next().await, "busy-visible");
    call("browser.close", json!({})).await;
    served.await.unwrap().unwrap();
}
