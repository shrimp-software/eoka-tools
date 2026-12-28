use super::surface::attached;
use super::EokaServer;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, DuplexStream, WriteHalf};
use tokio::sync::oneshot;

const TOGETHER: usize = 5;
const TABS_TOGETHER: usize = 2;

struct Site {
    origin: String,
    released: Arc<tokio::sync::Notify>,
    held: Arc<AtomicUsize>,
    alone: Arc<AtomicUsize>,
}

impl Site {
    async fn start() -> Self {
        Self::meeting(TOGETHER).await
    }

    async fn meeting(together: usize) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let gate = Arc::new(tokio::sync::Barrier::new(together));
        let released = Arc::new(tokio::sync::Notify::new());
        let held = Arc::new(AtomicUsize::new(0));
        let alone = Arc::new(AtomicUsize::new(0));
        let site = Self {
            origin,
            released: released.clone(),
            held: held.clone(),
            alone: alone.clone(),
        };
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (gate, released) = (gate.clone(), released.clone());
                let (held, alone) = (held.clone(), alone.clone());
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut chunk = [0u8; 1024];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        match stream.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => request.extend_from_slice(&chunk[..read]),
                        }
                    }
                    let request = String::from_utf8_lossy(&request).into_owned();
                    let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    if path.starts_with("/gate") {
                        let met = tokio::time::timeout(Duration::from_secs(4), gate.wait()).await;
                        alone.fetch_add(usize::from(met.is_err()), Ordering::SeqCst);
                    } else if path.starts_with("/held") {
                        held.fetch_add(1, Ordering::SeqCst);
                        released.notified().await;
                    } else if path.starts_with("/slow") {
                        tokio::time::sleep(Duration::from_millis(150)).await;
                    }
                    let mut cookie = String::new();
                    if let Some(session) = path.strip_prefix("/session/") {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        cookie = format!("Set-Cookie: session={session}; Path=/\r\n");
                    }
                    let sent = request
                        .lines()
                        .find(|line| line.to_ascii_lowercase().starts_with("cookie:"))
                        .unwrap_or_default();
                    let body =
                        format!("<!doctype html><title>t</title><p id=log>{path}</p><i>{sent}</i>");
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n{cookie}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });
        site
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.origin)
    }

    fn on(&self, host: &str, path: &str) -> String {
        self.url(path)
            .replace("127.0.0.1", &format!("{host}.localhost"))
    }

    async fn holds_a_request(&self) {
        while self.held.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

type Awaited = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Client {
    input: tokio::sync::Mutex<(u64, WriteHalf<DuplexStream>)>,
    awaited: Awaited,
}

impl Client {
    async fn connect(server: EokaServer) -> Self {
        let (output, input) = tokio::io::split(attached(server));
        let awaited = Awaited::default();
        let answers = awaited.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(output).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let reply: Value = serde_json::from_str(&line).unwrap();
                if let Some(id) = reply["id"].as_u64() {
                    let asked = answers.lock().unwrap().remove(&id);
                    let asked = asked.unwrap_or_else(|| panic!("{id} was answered twice"));
                    let _ = asked.send(reply);
                }
            }
        });
        let client = Self {
            input: tokio::sync::Mutex::new((0, input)),
            awaited,
        };
        let hello = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}});
        client.send("initialize", hello).await.await.unwrap();
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        client.write(&ready).await;
        client
    }

    async fn write(&self, message: &Value) {
        let mut input = self.input.lock().await;
        input
            .1
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn send(&self, method: &str, params: Value) -> oneshot::Receiver<Value> {
        let (answered, answer) = oneshot::channel();
        let mut input = self.input.lock().await;
        input.0 += 1;
        let id = input.0;
        self.awaited.lock().unwrap().insert(id, answered);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        input
            .1
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
        answer
    }

    async fn ask(&self, tool: &str, arguments: &Value) -> oneshot::Receiver<Value> {
        self.send("tools/call", json!({"name": tool, "arguments": arguments}))
            .await
    }
}

fn outcome(reply: &Value) -> (bool, String) {
    let result = &reply["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    (
        result.is_object() && result["isError"] != true,
        text.to_owned(),
    )
}

async fn answer(client: &Client, tool: &str, arguments: Value) -> (bool, String) {
    outcome(&client.ask(tool, &arguments).await.await.unwrap())
}

async fn done(client: &Client, tool: &str, arguments: Value) -> String {
    let (ok, reply) = answer(client, tool, arguments).await;
    assert!(ok, "{tool} failed: {reply}");
    reply
}

async fn soon(client: &Client, tool: &str, arguments: Value) -> String {
    tokio::time::timeout(Duration::from_secs(20), done(client, tool, arguments))
        .await
        .unwrap_or_else(|_| panic!("{tool} waited for a call it does not depend on"))
}

async fn together(client: &Client, calls: &[(&str, Value)]) -> Vec<(bool, String)> {
    let mut answers = Vec::new();
    for (tool, arguments) in calls {
        answers.push(client.ask(tool, arguments).await);
    }
    let mut replies = Vec::new();
    for answer in answers {
        replies.push(outcome(&answer.await.unwrap()));
    }
    replies
}

async fn current_tab(client: &Client) -> String {
    let tabs = done(client, "list_tabs", json!({})).await;
    tabs.lines()
        .find(|line| line.contains("] *"))
        .and_then(|line| line.split(&['[', ']'][..]).nth(1))
        .unwrap_or_else(|| panic!("no current tab in {tabs}"))
        .to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; fetches sent together reach the server together"]
async fn parallel_fetches_are_in_flight_at_the_same_time() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let calls: Vec<_> = (0..TOGETHER)
        .map(|k| ("fetch", json!({"url": site.url(&format!("/gate?k={k}"))})))
        .collect();
    let replies = together(&client, &calls).await;
    assert_eq!(site.alone.load(Ordering::SeqCst), 0, "a fetch ran alone");
    for (k, (ok, reply)) in replies.iter().enumerate() {
        assert!(*ok && reply.contains(&format!("k={k}<")), "{k}: {reply}");
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a fetch that changes the session keeps its place among all others"]
async fn a_post_keeps_its_cookies_in_order_with_fetches_on_every_tab() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/first")})).await;
    let first = current_tab(&client).await;
    done(&client, "new_tab", json!({"url": site.url("/second")})).await;
    let second = current_tab(&client).await;
    let on = |tab: &str| ("switch_tab", json!({"tab_id": tab}));
    let fetch =
        |method: &str, path: String| ("fetch", json!({"url": site.url(&path), "method": method}));
    for round in 0..3 {
        let calls = [
            on(&first),
            fetch("GET", format!("/session/visitor{round}")),
            on(&second),
            fetch("POST", format!("/session/member{round}")),
            on(&first),
            fetch("GET", "/account".into()),
        ];
        let replies = together(&client, &calls).await;
        let (ok, account) = replies.last().unwrap();
        assert!(
            *ok && account.contains(&format!("session=member{round}<")),
            "round {round}: {account}"
        );
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; calls sent together run in the order they were sent"]
async fn reads_sent_after_a_tab_change_see_the_new_tab() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    for round in 0..8 {
        let calls = [
            (
                "new_tab",
                json!({"url": site.url(&format!("/slow?{round}a"))}),
            ),
            ("page_text", json!({})),
            ("new_tab", json!({"url": site.url(&format!("/{round}b"))})),
            ("page_text", json!({})),
            ("page_info", json!({})),
        ];
        let replies = together(&client, &calls).await;
        let expected = [
            format!("{round}a"),
            format!("{round}a"),
            format!("{round}b"),
            format!("{round}b"),
            format!("{round}b"),
        ];
        for ((ok, reply), page) in replies.iter().zip(expected) {
            assert!(*ok && reply.contains(&page), "wanted {page}: {reply}");
        }
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a wait on one tab leaves the others usable"]
async fn a_call_that_waits_holds_only_its_own_tab() {
    let site = Site::start().await;
    let client = Arc::new(Client::connect(EokaServer::listing(false)).await);
    done(&client, "navigate", json!({"url": site.url("/first")})).await;
    let first = current_tab(&client).await;
    let slow = tokio::spawn({
        let (client, url) = (client.clone(), site.url("/held"));
        async move { done(&client, "fetch", json!({"url": url})).await }
    });
    site.holds_a_request().await;
    soon(&client, "new_tab", json!({"url": site.url("/second")})).await;
    soon(&client, "agent_observe", json!({})).await;
    soon(
        &client,
        "eval",
        json!({"code": "() => document.title = 'used'"}),
    )
    .await;
    let read = soon(&client, "page_text", json!({})).await;
    assert!(read.contains("/second"), "{read}");
    soon(&client, "switch_tab", json!({"tab_id": first})).await;
    let read = soon(&client, "page_text", json!({})).await;
    assert!(read.contains("/first"), "{read}");
    let behind = tokio::spawn({
        let client = client.clone();
        async move { done(&client, "eval", json!({"code": "() => location.pathname"})).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!slow.is_finished());
    assert!(!behind.is_finished(), "a script overtook a call on its tab");
    site.released.notify_waiters();
    assert!(slow.await.unwrap().contains("/held"));
    let read = behind.await.unwrap();
    assert!(read.contains("/first"), "{read}");
    done(&client, "close", json!({})).await;
}

fn run(code: &str) -> (&'static str, Value) {
    ("exec", json!({"code": code}))
}

const APPEARS: &str = "document.body.append(Object.assign(document.createElement('p'), {id: 'done', textContent: 'All done'}))";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; the call that satisfies a wait runs while the wait does"]
async fn the_call_sent_after_a_wait_can_satisfy_it() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(true)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    done(&client, "network_record_start", json!({})).await;
    let limit = 20_000;
    let asks = format!("fetch('{}')", site.url("/api"));
    let shows = format!("setTimeout(() => {APPEARS}, 300)");
    let cases = [
        (
            "wait_for_text",
            json!({"text": "All done", "timeout": limit}),
            run(&shows),
        ),
        (
            "wait",
            json!({"url": "#moved", "timeout": limit}),
            run("location.hash = 'moved'"),
        ),
        (
            "network_wait",
            json!({"pattern": "*/api", "timeout": limit}),
            run(&asks),
        ),
        (
            "wait_for_text",
            json!({"text": "/next", "timeout": limit}),
            ("navigate", json!({"url": site.url("/next")})),
        ),
    ];
    for (wait, arguments, act) in cases {
        let replies = together(&client, &[(wait, arguments.clone()), act]).await;
        for (ok, reply) in replies {
            assert!(ok, "{wait} {arguments}: {reply}");
        }
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a wait looks before the next call and a read after it waits"]
async fn a_wait_keeps_its_place_before_and_after_it() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(true)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    done(&client, "network_record_start", json!({})).await;
    let api = |k: usize| {
        run(&format!(
            "await fetch('{}')",
            site.url(&format!("/api?{k}"))
        ))
    };
    for round in 0..8 {
        let calls = [
            run(APPEARS),
            (
                "wait_for_text",
                json!({"text": "All done", "timeout": 20_000}),
            ),
            run("document.querySelector('#done').remove()"),
            (
                "wait_for_text",
                json!({"text": "All done", "timeout": 20_000}),
            ),
            run(&format!("setTimeout(() => {APPEARS}, 50)")),
            ("page_text", json!({})),
            run("document.querySelector('#done').remove()"),
            api(2 * round),
            (
                "network_wait",
                json!({"pattern": "*/api*", "timeout": 20_000}),
            ),
            api(2 * round + 1),
        ];
        let replies = together(&client, &calls).await;
        for (call, (ok, reply)) in calls.iter().zip(&replies) {
            assert!(ok, "round {round}: {call:?}: {reply}");
        }
        assert!(replies[5].1.contains("All done"), "{}", replies[5].1);
        let seen = &replies[8].1;
        assert!(
            seen.contains(&format!("/api?{}\"", 2 * round + 1)),
            "{seen}"
        );
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a hundred waits leave room for the call that satisfies them"]
async fn a_hundred_waits_end_with_the_one_call_they_wait_for() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let mut calls = vec![
        (
            "wait_for_text",
            json!({"text": "All done", "timeout": 60_000})
        );
        100
    ];
    calls.push(run(APPEARS));
    for (ok, reply) in together(&client, &calls).await {
        assert!(ok, "{reply}");
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a wait outlives tab changes and ends with a dialog or its browser"]
async fn a_wait_stays_on_its_tab_and_ends_with_a_dialog_or_a_lost_browser() {
    let site = Site::start().await;
    let server = EokaServer::listing(true);
    let client = Client::connect(server.clone()).await;
    done(&client, "navigate", json!({"url": site.url("/first")})).await;
    let first = current_tab(&client).await;
    let forever = json!({"text": "All done", "timeout": 60_000});
    let wait = client.ask("wait_for_text", &forever).await;
    soon(&client, "new_tab", json!({"url": site.url("/second")})).await;
    soon(&client, "exec", json!({"code": APPEARS})).await;
    soon(
        &client,
        "close_tab",
        json!({"tab_id": current_tab(&client).await}),
    )
    .await;
    soon(&client, "switch_tab", json!({"tab_id": first})).await;
    soon(&client, "exec", json!({"code": APPEARS})).await;
    let (ok, reply) = outcome(&wait.await.unwrap());
    assert!(ok, "{reply}");

    done(&client, "exec", json!({"code": "done.remove()"})).await;
    let wait = client.ask("wait_for_text", &forever).await;
    soon(
        &client,
        "exec",
        json!({"code": "setTimeout(() => alert('stop'), 50)"}),
    )
    .await;
    let (ok, reply) = outcome(&wait.await.unwrap());
    assert!(!ok && reply.contains("dialog_open"), "{reply}");
    soon(&client, "accept_dialog", json!({})).await;

    let page = server.engine.lock().await.current_page().unwrap();
    let wait = client.ask("wait_for_text", &forever).await;
    soon(&client, "exec", json!({"code": "1"})).await;
    let behind = client.ask("page_text", &json!({})).await;
    page.session().transport().close().await.unwrap();
    for lost in [wait, behind] {
        let (ok, reply) = outcome(&lost.await.unwrap());
        assert!(!ok, "{reply}");
    }
    done(&client, "close", json!({})).await;
}

fn called(function: &str, argument: &Value) -> (&'static str, Value) {
    (
        "eval",
        json!({"function": true, "code": function, "arguments": [argument]}),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; scripts that only fetch run together and everything else waits for them"]
async fn scripts_that_only_fetch_overlap_and_the_next_call_waits_for_all_of_them() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/first")})).await;
    let first = current_tab(&client).await;
    done(&client, "new_tab", json!({"url": site.url("/second")})).await;
    let second = current_tab(&client).await;
    let on = |tab: &str| ("switch_tab", json!({"tab_id": tab}));
    let evaluated = |(ok, reply): &(bool, String)| {
        assert!(*ok, "{reply}");
        serde_json::from_str::<Value>(reply).unwrap()["data"].clone()
    };

    let gate = "async url => (await fetch(url)).status";
    let calls: Vec<_> = (0..TOGETHER)
        .map(|k| called(gate, &json!(site.url(&format!("/gate?{k}")))))
        .collect();
    for reply in together(&client, &calls).await {
        assert_eq!(evaluated(&reply), 200);
    }
    assert_eq!(site.alone.load(Ordering::SeqCst), 0, "a script ran alone");

    let slow = "async url => { await fetch(url); return Date.now(); }";
    let now = ("eval", json!({"code": "() => Date.now()"}));
    for next in [
        now.clone(),
        called("(url) => Date.now()", &json!("")),
        ("page_text", json!({})),
    ] {
        let mut calls = vec![on(&first)];
        calls.extend((0..4).map(|_| called(slow, &json!(site.url("/slow")))));
        calls.push(on(&second));
        calls.push(next.clone());
        calls.push(now.clone());
        let replies = together(&client, &calls).await;
        let ended = replies[1..5]
            .iter()
            .map(|reply| evaluated(reply).as_i64().unwrap())
            .max()
            .unwrap();
        let begun = &replies[if next.0 == "eval" { 6 } else { 7 }];
        let begun = evaluated(begun).as_i64().unwrap();
        assert!(
            begun + 20 >= ended,
            "{next:?} ran {} ms early",
            ended - begun
        );
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; scripts that touch the page keep one at a time"]
async fn scripts_that_change_the_page_after_an_await_never_mix() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/first")})).await;
    let opens_and_reads = "async n => {
        await new Promise(done => setTimeout(done, 10 * (4 - n)));
        document.querySelector('#log').textContent = n;
        await new Promise(done => setTimeout(done, 40));
        return Number(document.querySelector('#log').textContent);
    }";
    let counts = "async n => {
        const before = globalThis.total ?? 0;
        await new Promise(done => setTimeout(done, 10));
        return globalThis.total = before + n;
    }";
    let calls: Vec<_> = (0..4).map(|n| called(opens_and_reads, &json!(n))).collect();
    for (n, (ok, reply)) in together(&client, &calls).await.iter().enumerate() {
        assert!(
            *ok && reply.contains(&format!("\"data\":{n}}}")),
            "{n}: {reply}"
        );
    }
    let calls = vec![called(counts, &json!(1)); 4];
    for (n, (ok, reply)) in together(&client, &calls).await.iter().enumerate() {
        let total = n + 1;
        assert!(
            *ok && reply.contains(&format!("\"data\":{total}}}")),
            "{total}: {reply}"
        );
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; close waits for the calls sent before it"]
async fn close_sent_behind_running_calls_waits_for_them() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let calls = [
        ("fetch", json!({"url": site.url("/slow?1")})),
        ("fetch", json!({"url": site.url("/slow?2")})),
        ("wait_ms", json!({"ms": 200})),
        ("close", json!({})),
        ("page_text", json!({})),
    ];
    let replies = together(&client, &calls).await;
    for (ok, reply) in &replies[..4] {
        assert!(*ok, "{reply}");
    }
    assert!(!replies[4].0, "{}", replies[4].1);
    assert!(replies[4].1.contains("No tab open"), "{}", replies[4].1);
    done(&client, "close", json!({})).await;
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

fn mixed_calls(site: &Site, tabs: &[String], seed: u64) -> Vec<(&'static str, Value)> {
    let mut random = Random(seed);
    (0..40)
        .map(|step| match random.below(9) {
            0..=2 => {
                let tab = &tabs[random.below(tabs.len() as u64) as usize];
                ("switch_tab", json!({"tab_id": tab}))
            }
            3 => ("fetch", json!({"url": site.url(&format!("/slow?{step}"))})),
            4 => ("page_text", json!({})),
            5 => ("wait_for_text", json!({"text": "/tab", "timeout": 5000})),
            6 => (
                "local_storage_get",
                json!({"key": "never set"}),
            ),
            _ => (
                "eval",
                json!({"code": format!("() => {{ document.querySelector('#log').textContent += ' {step}'; return document.querySelector('#log').textContent }}")}),
            ),
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; random parallel calls answer as if sent one by one"]
async fn random_parallel_calls_answer_like_serial_calls() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": site.url("/tab0")})).await;
    let mut tabs = vec![current_tab(&client).await];
    for tab in 1..4 {
        let url = site.url(&format!("/tab{tab}"));
        done(&client, "new_tab", json!({"url": url})).await;
        tabs.push(current_tab(&client).await);
    }
    for seed in [7, 77, 777] {
        let calls = mixed_calls(&site, &tabs, seed);
        let mut runs = Vec::new();
        for parallel in [false, true] {
            for (index, tab) in tabs.iter().enumerate() {
                done(&client, "switch_tab", json!({"tab_id": tab})).await;
                let reset = format!(
                    "() => {{ document.querySelector('#log').textContent = '/tab{index}' }}"
                );
                done(&client, "exec", json!({"code": reset})).await;
            }
            let replies = if parallel {
                together(&client, &calls).await
            } else {
                let mut replies = Vec::new();
                for (tool, arguments) in &calls {
                    replies.push(answer(&client, tool, arguments.clone()).await);
                }
                replies
            };
            runs.push(replies);
        }
        for (step, (serial, parallel)) in runs[0].iter().zip(&runs[1]).enumerate() {
            if calls[step].0 == "fetch" {
                assert!(parallel.0 && parallel.1.contains(&format!("/slow?{step}<")));
            } else {
                assert_eq!(serial, parallel, "seed {seed}, {step}: {:?}", calls[step]);
            }
        }
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; pages opened together load together"]
async fn new_tabs_sent_together_load_at_the_same_time() {
    let site = Site::meeting(TABS_TOGETHER).await;
    let client = Client::connect(EokaServer::listing(false)).await;
    let calls: Vec<_> = (0..TABS_TOGETHER)
        .map(|k| {
            let url = site.on(&format!("s{k}"), &format!("/gate?k={k}"));
            ("new_tab", json!({"url": url}))
        })
        .collect();
    let replies = together(&client, &calls).await;
    assert_eq!(site.alone.load(Ordering::SeqCst), 0, "a page loaded alone");
    for (k, (ok, reply)) in replies.iter().enumerate() {
        assert!(*ok && reply.contains(&format!("k={k}\n")), "{k}: {reply}");
    }
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; tabs of one site see each other's cookies as if opened one by one"]
async fn new_tabs_of_one_site_keep_their_cookies_in_order() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(false)).await;
    let open = |host: &str, path: &str| ("new_tab", json!({"url": site.on(host, path)}));
    for round in 0..3 {
        let calls = [
            open("shop", &format!("/session/visitor{round}")),
            open("other", "/slow"),
            open("shop", &format!("/session/member{round}")),
            open("shop", "/account"),
            ("page_text", json!({})),
        ];
        let replies = together(&client, &calls).await;
        let (ok, account) = &replies[4];
        assert!(
            *ok && account.contains(&format!("session=member{round}")),
            "round {round}: {account}"
        );
    }
    done(&client, "close", json!({})).await;
}

fn without_tab_ids(reply: &str) -> String {
    reply
        .split('[')
        .map(|part| part.split_once(']').map_or(part, |(_, rest)| rest))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; tabs opened together leave the session as if opened one by one"]
async fn new_tabs_sent_together_answer_and_record_like_serial_ones() {
    let site = Site::start().await;
    let closed = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let nowhere = format!("http://{closed}/");
    let open = |host: &str, path: &str| ("new_tab", json!({"url": site.on(host, path)}));
    let calls = [
        open("a", "/slow?first"),
        open("b", "/second"),
        ("new_tab", json!({"url": nowhere})),
        ("new_tab", json!({"url": "example.test"})),
        ("new_tab", json!({"url": "file:///etc/hostname"})),
        ("new_tab", json!({"url": "example.test", "bogus": 1})),
        ("page_info", json!({})),
        open("c", "/slow?third"),
        ("new_tab", json!({"url": nowhere})),
        ("page_text", json!({})),
        ("new_tab", json!({})),
        open("d", "/fourth"),
        ("page_info", json!({})),
        ("list_tabs", json!({})),
        ("script_show", json!({})),
    ];
    let mut runs = Vec::new();
    for parallel in [false, true] {
        let client = Client::connect(EokaServer::listing(false)).await;
        done(&client, "navigate", json!({"url": site.url("/start")})).await;
        let replies = if parallel {
            together(&client, &calls).await
        } else {
            let mut replies = Vec::new();
            for (tool, arguments) in &calls {
                replies.push(answer(&client, tool, arguments.clone()).await);
            }
            replies
        };
        done(&client, "close", json!({})).await;
        runs.push(replies);
    }
    for (step, (serial, parallel)) in runs[0].iter().zip(&runs[1]).enumerate() {
        assert_eq!(serial.0, parallel.0, "{step}: {} {}", serial.1, parallel.1);
        if calls[step].0 == "list_tabs" {
            let sorted = |reply: &str| {
                let reply = without_tab_ids(reply);
                let mut lines: Vec<String> = reply.lines().map(str::to_owned).collect();
                lines.sort();
                lines
            };
            assert_eq!(sorted(&serial.1), sorted(&parallel.1));
        } else {
            assert_eq!(
                without_tab_ids(&serial.1),
                without_tab_ids(&parallel.1),
                "{step}: {:?}",
                calls[step]
            );
        }
    }
    assert!(runs[1][6].1.contains("/second"), "{}", runs[1][6].1);
    assert!(runs[1][9].1.contains("/slow?third"), "{}", runs[1][9].1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; a network recording still sees every first load"]
async fn new_tabs_sent_together_are_all_recorded() {
    let site = Site::start().await;
    let client = Client::connect(EokaServer::listing(true)).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let open = |k: usize| ("new_tab", json!({"url": site.url(&format!("/slow?{k}"))}));
    let calls = [
        ("network_record_start", json!({})),
        open(0),
        open(1),
        open(2),
        ("network_log", json!({"compact": true})),
    ];
    let replies = together(&client, &calls).await;
    for k in 0..3 {
        let log = &replies[4].1;
        assert!(log.contains(&format!("/slow?{k}")), "{k} is missing: {log}");
    }
    done(&client, "close", json!({})).await;
}

async fn held_loads(site: &Site, client: &Client) -> Vec<oneshot::Receiver<Value>> {
    let mut loads = Vec::new();
    for k in 0..TABS_TOGETHER {
        let url = site.on(&format!("s{k}"), "/held");
        loads.push(client.ask("new_tab", &json!({"url": url})).await);
    }
    while site.held.load(Ordering::SeqCst) < TABS_TOGETHER {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    loads
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; losing Chrome ends every load and the next one relaunches"]
async fn losing_chrome_ends_every_tab_load() {
    let site = Site::start().await;
    let server = EokaServer::listing(false);
    let client = Client::connect(server.clone()).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let page = server.engine.lock().await.current_page().unwrap();
    let loads = held_loads(&site, &client).await;
    page.session().transport().close().await.unwrap();
    for load in loads {
        let (ok, reply) = outcome(&load.await.unwrap());
        assert!(!ok, "{reply}");
        assert_eq!(reply.matches("Chrome exited").count(), 1, "{reply}");
    }
    done(&client, "new_tab", json!({"url": site.url("/again")})).await;
    let read = done(&client, "page_text", json!({})).await;
    assert!(read.contains("/again"), "{read}");
    done(&client, "close", json!({})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires Chrome; stopping the server ends the loads and closes the browser"]
async fn stopping_the_server_ends_every_tab_load() {
    let site = Site::start().await;
    let server = EokaServer::listing(false);
    let client = Client::connect(server.clone()).await;
    done(&client, "navigate", json!({"url": site.url("/start")})).await;
    let page = server.engine.lock().await.current_page().unwrap();
    let loads = held_loads(&site, &client).await;
    let stopped = super::cleanup_browser(&server.engine, &server.lanes);
    let _closed = tokio::time::timeout(Duration::from_secs(20), stopped)
        .await
        .expect("the server stops without waiting for the loads");
    for load in loads {
        let (ok, reply) = outcome(&load.await.unwrap());
        assert!(!ok && reply.contains("shutting_down"), "{reply}");
    }
    assert!(page.session().transport().is_closed());
    assert!(!server.engine.lock().await.is_open());
}
