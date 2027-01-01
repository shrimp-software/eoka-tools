use crate::support::*;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

const PAGE: &str = "<!doctype html><title>fixture</title><h1>Overlap</h1>\
    <button id=go onclick=\"document.getElementById('s').textContent='clicked'\">Go</button>\
    <p id=s>idle</p>";
const WITHIN: Duration = Duration::from_secs(20);

#[derive(Clone, Default)]
struct Traffic {
    active: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
}

impl Traffic {
    fn arrived(&self, count: usize) {
        let deadline = Instant::now() + WITHIN;
        while self.active.load(Ordering::SeqCst) < count {
            assert!(
                Instant::now() < deadline,
                "{count} requests never overlapped"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn overlapping() -> (Blocked, Traffic, String) {
    let traffic = Traffic::default();
    let seen = traffic.clone();
    let fixture = serve(move |path| {
        let pause = match path.split('?').next().unwrap_or_default() {
            "/slow" => 600,
            "/hang" => 600_000,
            _ => return ("text/html", PAGE.into()),
        };
        let active = seen.active.fetch_add(1, Ordering::SeqCst) + 1;
        seen.peak.fetch_max(active, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(pause));
        seen.active.fetch_sub(1, Ordering::SeqCst);
        ("text/plain", path.to_owned())
    });
    let mut tabs = Blocked::serving(fixture);
    let page = tabs.page();
    tabs.ok("wait", json!({"pageId":page,"selector":"#s"}));
    (tabs, traffic, page)
}

fn fetches(tabs: &mut Blocked, page: &str, path: &str, count: usize) -> Vec<u64> {
    (0..count)
        .map(|index| {
            let url = format!("{}{path}?{index}", tabs.origin);
            tabs.send("fetch", json!({"pageId":page,"url":url}))
        })
        .collect()
}

fn answer(tabs: &mut Blocked, id: u64) -> Value {
    tabs.inbox
        .take(&tabs.server, id, WITHIN)
        .unwrap_or_else(|| panic!("request {id} did not answer"))
}

#[test]
#[ignore = "requires Chrome"]
fn fetches_and_reads_of_one_page_overlap_and_keep_their_place_around_a_change() {
    let (mut tabs, traffic, page) = overlapping();
    let before = fetches(&mut tabs, &page, "/slow", 5);
    let read = json!({"pageId":page,"selector":"#s"});
    let early = tabs.send("get_text", read.clone());
    let click = tabs.send(
        "click",
        json!({"pageId":page,"target":"css:#go","expect":shows("#s", "clicked")}),
    );
    let late = tabs.send("get_text", read);
    let after = fetches(&mut tabs, &page, "/slow", 3);
    traffic.arrived(5);
    assert_eq!(answer(&mut tabs, early)["result"], "idle");
    assert!(
        before.iter().all(|id| !tabs.inbox.held.contains_key(id)),
        "the read waited for the fetches"
    );
    for (index, id) in before.into_iter().enumerate() {
        let reply = answer(&mut tabs, id);
        assert_eq!(reply["result"]["body"], format!("/slow?{index}"), "{reply}");
    }
    let clicked = answer(&mut tabs, click);
    assert_eq!(
        clicked["result"]["outcome"], "verified_complete",
        "{clicked}"
    );
    assert_eq!(answer(&mut tabs, late)["result"], "clicked");
    for id in after {
        assert_eq!(answer(&mut tabs, id)["result"]["status"], 200);
    }
    assert_eq!(traffic.peak.load(Ordering::SeqCst), 5);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_dialog_ends_every_overlapping_call_and_clearing_it_frees_the_page() {
    let (mut tabs, traffic, page) = overlapping();
    tabs.ok(
        "exec",
        json!({"pageId":page,"function":true,"code":"()=>{setTimeout(()=>alert('are you sure?'),1500)}"}),
    );
    let running = fetches(&mut tabs, &page, "/hang", 4);
    let queued = tabs.send("emulate", json!({"pageId":page,"reset":true}));
    traffic.arrived(4);
    for id in running {
        assert_dialog_open(&answer(&mut tabs, id), "fetch");
    }
    let (dismissed, elapsed) = tabs.call("dialog.dismiss", json!({"pageId":page}));
    assert_eq!(dismissed["result"], "Dialog dismissed", "{dismissed}");
    assert!(elapsed < QUICK, "{elapsed:?}");
    assert!(answer(&mut tabs, queued).get("result").is_some());
    tabs.title(&page, QUICK);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn cancelling_overlapping_fetches_ends_only_those_and_lets_the_page_move_on() {
    let (mut tabs, traffic, page) = overlapping();
    let abandoned = fetches(&mut tabs, &page, "/hang", 2);
    let kept = fetches(&mut tabs, &page, "/slow", 1)[0];
    let click = tabs.send(
        "click",
        json!({"pageId":page,"target":"css:#go","expect":shows("#s", "clicked")}),
    );
    traffic.arrived(3);
    for id in &abandoned {
        tabs.ok("requests.cancel", json!({"requestId":id}));
        assert_eq!(answer(&mut tabs, *id)["error"]["code"], "Cancelled");
    }
    assert_eq!(answer(&mut tabs, kept)["result"]["status"], 200);
    assert_eq!(
        answer(&mut tabs, click)["result"]["outcome"],
        "verified_complete"
    );
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_navigation_the_page_starts_ends_overlapping_fetches_and_the_page_answers_again() {
    let (mut tabs, traffic, page) = overlapping();
    tabs.ok(
        "exec",
        json!({"pageId":page,"function":true,"code":"()=>{setTimeout(()=>{location.href='/next'},1500)}"}),
    );
    let running = fetches(&mut tabs, &page, "/hang", 4);
    let queued = tabs.send("info", json!({"pageId":page}));
    traffic.arrived(4);
    for id in running {
        let reply = answer(&mut tabs, id);
        assert_eq!(
            reply["error"]["data"]["detail"]["code"], "fetch_failed",
            "{reply}"
        );
    }
    assert_eq!(answer(&mut tabs, queued)["result"]["title"], "fixture");
    let info = tabs.ok("info", json!({"pageId":page}));
    assert!(info["url"].as_str().unwrap().ends_with("/next"), "{info}");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_full_pipeline_of_overlapping_calls_is_answered_and_shutdown_ends_what_is_left() {
    let (mut tabs, traffic, page) = overlapping();
    let running = fetches(&mut tabs, &page, "/hang", 3);
    let reads: Vec<u64> = (running.len()..MAX_IN_FLIGHT)
        .map(|_| tabs.send("info", json!({"pageId":page})))
        .collect();
    let mut answered = 0;
    for id in reads {
        let reply = answer(&mut tabs, id);
        assert_eq!(reply["result"]["title"], "fixture", "{reply}");
        answered += 1;
    }
    assert_eq!(answered, MAX_IN_FLIGHT - 3);
    let click = tabs.send("click", json!({"pageId":page,"target":"css:#go"}));
    let more = fetches(&mut tabs, &page, "/hang", MAX_IN_FLIGHT - 4);
    let refused = tabs.send("info", json!({"pageId":page}));
    assert_eq!(answer(&mut tabs, refused)["error"]["code"], "ServerBusy");
    traffic.arrived(3);
    let started = Instant::now();
    let shutdown = tabs.send("server.shutdown", json!({}));
    for id in running {
        assert_eq!(answer(&mut tabs, id)["error"]["code"], "Cancelled");
    }
    for id in more.into_iter().chain([click]) {
        assert_eq!(answer(&mut tabs, id)["error"]["code"], "ShuttingDown");
    }
    assert_eq!(answer(&mut tabs, shutdown)["result"], json!({}));
    assert!(started.elapsed() < Duration::from_secs(10));
    tabs.server.exit();
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires Chrome"]
fn losing_chrome_ends_every_overlapping_call_at_once() {
    let (mut tabs, traffic, page) = overlapping();
    let running = fetches(&mut tabs, &page, "/hang", 4);
    let queued = [
        tabs.send("emulate", json!({"pageId":page,"reset":true})),
        tabs.send("info", json!({"pageId":page})),
    ];
    traffic.arrived(4);
    let chrome = browser_pid(&tabs.root.path().join("profile")).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &chrome.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let started = Instant::now();
    for id in running.into_iter().chain(queued) {
        let reply = answer(&mut tabs, id);
        assert_eq!(
            reply["error"]["data"]["detail"]["code"], "browser_lost",
            "{reply}"
        );
        let told = reply["error"]["data"]["detail"].to_string();
        assert!(told.contains("launch or connect a new one"), "{told}");
        assert!(!told.contains("Open a URL"), "{told}");
    }
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires Chrome"]
fn losing_chrome_makes_running_and_later_actions_browser_lost() {
    let (mut tabs, _, page) = overlapping();
    let perform = |id: &str| {
        json!({"pageId":page,"operation_id":id,
            "action":{"kind":"fill","target":css("#never"),"value":"a"}})
    };
    let running = "00000000-0000-4000-8000-000000000001";
    let later = "00000000-0000-4000-8000-000000000002";
    tabs.ok("actions.perform", perform(running));
    let chrome = browser_pid(&tabs.root.path().join("profile")).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &chrome.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    for id in [running, later] {
        if id == later {
            tabs.ok("actions.perform", perform(later));
        }
        let record = tabs.ok("operations.wait", json!({"id":id,"timeout_ms":10_000}));
        assert_eq!(record["error_code"], "browser_lost", "{record}");
        assert_eq!(record["error"]["code"], "browser_lost", "{record}");
        assert_eq!(record["error"]["retryable"], false, "{record}");
    }
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "requires Chrome"]
fn losing_chrome_ends_a_network_wait() {
    let (mut tabs, _, page) = overlapping();
    tabs.ok("network.record.start", json!({"pageId":page}));
    let wait = tabs.send(
        "network.wait",
        json!({"pageId":page,"pattern":"*never*","timeout":600_000}),
    );
    let beside = tabs.send("exec", json!({"pageId":page,"raw":true,"code":"void 0"}));
    waited(&mut tabs, beside);
    let chrome = browser_pid(&tabs.root.path().join("profile")).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &chrome.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let reply = answer(&mut tabs, wait);
    assert_eq!(
        reply["error"]["data"]["detail"]["code"], "browser_lost",
        "{reply}"
    );
}

fn waited(tabs: &mut Blocked, id: u64) -> Value {
    let reply = answer(tabs, id);
    assert!(reply.get("result").is_some(), "{reply}");
    reply["result"].clone()
}

#[test]
#[ignore = "requires Chrome"]
fn a_wait_lets_the_call_that_satisfies_it_run() {
    let (mut tabs, _, page) = overlapping();
    let click = json!({"pageId":page,"target":"css:#go","expect":shows("#s", "clicked")});
    let wait = tabs.send(
        "wait",
        json!({"pageId":page,"expect":shows("#s", "clicked"),"timeout":15_000}),
    );
    let trigger = tabs.send("click", click);
    assert_eq!(waited(&mut tabs, trigger)["outcome"], "verified_complete");
    waited(&mut tabs, wait);

    tabs.ok("network.record.start", json!({"pageId":page}));
    for round in 0..20 {
        let wait = tabs.send(
            "network.wait",
            json!({"pageId":page,"pattern":format!("*round{round}"),"timeout":15_000}),
        );
        let trigger = tabs.send(
            "exec",
            json!({"pageId":page,"raw":true,"code":format!("void fetch('/data?round{round}')")}),
        );
        waited(&mut tabs, trigger);
        assert_eq!(waited(&mut tabs, wait)["matched"], true);
    }

    let url = format!("{}/next", tabs.origin);
    let wait = tabs.send(
        "wait",
        json!({"pageId":page,"url":"/next","timeout":15_000}),
    );
    let idle = tabs.send(
        "wait",
        json!({"pageId":page,"expect":shows("#s", "idle"),"timeout":15_000}),
    );
    let opened = tabs.send("open", json!({"pageId":page,"url":url}));
    assert_eq!(waited(&mut tabs, opened)["outcome"], "verified_complete");
    waited(&mut tabs, wait);
    waited(&mut tabs, idle);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn waits_in_flight_end_with_a_dialog_and_a_cancel() {
    let (mut tabs, _, page) = overlapping();
    let other = tabs.page();
    let never = json!({"pageId":page,"text":"never shown","timeout":60_000});
    let waits: Vec<u64> = (0..20).map(|_| tabs.send("wait", never.clone())).collect();
    tabs.open_alert(&page);
    for id in waits {
        assert_dialog_open(&answer(&mut tabs, id), "wait");
    }
    tabs.ok("dialog.dismiss", json!({"pageId":page}));
    let waits = [(); 2].map(|()| tabs.send("wait", never.clone()));
    tabs.ok(
        "exec",
        json!({"pageId":page,"function":true,"code":"()=>{document.title='acted'}"}),
    );
    let title = tabs.send("info", json!({"pageId":page}));
    tabs.title(&other, QUICK);
    assert!(!tabs.inbox.held.contains_key(&title));
    for id in waits {
        tabs.ok("requests.cancel", json!({"requestId":id}));
        assert_eq!(answer(&mut tabs, id)["error"]["code"], "Cancelled");
    }
    assert_eq!(answer(&mut tabs, title)["result"]["title"], "acted");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn calls_sent_after_a_wait_see_the_page_it_waited_for() {
    let (mut tabs, _, page) = overlapping();
    tabs.ok(
        "exec",
        json!({"pageId":page,"function":true,
            "code":"()=>{const s=document.getElementById('s');setTimeout(()=>{s.textContent='loaded'},700)}"}),
    );
    let wait = tabs.send(
        "wait",
        json!({"pageId":page,"text":"loaded","timeout":15_000}),
    );
    let read = tabs.send("get_text", json!({"pageId":page,"selector":"#s"}));
    let evaluated = tabs.send(
        "eval",
        json!({"pageId":page,"function":true,"code":"()=>document.getElementById('s').textContent"}),
    );
    waited(&mut tabs, wait);
    assert_eq!(waited(&mut tabs, read), "loaded");
    assert_eq!(waited(&mut tabs, evaluated), "loaded");

    let started = Instant::now();
    let pause = tabs.send("wait", json!({"pageId":page,"ms":700}));
    tabs.ok(
        "exec",
        json!({"pageId":page,"function":true,"code":"()=>{}"}),
    );
    assert!(started.elapsed() >= Duration::from_millis(700));
    waited(&mut tabs, pause);

    for round in 0..20 {
        let shown = format!("shown {round}");
        tabs.ok(
            "exec",
            json!({"pageId":page,"function":true,
                "code":"text=>{const s=document.getElementById('s');s.textContent=text;s.hidden=false}","arguments":[shown]}),
        );
        let wait = tabs.send("wait", json!({"pageId":page,"text":shown,"timeout":5_000}));
        let hide = tabs.send(
            "exec",
            json!({"pageId":page,"function":true,
                "code":"()=>{document.getElementById('s').hidden=true}"}),
        );
        waited(&mut tabs, hide);
        waited(&mut tabs, wait);
    }
    tabs.finish();
}

fn called(tabs: &mut Blocked, page: &str, code: &str, argument: Value) -> u64 {
    tabs.send(
        "eval",
        json!({"pageId":page,"function":true,"code":code,"arguments":[argument]}),
    )
}

#[test]
#[ignore = "requires Chrome"]
fn calls_of_one_function_overlap_and_start_in_the_order_sent() {
    let (mut tabs, traffic, page) = overlapping();
    let slow = "async i=>{(window.order??=[]).push(i);return (await fetch('/slow?'+i)).status}";
    let calls: Vec<u64> = (0..5)
        .map(|index| called(&mut tabs, &page, slow, json!(index)))
        .collect();
    traffic.arrived(5);
    for id in calls {
        assert_eq!(answer(&mut tabs, id)["result"], 200);
    }
    let order = tabs.evaluate(&page, "()=>window.order");
    assert_eq!(order, json!([0, 1, 2, 3, 4]));

    let settling = "i=>{window.order.push(i);if(i%3)return i;return new Promise(resolve=>setTimeout(resolve,20,i))}";
    let calls: Vec<u64> = (5..105)
        .map(|index| called(&mut tabs, &page, settling, json!(index)))
        .collect();
    for (id, index) in calls.into_iter().zip(5..) {
        assert_eq!(answer(&mut tabs, id)["result"], index);
    }
    let order = tabs.evaluate(&page, "()=>window.order");
    assert_eq!(order, json!((0..105).collect::<Vec<_>>()));
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn everything_else_sent_after_a_script_still_waits_until_it_settles() {
    let (mut tabs, _, page) = overlapping();
    let pause = "await new Promise(resolve=>setTimeout(resolve,400));";
    let ready =
        format!("async i=>{{{pause}document.getElementById('s').textContent='ready '+i;return i}}");
    let shown = json!({"pageId":page,"selector":"#s"});
    let first = called(&mut tabs, &page, &ready, json!(1));
    let read = tabs.send("get_text", shown.clone());
    waited(&mut tabs, first);
    assert_eq!(waited(&mut tabs, read), "ready 1");

    let second = called(&mut tabs, &page, &ready, json!(2));
    let other = called(
        &mut tabs,
        &page,
        "id=>document.getElementById(id).textContent",
        json!("s"),
    );
    waited(&mut tabs, second);
    assert_eq!(waited(&mut tabs, other), "ready 2");

    let slow_click = format!("async i=>{{{pause}window.settled=true;return i}}");
    let third = called(&mut tabs, &page, &slow_click, json!(3));
    let look = tabs.send(
        "exec",
        json!({"pageId":page,"function":true,"code":"()=>{window.early=!window.settled}"}),
    );
    waited(&mut tabs, third);
    waited(&mut tabs, look);
    assert_eq!(tabs.evaluate(&page, "()=>window.early"), false);

    let fourth = called(&mut tabs, &page, &ready, json!(4));
    let url = format!("{}/next", tabs.origin);
    let opened = tabs.send("open", json!({"pageId":page,"url":url}));
    waited(&mut tabs, fourth);
    assert_eq!(waited(&mut tabs, opened)["outcome"], "verified_complete");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn overlapping_scripts_end_with_a_dialog_a_cancel_their_page_and_shutdown() {
    let (mut tabs, _, page) = overlapping();
    let never = "i=>{window.begun=i;return new Promise(()=>{})}";
    let pending = |tabs: &mut Blocked, code: &str| -> Vec<u64> {
        (0..10)
            .map(|index| called(tabs, &page, code, json!(index)))
            .collect()
    };
    let alerting =
        "i=>{if(i===9)setTimeout(()=>alert('are you sure?'),300);return new Promise(()=>{})}";
    for id in pending(&mut tabs, alerting) {
        assert_dialog_open(&answer(&mut tabs, id), "eval");
    }
    tabs.ok("dialog.dismiss", json!({"pageId":page}));

    let scripts = pending(&mut tabs, never);
    let after = tabs.send("info", json!({"pageId":page}));
    for id in scripts {
        assert!(!tabs.inbox.held.contains_key(&after));
        tabs.ok("requests.cancel", json!({"requestId":id}));
        assert_eq!(answer(&mut tabs, id)["error"]["code"], "Cancelled");
    }
    waited(&mut tabs, after);
    tabs.title(&page, QUICK);

    let leaving =
        "i=>{if(i===9)setTimeout(()=>location.assign('/next'),300);return new Promise(()=>{})}";
    for id in pending(&mut tabs, leaving) {
        let reply = answer(&mut tabs, id);
        assert_eq!(reply["error"]["code"], "Cdp", "{reply}");
    }
    tabs.title(&page, QUICK);

    let scripts = pending(&mut tabs, never);
    let shutdown = tabs.send("server.shutdown", json!({}));
    for id in scripts {
        let code = answer(&mut tabs, id)["error"]["code"].clone();
        assert!(code == "Cancelled" || code == "ShuttingDown", "{code}");
    }
    assert_eq!(answer(&mut tabs, shutdown)["result"], json!({}));
    tabs.server.exit();
}
