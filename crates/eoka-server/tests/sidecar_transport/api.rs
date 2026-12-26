use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};

use crate::support::*;

const WITHIN: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Shop {
    issued: usize,
    valid: HashSet<String>,
    single_use: bool,
    loads: usize,
    token_reads: usize,
    waiting: usize,
    accepted: usize,
    refuses: bool,
    sent: HashMap<String, usize>,
    open: bool,
}

#[derive(Default)]
struct Site {
    shop: Mutex<Shop>,
    changed: Condvar,
}

impl Site {
    fn change<T>(&self, change: impl FnOnce(&mut Shop) -> T) -> T {
        let result = change(&mut self.shop.lock().unwrap());
        self.changed.notify_all();
        result
    }

    fn waits_for(&self, what: &str, ready: impl Fn(&Shop) -> bool) {
        let (shop, waited) = self
            .changed
            .wait_timeout_while(self.shop.lock().unwrap(), WITHIN, |shop| !ready(shop))
            .unwrap();
        assert!(
            !waited.timed_out(),
            "{what}; {} calls are waiting",
            shop.waiting
        );
    }

    fn expire_tokens(&self) {
        self.change(|shop| shop.valid.clear());
    }

    fn token(shop: &mut Shop) -> String {
        if !shop.single_use {
            if let Some(token) = shop.valid.iter().next() {
                return token.clone();
            }
        }
        shop.issued += 1;
        let token = format!("token-{}", shop.issued);
        shop.valid.insert(token.clone());
        token
    }

    fn page(&self, navigates: bool) -> String {
        let token = self.change(|shop| {
            if navigates {
                shop.loads += 1;
            } else {
                shop.token_reads += 1;
            }
            Self::token(shop)
        });
        format!(
            "<!doctype html><title>shop</title><meta name=csrf content={token}>\
             <script>localStorage.setItem('key','{token}')</script>"
        )
    }

    fn call(&self, target: &str, sent: &str) -> (&'static str, String) {
        self.change(|shop| {
            shop.waiting += 1;
            *shop.sent.entry(target.to_owned()).or_default() += 1;
        });
        drop(
            self.changed
                .wait_timeout_while(self.shop.lock().unwrap(), WITHIN, |shop| !shop.open)
                .unwrap(),
        );
        let accepted = self.change(|shop| {
            shop.waiting -= 1;
            let accepted = !shop.refuses && shop.valid.contains(sent);
            if accepted {
                shop.accepted += 1;
                if shop.single_use {
                    shop.valid.remove(sent);
                }
            }
            accepted
        });
        if accepted {
            ("200 OK", json!({"token":sent}).to_string())
        } else {
            ("403 Forbidden", "{}".into())
        }
    }

    fn serve(self: &Arc<Self>) -> std::net::SocketAddr {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let site = self.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let site = site.clone();
                std::thread::spawn(move || {
                    let mut request = [0u8; 8192];
                    let read = std::io::Read::read(&mut stream, &mut request).unwrap_or(0);
                    let head = String::from_utf8_lossy(&request[..read]).to_ascii_lowercase();
                    let header = |name: &str| {
                        head.lines()
                            .find_map(|line| line.strip_prefix(&format!("{name}: ")))
                            .unwrap_or_default()
                            .to_owned()
                    };
                    let target = head.split_whitespace().nth(1).unwrap_or_default();
                    let (status, kind, body) = if target.starts_with("/api") {
                        let (status, body) = site.call(target, &header("x-csrf"));
                        (status, "application/json", body)
                    } else if target.starts_with("/shop") {
                        let navigates = header("sec-fetch-mode") == "navigate";
                        ("200 OK", "text/html", site.page(navigates))
                    } else {
                        ("200 OK", "text/html", BUTTON.to_owned())
                    };
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    );
                });
            }
        });
        address
    }
}

const BUTTON: &str = "<!doctype html><title>elsewhere</title>\
    <button id=go onclick=\"document.getElementById('status').textContent='clicked'\">Go</button>\
    <p id=status></p>";

struct Calls {
    tabs: Blocked,
    site: Arc<Site>,
    pages: Vec<String>,
}

impl Calls {
    fn start(source: &str, pages: usize) -> Self {
        Self::sending("GET", source, pages)
    }

    fn sending(method: &str, source: &str, pages: usize) -> Self {
        let site = Arc::new(Site::default());
        let mut tabs = Blocked::serving(site.serve());
        let origin = tabs.origin.clone();
        let library = tabs.root.path().join("state/apis");
        std::fs::create_dir_all(&library).unwrap();
        std::fs::write(
            library.join("shop.yaml"),
            format!(
                "name: shop\nsite: {origin}\npage: {origin}/shop\nendpoints:\n  items:\n    method: {method}\n    path: /api/items\n    params:\n      id: {{in: query, type: integer, default: 0}}\n    tokens:\n      - in: header\n        name: x-csrf\n        from: {source}\n"
            ),
        )
        .unwrap();
        let pages = (0..pages)
            .map(|_| {
                tabs.ok("browser.new_page", json!({}))["pageId"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        Self { tabs, site, pages }
    }

    fn send(&mut self) -> Vec<u64> {
        self.pages
            .clone()
            .iter()
            .enumerate()
            .map(|(id, page)| {
                self.tabs.send(
                    "api.call",
                    json!({"pageId":page,"name":"shop","endpoint":"items","args":{"id":id}}),
                )
            })
            .collect()
    }

    fn replies(&mut self, sent: &[u64]) -> Vec<Value> {
        sent.iter()
            .map(|id| {
                self.tabs
                    .inbox
                    .take(&self.tabs.server, *id, WITHIN)
                    .expect("an api call did not answer")
            })
            .collect()
    }

    fn warm(&mut self) {
        self.site.change(|shop| shop.open = true);
        let sent = self.send();
        for reply in self.replies(&sent) {
            assert_eq!(reply["result"]["status"], 200, "{reply}");
        }
        self.site.change(|shop| shop.open = false);
    }

    fn site_tabs(&mut self) -> usize {
        let tabs = self.tabs.ok("browser.tabs", json!({}));
        tabs["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|tab| tab["url"].as_str().unwrap().ends_with("/shop"))
            .count()
    }
}

const META: &str = "{kind: meta, name: csrf}";
const STORAGE: &str = "{kind: storage, name: key}";

#[test]
#[ignore = "requires Chrome"]
fn api_calls_on_different_pages_run_together_and_block_no_click() {
    let mut calls = Calls::start(META, 4);
    let elsewhere = calls.tabs.page();
    let sent = calls.send();
    let site = calls.site.clone();
    site.waits_for("four api calls never overlapped", |shop| shop.waiting == 4);
    let clicked = calls.tabs.ok(
        "click",
        json!({"pageId":elsewhere,"target":"css:#go","expect":shows("#status", "clicked"),"timeout_ms":5000}),
    );
    assert_eq!(clicked["outcome"], "verified_complete", "{clicked}");
    site.change(|shop| {
        assert_eq!((shop.waiting, shop.token_reads, shop.loads), (4, 1, 0));
        shop.open = true;
    });
    for reply in calls.replies(&sent) {
        assert_eq!(reply["result"]["status"], 200, "{reply}");
        assert!(reply["result"].get("refreshed").is_none(), "{reply}");
    }
    calls.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn calls_refused_together_reload_the_page_once() {
    let mut calls = Calls::start(META, 4);
    calls.warm();
    calls.site.expire_tokens();
    let sent = calls.send();
    let site = calls.site.clone();
    site.waits_for("four api calls never overlapped", |shop| shop.waiting == 4);
    site.change(|shop| shop.open = true);
    for reply in calls.replies(&sent) {
        assert_eq!(reply["result"]["status"], 200, "{reply}");
        assert_eq!(reply["result"]["data"]["token"], "token-2", "{reply}");
        assert_eq!(reply["result"]["refreshed"], true, "{reply}");
    }
    site.change(|shop| assert_eq!((shop.loads, shop.token_reads), (1, 5)));
    calls.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_call_that_stays_refused_is_sent_twice() {
    for (method, source) in [("POST", META), ("POST", STORAGE), ("GET", META)] {
        let mut calls = Calls::sending(method, source, 4);
        calls.warm();
        let site = calls.site.clone();
        site.change(|shop| {
            shop.refuses = true;
            shop.sent.clear();
        });
        let sent = calls.send();
        site.waits_for("four api calls never overlapped", |shop| shop.waiting == 4);
        site.change(|shop| shop.open = true);
        for reply in calls.replies(&sent) {
            assert_eq!(
                reply["error"]["data"]["detail"]["code"], "api_refused",
                "{reply}"
            );
        }
        site.change(|shop| {
            let mut times: Vec<_> = shop.sent.values().copied().collect();
            times.sort_unstable();
            assert_eq!(times, [2; 4], "{method} {source}: {:?}", shop.sent);
        });
        calls.tabs.finish();
    }
}

#[test]
#[ignore = "requires Chrome"]
fn a_tab_opened_by_a_call_joins_the_network_recording() {
    let mut calls = Calls::start(STORAGE, 1);
    calls.site.change(|shop| shop.open = true);
    let page = calls.pages[0].clone();
    let on_page = |extra: Value| {
        let mut arguments = json!({"pageId":page});
        arguments
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        arguments
    };
    calls.tabs.ok("network.record.start", on_page(json!({})));
    let sent = calls.send();
    assert_eq!(calls.replies(&sent)[0]["result"]["status"], 200);
    calls.tabs.ok("network.record.status", on_page(json!({})));
    let tabs = calls.tabs.ok("browser.tabs", json!({}));
    let opened = tabs["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tab| tab["url"].as_str().unwrap().ends_with("/shop"))
        .unwrap()["id"]
        .clone();
    calls.tabs.ok(
        "eval",
        json!({"pageId":opened,"code":"() => fetch('/from-opened-tab').then(() => 1)"}),
    );
    calls.tabs.ok(
        "network.wait",
        on_page(json!({"pattern":"/from-opened-tab","include_existing":true,"timeout":5000})),
    );
    calls.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn calls_with_single_use_tokens_all_get_through() {
    for source in [META, STORAGE] {
        single_use_tokens_get_through(source);
    }
}

fn single_use_tokens_get_through(source: &str) {
    let mut calls = Calls::start(source, 4);
    calls.site.change(|shop| {
        shop.single_use = true;
        shop.open = true;
    });
    for _ in 0..2 {
        let sent = calls.send();
        for reply in calls.replies(&sent) {
            assert_eq!(reply["result"]["status"], 200, "{reply}");
        }
    }
    calls.site.change(|shop| assert_eq!(shop.accepted, 8));
    calls.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn calls_that_read_storage_open_one_tab_of_the_site() {
    let mut calls = Calls::start(STORAGE, 4);
    calls.warm();
    calls.warm();
    calls.site.change(|shop| assert_eq!(shop.loads, 1));
    assert_eq!(calls.site_tabs(), 1);
    calls.tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn closing_a_page_leaves_calls_on_other_pages_running() {
    let mut calls = Calls::start(META, 3);
    let sent = calls.send();
    let site = calls.site.clone();
    site.waits_for("three api calls never overlapped", |shop| shop.waiting == 3);
    let extra = calls.tabs.page();
    calls.tabs.ok("browser.close_tab", json!({"pageId":extra}));
    site.change(|shop| shop.open = true);
    for reply in calls.replies(&sent) {
        assert_eq!(reply["result"]["status"], 200, "{reply}");
    }
    calls.tabs.finish();
}

#[cfg(target_os = "linux")]
#[expect(unsafe_code, reason = "kills the Chrome this test launched")]
#[test]
#[ignore = "requires Chrome"]
fn losing_the_browser_answers_every_running_api_call() {
    let mut calls = Calls::start(META, 3);
    let sent = calls.send();
    let site = calls.site.clone();
    site.waits_for("three api calls never overlapped", |shop| shop.waiting == 3);
    let pid = browser_pid(&calls.tabs.root.path().join("profile")).unwrap();
    assert_eq!(unsafe { libc::kill(pid, libc::SIGKILL) }, 0);
    for reply in calls.replies(&sent) {
        assert_eq!(
            reply["error"]["data"]["detail"]["code"], "browser_lost",
            "{reply}"
        );
    }
    let page = calls.pages[0].clone();
    let (after, _) = calls.tabs.call(
        "api.call",
        json!({"pageId":page,"name":"shop","endpoint":"items","args":{}}),
    );
    assert_eq!(
        after["error"]["data"]["detail"]["code"], "browser_lost",
        "{after}"
    );
}
