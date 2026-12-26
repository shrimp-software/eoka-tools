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
    }
    assert!(started.elapsed() < Duration::from_secs(5));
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
fn waits_in_flight_end_with_a_dialog_a_cancel_and_a_closed_tab() {
    let (mut tabs, _, page) = overlapping();
    let other = tabs.page();
    let never = json!({"pageId":page,"text":"never shown","timeout":60_000});
    let waits: Vec<u64> = (0..20).map(|_| tabs.send("wait", never.clone())).collect();
    tabs.open_alert(&page);
    for id in waits {
        assert_dialog_open(&answer(&mut tabs, id), "wait");
    }
    tabs.ok("dialog.dismiss", json!({"pageId":page}));
    let cancelled = tabs.send("wait", never.clone());
    let closed = tabs.send("wait", never);
    tabs.title(&page, QUICK);
    tabs.ok("requests.cancel", json!({"requestId":cancelled}));
    assert_eq!(answer(&mut tabs, cancelled)["error"]["code"], "Cancelled");
    let started = Instant::now();
    tabs.ok("browser.close_tab", json!({"pageId":page}));
    let reply = answer(&mut tabs, closed);
    assert!(reply.get("error").is_some(), "{reply}");
    assert!(started.elapsed() < Duration::from_secs(5), "{reply}");
    tabs.title(&other, QUICK);
    tabs.finish();
}

fn script(tabs: &mut Blocked, page: &str, method: &str, code: &str) -> u64 {
    tabs.send(method, json!({"pageId":page,"function":true,"code":code}))
}

#[test]
#[ignore = "requires Chrome"]
fn scripts_that_wait_overlap_and_what_they_do_first_keeps_the_order_sent() {
    let (mut tabs, traffic, page) = overlapping();
    let slow = "async(i)=>{(window.order??=[]).push(i);return (await fetch('/slow?'+i)).status}";
    let scripts: Vec<u64> = (0..5)
        .map(|index| {
            tabs.send(
                "eval",
                json!({"pageId":page,"function":true,"code":slow,"arguments":[index]}),
            )
        })
        .collect();
    let order = script(&mut tabs, &page, "eval", "()=>window.order");
    traffic.arrived(5);
    assert_eq!(answer(&mut tabs, order)["result"], json!([0, 1, 2, 3, 4]));
    for id in scripts {
        assert_eq!(answer(&mut tabs, id)["result"], 200);
    }

    let forms = [
        json!({"function":true,"code":"(i)=>{window.last=i;return new Promise(r=>setTimeout(r,400,0))}"}),
        json!({"code":"window.last=INDEX; new Promise(r=>setTimeout(r,400,0))"}),
        json!({"raw":true,"code":"window.last=INDEX, new Promise(r=>setTimeout(r,400,0))"}),
        json!({"raw":true,"json":true,"code":"(window.last=INDEX, new Promise(r=>setTimeout(r,400,0)))"}),
        json!({"raw":true,"max_size":50,"code":"(window.last=INDEX, new Promise(r=>setTimeout(r,400,0)))"}),
    ];
    let mut pairs = Vec::new();
    for round in 0..40 {
        for (form, params) in forms.iter().enumerate() {
            let index = round * forms.len() + form;
            let mut params = params.clone();
            params["pageId"] = json!(page);
            if params["function"] == true {
                params["arguments"] = json!([index]);
            }
            let code = params["code"].as_str().unwrap();
            params["code"] = json!(code.replace("INDEX", &index.to_string()));
            let written = tabs.send(if round % 2 == 0 { "eval" } else { "exec" }, {
                if round % 2 == 1 {
                    params.as_object_mut().unwrap().remove("json");
                }
                params
            });
            let read = tabs.send(
                "eval",
                json!({"pageId":page,"raw":true,"json":true,"code":"window.last"}),
            );
            pairs.push((index, written, read));
        }
        if round % 5 == 4 {
            for (index, written, read) in pairs.drain(..) {
                assert_eq!(answer(&mut tabs, read)["result"], index);
                let written = answer(&mut tabs, written);
                assert!(written.get("result").is_some(), "{written}");
            }
        }
    }
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn what_a_script_does_first_takes_effect_before_later_input() {
    let (mut tabs, _, page) = overlapping();
    let settled = "()=>{window.log=[];document.body.style.margin=0;const go=document.getElementById('go');go.style.cssText='position:fixed;left:0;top:0;width:200px;height:200px';go.onmousedown=()=>log.push('down '+armed);setInterval(()=>{const end=performance.now()+40;while(performance.now()<end);},1)}";
    let settled = script(&mut tabs, &page, "exec", settled);
    waited(&mut tabs, settled);
    for round in 0..20 {
        let arm = format!(
            "()=>{{window.armed={round};return new Promise(resolve=>setTimeout(resolve,300))}}"
        );
        let armed = script(&mut tabs, &page, "exec", &arm);
        let down = tabs.send(
            "mouse.down",
            json!({"pageId":page,"x":50,"y":50,"button":"left"}),
        );
        let up = tabs.send(
            "mouse.up",
            json!({"pageId":page,"x":50,"y":50,"button":"left"}),
        );
        for id in [down, up, armed] {
            waited(&mut tabs, id);
        }
    }
    let log = script(&mut tabs, &page, "eval", "()=>window.log");
    let expected: Vec<String> = (0..20).map(|round| format!("down {round}")).collect();
    assert_eq!(waited(&mut tabs, log), json!(expected));
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn scripts_in_flight_end_with_a_dialog_a_cancel_a_navigation_and_shutdown() {
    let (mut tabs, _, page) = overlapping();
    let never = "()=>new Promise(()=>{})";
    let pending = |tabs: &mut Blocked| -> Vec<u64> {
        (0..10)
            .map(|_| script(tabs, &page, "eval", never))
            .collect()
    };
    let scripts = pending(&mut tabs);
    tabs.open_alert(&page);
    for id in scripts {
        assert_dialog_open(&answer(&mut tabs, id), "eval");
    }
    tabs.ok("dialog.dismiss", json!({"pageId":page}));

    let mut scripts = pending(&mut tabs);
    let cancelled = scripts.pop().unwrap();
    tabs.title(&page, QUICK);
    tabs.ok("requests.cancel", json!({"requestId":cancelled}));
    assert_eq!(answer(&mut tabs, cancelled)["error"]["code"], "Cancelled");
    let url = format!("{}/next", tabs.origin);
    let opened = tabs.ok("open", json!({"pageId":page,"url":url}));
    assert_eq!(opened["outcome"], "verified_complete", "{opened}");
    for id in scripts {
        let reply = answer(&mut tabs, id);
        assert_eq!(reply["error"]["code"], "Cdp", "{reply}");
    }

    let scripts = pending(&mut tabs);
    tabs.title(&page, QUICK);
    let shutdown = tabs.send("server.shutdown", json!({}));
    for id in scripts {
        assert_eq!(answer(&mut tabs, id)["error"]["code"], "Cancelled");
    }
    assert_eq!(answer(&mut tabs, shutdown)["result"], json!({}));
    tabs.server.exit();
}
