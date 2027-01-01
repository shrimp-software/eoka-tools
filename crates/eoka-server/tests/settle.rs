#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use std::time::Duration;

use eoka::{Browser, Page};
use eoka_server::{agent::AgentSession, engine::blockers, settle};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const LONGER_THAN_BUDGET: Duration = Duration::from_secs(60);
const BUDGET: Duration = Duration::from_millis(1500);

const FINISHED: [(&str, &str); 4] = [
    (
        "compatible",
        "<meta http-equiv=X-UA-Compatible content='IE=edge'><p>Old</p>",
    ),
    ("plain", "<h1>Shop</h1><button>Buy</button>"),
    (
        "spinner",
        "<style>@keyframes turn{to{opacity:.5}}i{animation:turn 1s infinite}</style><i>x</i>",
    ),
    (
        "form",
        "<form action=/plain><input name=q><button>Search</button></form>",
    ),
];

const UNFINISHED: [(&str, &str); 11] = [
    ("script", "<script>window.x = 1</script>"),
    ("removed-script", "<script>document.currentScript.remove()</script>"),
    ("replaced-body", "<script>addEventListener('load', () => { document.body.innerHTML = '<p>new</p>' })</script>"),
    ("handler", "<img src=/missing onerror='window.x = 1'>"),
    ("script-link", "<a href=' java&#9;script:void(0)'>go</a>"),
    ("frame", "<iframe src=/plain></iframe>"),
    ("shadow", "<div><template shadowrootmode=open><script>window.x = 1</script></template></div>"),
    ("meta-refresh", "<meta http-equiv=Refresh content='30;url=/plain'>"),
    ("header-refresh", "<p>Moving</p>"),
    ("animation", "<style>@keyframes show{to{opacity:.5}}i{animation:show 30s}</style><i>x</i>"),
    ("svg-timer", "<svg><text visibility=hidden>x<set attributeName=visibility to=visible begin=30s /></text></svg>"),
];

fn body(path: &str) -> &'static str {
    match path {
        "link" => "<a id=go href=/slow>Go</a>",
        "submit" => "<form action=/slow><button id=go>Go</button></form>",
        "slow" => "<h1>Arrived</h1>",
        "refresh-now" => "<h1>Moving</h1>",
        _ => FINISHED
            .iter()
            .chain(&UNFINISHED)
            .find(|(name, _)| *name == path)
            .map_or("", |(_, body)| body),
    }
}

fn header(path: &str) -> &'static str {
    match path {
        "header-refresh" => "Refresh: 30; url=/plain\r\n",
        "refresh-now" => "Refresh: 0; url=/slow\r\n",
        _ => "",
    }
}

async fn serve() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut data = [0; 8192];
                let read = socket.read(&mut data).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..read]);
                let path = request
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .trim_matches(['/', '?']);
                if path == "poll" {
                    std::future::pending::<()>().await;
                }
                if path == "slow" {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                }
                let body = body(path);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    header(path),
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

async fn blank(browser: &Browser) -> Page {
    let page = browser.new_blank_page().await.unwrap();
    blockers::watch(&page);
    page
}

async fn witnessed(browser: &Browser) -> Page {
    let page = blank(browser).await;
    settle::witness(&page).await.unwrap();
    page
}

async fn finishes_early(page: &Page) -> bool {
    settle::quiet_or_settled(page, LONGER_THAN_BUDGET, BUDGET)
        .await
        .is_ok()
}

async fn waits_like_load(page: &Page) {
    settle::quiet_or_settled(page, Duration::from_millis(500), Duration::from_secs(10))
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn only_a_page_that_cannot_change_skips_the_quiet_window() {
    let browser = Browser::launch().await.unwrap();
    let site = serve().await;
    let page = witnessed(&browser).await;
    for (name, _) in FINISHED {
        page.goto(format!("{site}/{name}")).await.unwrap();
        assert!(finishes_early(&page).await, "{name}");
        assert!(finishes_early(&page).await, "{name} again");
    }
    for (name, _) in UNFINISHED {
        page.goto(format!("{site}/{name}")).await.unwrap();
        assert!(!finishes_early(&page).await, "{name}");
    }

    page.goto(format!("{site}/plain")).await.unwrap();
    page.eval::<()>("void setTimeout(() => {}, 30000)")
        .discard()
        .await
        .unwrap();
    assert!(!finishes_early(&page).await, "a timer is pending");

    settle::note_injected_script(&page).await.unwrap();
    page.goto(format!("{site}/plain")).await.unwrap();
    assert!(!finishes_early(&page).await, "an init script ran");

    let unwitnessed = blank(&browser).await;
    unwitnessed.goto(format!("{site}/plain")).await.unwrap();
    assert!(!finishes_early(&unwitnessed).await, "nothing watched it");
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_navigation_under_way_is_waited_out() {
    let browser = Browser::launch().await.unwrap();
    let site = serve().await;
    let page = witnessed(&browser).await;
    for (from, start) in [
        ("link", "document.querySelector('#go').click()"),
        ("submit", "document.querySelector('#go').click()"),
        ("plain", "location.href = '/slow'"),
    ] {
        page.goto(format!("{site}/{from}")).await.unwrap();
        assert!(finishes_early(&page).await, "{from}");
        page.eval::<()>(start).discard().await.unwrap();
        waits_like_load(&page).await;
        assert_eq!(page.text().await.unwrap().trim(), "Arrived", "{from}");
    }

    for round in 0..30 {
        page.goto(format!("{site}/submit")).await.unwrap();
        let (x, y) = page
            .eval::<(f64, f64)>("(({x, y}) => [x + 5, y + 5])(document.querySelector('#go').getBoundingClientRect())")
            .await
            .unwrap();
        page.mouse().click(x, y).await.unwrap();
        tokio::time::sleep(Duration::from_millis(round)).await;
        waits_like_load(&page).await;
        assert_eq!(page.text().await.unwrap().trim(), "Arrived", "{round}");
    }

    page.goto(format!("{site}/refresh-now")).await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let agent = AgentSession::in_directory(directory.path().into());
    let seen = agent
        .observe(&browser, &page, Default::default())
        .await
        .unwrap();
    assert_eq!(seen.page.unwrap().headings, ["Arrived"]);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_look_after_an_in_page_route_change_shows_the_new_route() {
    const TO_ITEM: &str = "history.pushState(0, '', '/item'); void fetch('/slow').then(answer => answer.text()).then(html => { document.body.innerHTML = html })";
    let browser = Browser::launch().await.unwrap();
    let site = serve().await;
    let page = witnessed(&browser).await;
    let directory = tempfile::tempdir().unwrap();
    let agent = AgentSession::in_directory(directory.path().into());
    page.goto(format!("{site}/plain")).await.unwrap();
    let list = agent
        .observe(&browser, &page, Default::default())
        .await
        .unwrap();
    assert_eq!(list.page.unwrap().headings, ["Shop"]);
    page.eval::<()>(TO_ITEM).discard().await.unwrap();
    let item = agent
        .observe(&browser, &page, Default::default())
        .await
        .unwrap()
        .page
        .unwrap();
    assert!(item.url.ends_with("/item"), "{}", item.url);
    assert_eq!(item.headings, ["Arrived"]);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_request_that_never_ends_is_waited_for_once() {
    const TO_ITEM: &str = "history.pushState(0, '', '/item'); void fetch('/slow').then(answer => answer.text()).then(html => { document.body.innerHTML = html })";
    let browser = Browser::launch().await.unwrap();
    let site = serve().await;
    let page = witnessed(&browser).await;
    let directory = tempfile::tempdir().unwrap();
    let agent = AgentSession::in_directory(directory.path().into());
    let look = async || {
        let started = std::time::Instant::now();
        let seen = agent.observe(&browser, &page, Default::default()).await;
        (seen.unwrap().page.unwrap(), started.elapsed())
    };
    page.goto(format!("{site}/plain")).await.unwrap();
    look().await;
    page.eval::<()>("globalThis.poll = new AbortController(); void fetch('/poll', { signal: poll.signal }).catch(() => {})")
        .discard()
        .await
        .unwrap();
    for route in 0..4 {
        let push = format!("history.pushState(0, '', '/route-{route}')");
        page.eval::<()>(&push).discard().await.unwrap();
        let (seen, took) = look().await;
        assert!(
            seen.url.ends_with(&format!("/route-{route}")),
            "{}",
            seen.url
        );
        assert_eq!(took >= BUDGET, route == 0, "route {route}: {took:?}");
    }
    page.eval::<()>(TO_ITEM).discard().await.unwrap();
    assert_eq!(look().await.0.headings, ["Arrived"], "beside the poll");
    page.eval::<()>("history.pushState(0, '', '/'); document.body.innerHTML = '<h1>Shop</h1>'")
        .discard()
        .await
        .unwrap();
    look().await;
    page.eval::<()>("poll.abort()").discard().await.unwrap();
    page.wait_until(eoka::Expectation::network_idle(Duration::ZERO))
        .await
        .unwrap();
    look().await;
    page.eval::<()>(TO_ITEM).discard().await.unwrap();
    assert_eq!(look().await.0.headings, ["Arrived"]);
    browser.close().await.unwrap();
}
