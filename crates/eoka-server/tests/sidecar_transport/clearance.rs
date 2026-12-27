use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::support::*;

const CHALLENGE: &str = "<!doctype html><title>Just a moment...</title>\
    <script>setTimeout(() => { document.cookie = 'cf_clearance=passed; max-age=3600; path=/'; \
    location.reload(); }, 300)</script>";

type Requests = Arc<Mutex<Vec<String>>>;

const SLOW_BRANDED_CHALLENGE: &str = "<!doctype html><title>Security Check</title>\
    <script>setTimeout(() => { document.cookie = 'cf_clearance=passed; max-age=3600; path=/'; \
    location.reload(); }, 1500)</script>";

fn challenge_fixture(
    challenges: Arc<AtomicUsize>,
    requests: Requests,
    page: &'static str,
) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let challenges = challenges.clone();
            let requests = requests.clone();
            std::thread::spawn(move || {
                let mut request = [0u8; 8192];
                let read = std::io::Read::read(&mut stream, &mut request).unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..read]).to_string();
                requests.lock().unwrap().push(head.to_ascii_lowercase());
                let cleared = head.contains("cf_clearance=passed");
                let (status, extra, kind, body) = if !head.starts_with("GET /api") {
                    (
                        "200 OK",
                        "",
                        "text/html",
                        "<!doctype html><title>shop</title>",
                    )
                } else if cleared {
                    ("200 OK", "", "application/json", r#"{"items":[1,2,3]}"#)
                } else {
                    challenges.fetch_add(1, Ordering::SeqCst);
                    (
                        "403 Forbidden",
                        "cf-mitigated: challenge\r\n",
                        "text/html",
                        page,
                    )
                };
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 {status}\r\n{extra}content-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
            });
        }
    });
    address
}

#[test]
#[ignore = "requires Chrome; a fetch clears a challenge once in a tab and reuses the cookie"]
fn fetch_clears_a_challenge_once_and_reuses_the_clearance() {
    let challenges = Arc::new(AtomicUsize::new(0));
    let mut tabs = Blocked::serving(challenge_fixture(
        challenges.clone(),
        Requests::default(),
        CHALLENGE,
    ));
    let page = tabs.page();
    let api = format!("{}/api/items", tabs.origin);

    let first = tabs.ok("fetch", json!({"pageId":page,"url":api}));
    assert_eq!(first["status"], 200, "{first}");
    assert_eq!(first["body"], r#"{"items":[1,2,3]}"#, "{first}");
    assert_eq!(first["clearance"]["vendor"], "cloudflare", "{first}");
    assert!(
        first["clearance"]["expires"].as_f64().unwrap() > 0.0,
        "{first}"
    );
    let challenged = challenges.load(Ordering::SeqCst);

    let second = tabs.ok("fetch", json!({"pageId":page,"url":api}));
    assert_eq!(second["status"], 200, "{second}");
    assert!(second.get("clearance").is_none(), "{second}");
    assert_eq!(challenges.load(Ordering::SeqCst), challenged);

    let open = tabs.ok("browser.tabs", json!({}));
    assert!(!open.to_string().contains("/api/items"), "{open}");

    tabs.ok("clear_cookies", json!({"pageId":page}));
    let refreshed = tabs.ok("fetch", json!({"pageId":page,"url":api}));
    assert_eq!(refreshed["status"], 200, "{refreshed}");
    assert_eq!(
        refreshed["clearance"]["vendor"], "cloudflare",
        "{refreshed}"
    );
}

#[test]
#[ignore = "requires Chrome; fetch --from sends from a hidden tab at that origin that loads nothing"]
fn fetch_from_a_page_sends_from_a_hidden_tab_at_its_origin() {
    let requests = Requests::default();
    let mut tabs = Blocked::serving(challenge_fixture(
        Arc::new(AtomicUsize::new(0)),
        requests.clone(),
        CHALLENGE,
    ));
    let blank = tabs.ok("browser.new_page", json!({"url":"about:blank"}))["pageId"]
        .as_str()
        .unwrap()
        .to_owned();
    let api = format!("{}/api/items", tabs.origin);
    let shop = format!("{}/shop?q=1", tabs.origin);

    let sent = tabs.ok("fetch", json!({"pageId":blank,"url":api,"from":shop}));
    assert_eq!(sent["status"], 200, "{sent}");
    assert_eq!(sent["clearance"]["vendor"], "cloudflare", "{sent}");
    let last = requests.lock().unwrap().last().cloned().unwrap();
    assert!(last.starts_with("get /api/items "), "{last}");
    assert!(
        last.contains(&format!("referer: {}", shop.to_ascii_lowercase())),
        "{last}"
    );
    assert!(last.contains("cf_clearance=passed"), "{last}");

    let unaddressed = tabs.ok("fetch", json!({"pageId":blank,"url":api}));
    assert_eq!(unaddressed["status"], 200, "{unaddressed}");
    let last = requests.lock().unwrap().last().cloned().unwrap();
    assert!(
        last.contains(&format!("referer: {}/\r\n", tabs.origin)),
        "{last}"
    );

    let loaded = requests.lock().unwrap().clone();
    assert!(
        !loaded
            .iter()
            .any(|head| head.starts_with("get / ") || head.starts_with("get /shop")),
        "{loaded:?}"
    );
    let open = tabs.ok("browser.tabs", json!({}));
    assert!(!open.to_string().contains(&tabs.origin), "{open}");
}

#[test]
#[ignore = "requires Chrome; a challenge page with its own title clears only once its cookie lands"]
fn fetch_waits_for_the_clearance_cookie_of_a_branded_challenge() {
    let challenges = Arc::new(AtomicUsize::new(0));
    let mut tabs = Blocked::serving(challenge_fixture(
        challenges,
        Requests::default(),
        SLOW_BRANDED_CHALLENGE,
    ));
    let page = tabs.page();
    let api = format!("{}/api/items", tabs.origin);

    let first = tabs.ok("fetch", json!({"pageId":page,"url":api}));
    assert_eq!(first["status"], 200, "{first}");
    assert_eq!(first["clearance"]["vendor"], "cloudflare", "{first}");
    assert!(
        first["clearance"]["elapsedMs"].as_u64().unwrap() >= 1500,
        "{first}"
    );
}

const HELD_CHALLENGE: &str = "<!doctype html><title>Just a moment...</title>\
    <iframe src='/challenges.cloudflare.com/turnstile'></iframe><script>let frames = 0;\
    const paint = () => { if (document.visibilityState === 'visible') frames++; \
    if (frames < 10) return requestAnimationFrame(paint); fetch('/ready').then(() => { \
    document.cookie = 'cf_clearance=passed; max-age=3600; path=/; SameSite=None; Secure'; \
    location.reload(); }) }; addEventListener('message', paint, { once: true })</script>";
const CHECKBOX: &str = "<!doctype html><input type=checkbox \
    onclick=\"if (event.isTrusted) parent.postMessage('clicked', '*')\">";

#[derive(Default)]
struct Clearing {
    begun: Mutex<Vec<String>>,
    changed: std::sync::Condvar,
    fetched: Mutex<Vec<String>>,
}

impl Clearing {
    fn wait_for(&self, together: usize, within: Duration) -> bool {
        !self
            .changed
            .wait_timeout_while(self.begun.lock().unwrap(), within, |begun| {
                begun.len() < together
            })
            .unwrap()
            .1
            .timed_out()
    }

    fn times_fetched(&self, path: &str) -> usize {
        let fetched = self.fetched.lock().unwrap();
        fetched.iter().filter(|fetched| *fetched == path).count()
    }
}

fn held_challenge_fixture(clearing: Arc<Clearing>, together: usize) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let clearing = clearing.clone();
            std::thread::spawn(move || {
                let mut request = [0u8; 8192];
                let read = std::io::Read::read(&mut stream, &mut request).unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..read]).to_ascii_lowercase();
                let header = |name: &str| {
                    head.lines()
                        .find_map(|line| line.strip_prefix(name))
                        .unwrap_or_default()
                        .to_owned()
                };
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let navigates = head.contains("sec-fetch-mode: navigate");
                if !navigates {
                    clearing.fetched.lock().unwrap().push(path.clone());
                }
                let moved = format!("location: http://two.localhost:{port}/api/moved\r\n");
                let (status, extra, body) = match path.as_str() {
                    "/ready" => {
                        if !clearing.wait_for(together, Duration::from_secs(60)) {
                            return;
                        }
                        ("200 OK", "", "ready")
                    }
                    "/challenges.cloudflare.com/turnstile" => ("200 OK", "", CHECKBOX),
                    "/moves" => ("302 Found", moved.as_str(), ""),
                    api if api.starts_with("/api") && !head.contains("cf_clearance=passed") => {
                        if navigates {
                            clearing.begun.lock().unwrap().push(header("host: "));
                            clearing.changed.notify_all();
                        }
                        (
                            "403 Forbidden",
                            "cf-mitigated: challenge\r\naccess-control-expose-headers: cf-mitigated\r\n",
                            HELD_CHALLENGE,
                        )
                    }
                    _ => ("200 OK", "", "<!doctype html><title>shop</title>"),
                };
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 {status}\r\n{extra}access-control-allow-origin: {}\r\naccess-control-allow-credentials: true\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        header("origin: "),
                        body.len()
                    )
                    .as_bytes(),
                );
            });
        }
    });
    port
}

fn send_together(tabs: &mut Blocked, urls: &[String]) -> Vec<u64> {
    let pages: Vec<String> = urls
        .iter()
        .map(|url| {
            let origin = url::Url::parse(url).unwrap().origin();
            let home = format!("{}/", origin.ascii_serialization());
            tabs.ok("browser.new_page", json!({"url":home}))["pageId"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    pages
        .iter()
        .zip(urls)
        .map(|(page, url)| tabs.send("fetch", json!({"pageId":page,"url":url})))
        .collect()
}

fn answer(tabs: &mut Blocked, id: u64) -> Value {
    tabs.inbox
        .take(&tabs.server, id, Duration::from_secs(120))
        .expect("a challenged fetch did not answer")
}

fn fetch_together(tabs: &mut Blocked, urls: &[String]) {
    for id in send_together(tabs, urls) {
        let reply = answer(tabs, id);
        assert_eq!(reply["result"]["status"], 200, "{reply}");
    }
}

fn wait_for_clearing_tabs(tabs: &mut Blocked, wanted: usize) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let open = tabs.ok("browser.tabs", json!({}));
        let clearing = open["tabs"].as_array().unwrap().iter();
        if clearing
            .filter(|tab| tab["url"].as_str().unwrap().contains("/api/"))
            .count()
            == wanted
        {
            return;
        }
        assert!(Instant::now() < deadline, "{open}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn clearances_at_once() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
}

#[test]
#[ignore = "requires Chrome; each site clears only once as many challenges are open as processors, and each needs a visible tab and a real click"]
fn challenges_of_different_sites_clear_together() {
    let clearing = Arc::new(Clearing::default());
    let port = held_challenge_fixture(clearing.clone(), clearances_at_once().min(3));
    let mut tabs = Blocked::current();
    let urls =
        ["one", "two", "three"].map(|site| format!("http://{site}.localhost:{port}/api/items"));
    fetch_together(&mut tabs, &urls);
    assert_eq!(clearing.begun.lock().unwrap().len(), 3);
    assert_eq!(clearing.times_fetched("/api/items"), 6);
    wait_for_clearing_tabs(&mut tabs, 0);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome; fetches challenged at once on one site share one clearance"]
fn a_site_clears_its_challenge_once_for_every_waiting_fetch() {
    let clearing = Arc::new(Clearing::default());
    let port = held_challenge_fixture(clearing.clone(), 1);
    let mut tabs = Blocked::current();
    let urls = [1, 2, 3].map(|item| format!("http://one.localhost:{port}/api/items/{item}"));
    fetch_together(&mut tabs, &urls);
    assert_eq!(clearing.begun.lock().unwrap().len(), 1);
    for item in 1..=3 {
        assert_eq!(clearing.times_fetched(&format!("/api/items/{item}")), 2);
    }
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome; a request redirected to a challenged site is sent once more, after the clearance"]
fn a_challenge_behind_a_redirect_sends_the_request_twice() {
    let clearing = Arc::new(Clearing::default());
    let port = held_challenge_fixture(clearing.clone(), 1);
    let mut tabs = Blocked::current();
    fetch_together(&mut tabs, &[format!("http://one.localhost:{port}/moves")]);
    assert_eq!(clearing.times_fetched("/moves"), 2);
    assert_eq!(
        *clearing.begun.lock().unwrap(),
        [format!("two.localhost:{port}")]
    );
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome; cancelling the fetch that clears a site closes its tab and the next fetch clears it"]
fn a_cancelled_clearance_closes_its_tab_and_hands_over_the_site() {
    let clearing = Arc::new(Clearing::default());
    let port = held_challenge_fixture(clearing.clone(), 2);
    let mut tabs = Blocked::current();
    let api = format!("http://one.localhost:{port}/api/items");
    let first = send_together(&mut tabs, std::slice::from_ref(&api))[0];
    wait_for_clearing_tabs(&mut tabs, 1);
    tabs.ok("requests.cancel", json!({"requestId":first}));
    let cancelled = answer(&mut tabs, first);
    assert_eq!(cancelled["error"]["code"], "Cancelled", "{cancelled}");
    wait_for_clearing_tabs(&mut tabs, 0);
    fetch_together(&mut tabs, &[api]);
    assert_eq!(clearing.begun.lock().unwrap().len(), 2);
    tabs.finish();
}

#[cfg(target_os = "linux")]
#[expect(unsafe_code, reason = "kill stops the browser this test started")]
#[test]
#[ignore = "requires Chrome; fetches that clear or wait for a challenge answer when Chrome dies"]
fn every_challenged_fetch_answers_when_chrome_dies() {
    let clearing = Arc::new(Clearing::default());
    let together = clearances_at_once().min(2);
    let port = held_challenge_fixture(clearing.clone(), 3);
    let mut tabs = Blocked::current();
    let urls =
        ["one", "one", "two"].map(|site| format!("http://{site}.localhost:{port}/api/items"));
    let sent = send_together(&mut tabs, &urls);
    assert!(clearing.wait_for(together, Duration::from_secs(60)));
    let pid = browser_pid(&tabs.root.path().join("profile")).unwrap();
    assert_eq!(unsafe { libc::kill(pid, libc::SIGKILL) }, 0);
    let died = Instant::now();
    for id in sent {
        let reply = answer(&mut tabs, id);
        assert!(reply.get("error").is_some(), "{reply}");
    }
    assert!(
        died.elapsed() < Duration::from_secs(25),
        "{:?}",
        died.elapsed()
    );
    tabs.finish();
}
