use crate::support::*;

#[test]
#[ignore = "requires Chrome"]
fn pages_run_requests_concurrently_and_each_page_keeps_its_order() {
    let mut tabs = Blocked::current();
    let (first, second) = (tabs.page(), tabs.page());
    let within = Duration::from_secs(20);
    let pause = "()=>new Promise(resolve=>setTimeout(()=>resolve(1),1000))";
    let started = Instant::now();
    let together = [&first, &second]
        .map(|page| tabs.send("eval", json!({"pageId":page,"function":true,"code":pause})));
    for id in together {
        let reply = tabs.inbox.take(&tabs.server, id, within).unwrap();
        assert_eq!(reply["result"], 1, "{reply}");
    }
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(1000), "{elapsed:?}");
    assert!(elapsed < Duration::from_millis(1600), "{elapsed:?}");
    let slow = tabs.send(
        "eval",
        json!({"pageId":first,"function":true,
            "code":"()=>new Promise(resolve=>setTimeout(()=>{window.seen=['slow'];resolve(1)},300))"}),
    );
    let fast = tabs.send(
        "eval",
        json!({"pageId":first,"function":true,
            "code":"()=>{(window.seen??=[]).push('fast');return window.seen}"}),
    );
    let info = tabs.send("info", json!({"pageId":first}));
    assert!(tabs.inbox.take(&tabs.server, slow, within).is_some());
    let ordered = tabs.inbox.take(&tabs.server, fast, within).unwrap();
    assert_eq!(ordered["result"], json!(["slow", "fast"]), "{ordered}");
    let title = tabs.inbox.take(&tabs.server, info, within).unwrap();
    assert_eq!(title["result"]["title"], "fixture");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_page_stuck_in_a_script_does_not_delay_other_pages_or_new_pages() {
    let mut tabs = Blocked::current();
    let (stuck, other) = (tabs.page(), tabs.page());
    let within = Duration::from_secs(20);
    let script = tabs.send(
        "eval",
        json!({"pageId":stuck,"function":true,"code":"()=>new Promise(()=>{})"}),
    );
    std::thread::sleep(Duration::from_millis(200));
    tabs.title(&other, UNAFFECTED);
    let (created, elapsed) = tabs.call("browser.new_page", json!({}));
    assert!(created["result"]["pageId"].is_string(), "{created}");
    assert!(elapsed < Duration::from_millis(3000), "{elapsed:?}");
    let (listed, elapsed) = tabs.call("browser.tabs", json!({}));
    let ids = tab_ids(&listed["result"]);
    for page in [
        &stuck,
        &other,
        created["result"]["pageId"].as_str().unwrap(),
    ] {
        assert!(ids.iter().any(|id| id == page), "{listed}");
    }
    assert!(elapsed < Duration::from_millis(3000), "{elapsed:?}");
    let (closed, elapsed) = tabs.call(
        "browser.close_tab",
        json!({"pageId":created["result"]["pageId"]}),
    );
    assert!(closed.get("result").is_some(), "{closed}");
    assert!(elapsed < Duration::from_millis(3000), "{elapsed:?}");
    let queued = tabs.send("info", json!({"pageId":stuck}));
    assert!(
        tabs.inbox
            .take(&tabs.server, queued, Duration::from_millis(500))
            .is_none(),
        "a request behind the stuck script on the same page must keep its place"
    );
    assert!(tabs
        .inbox
        .take(&tabs.server, script, Duration::from_millis(1))
        .is_none());
    let started = Instant::now();
    let shutdown = tabs.send("server.shutdown", json!({}));
    let interrupted = tabs.inbox.take(&tabs.server, script, within).unwrap();
    assert_eq!(interrupted["error"]["code"], "Cancelled", "{interrupted}");
    let queued = tabs.inbox.take(&tabs.server, queued, within).unwrap();
    assert_eq!(queued["error"]["code"], "ShuttingDown", "{queued}");
    let shutdown = tabs.inbox.take(&tabs.server, shutdown, within).unwrap();
    assert_eq!(shutdown["result"], json!({}), "{shutdown}");
    assert!(started.elapsed() < Duration::from_secs(10));
    tabs.server.exit();
}

#[test]
#[ignore = "requires Chrome"]
fn an_unanswered_navigation_is_isolated_then_abandoned_so_the_page_answers_again() {
    let mut tabs = Blocked::current();
    let (stuck, other) = (tabs.page(), tabs.page());
    let navigate = json!({"kind":"navigate","url":format!("{}/hang", tabs.origin)});
    let timed_out = tabs.admit(&stuck, navigate.clone(), None, 4000);
    std::thread::sleep(Duration::from_millis(500));
    tabs.title(&other, UNAFFECTED);
    let (created, elapsed) = tabs.call("browser.new_page", json!({}));
    assert!(created["result"]["pageId"].is_string(), "{created}");
    assert!(elapsed < Duration::from_millis(3000), "{elapsed:?}");
    let asked = Instant::now();
    let read = tabs.send("info", json!({"pageId":stuck}));
    tabs.title(&other, UNAFFECTED);
    let finished = tabs.ok(
        "operations.wait",
        json!({"id":timed_out,"timeout_ms":30_000}),
    );
    assert_eq!(finished["state"], "finished", "{finished}");
    assert_eq!(finished["outcome"], "outcome_unknown", "{finished}");
    assert_eq!(finished["error_code"], "action_timeout", "{finished}");
    let title = tabs
        .inbox
        .take(&tabs.server, read, Duration::from_secs(5))
        .expect("the read must answer once the unanswered navigation is abandoned");
    assert_eq!(title["result"]["title"], "fixture", "{title}");
    assert!(asked.elapsed() < Duration::from_secs(35));
    let (url, elapsed) = tabs.call("info", json!({"pageId":stuck}));
    assert_eq!(url["result"]["url"], format!("{}/", tabs.origin), "{url}");
    assert!(elapsed < Duration::from_millis(1000), "{elapsed:?}");

    let cancelled = tabs.admit(&stuck, navigate, None, 120_000);
    let deadline = Instant::now() + Duration::from_secs(10);
    while tabs.ok("operations.get", json!({"id":cancelled}))["dispatch_intent"] != true {
        assert!(Instant::now() < deadline, "navigation never dispatched");
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(300));
    let record = tabs.ok("operations.cancel", json!({"id":cancelled}));
    assert_eq!(record["id"], cancelled, "{record}");
    let finished = tabs.ok(
        "operations.wait",
        json!({"id":cancelled,"timeout_ms":30_000}),
    );
    assert_eq!(finished["error_code"], "operation_canceled", "{finished}");
    tabs.title(&stuck, UNAFFECTED);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn closing_one_tab_leaves_an_operation_on_another_tab_running() {
    let mut tabs = Blocked::current();
    let (acting, closing) = (tabs.page(), tabs.page());
    let operation = tabs.admit(
        &acting,
        json!({"kind":"click","target":css("#plain")}),
        Some(shows("#plain", "never appears")),
        60_000,
    );
    tabs.ok("browser.close_tab", json!({"pageId":closing}));
    let record = tabs.ok("operations.get", json!({"id":operation}));
    assert_eq!(record["state"], "running", "{record}");
    tabs.ok("browser.close_tab", json!({"pageId":acting}));
    let record = tabs.ok("operations.get", json!({"id":operation}));
    assert_eq!(record["state"], "finished", "{record}");
    assert_eq!(record["error_code"], "operation_canceled", "{record}");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn diagnostics_keep_their_wording_and_file_output_names_the_occupied_path() {
    let mut tabs = Blocked::current();
    let page = tabs.page();
    let operation = uuid::Uuid::new_v4().to_string();
    tabs.ok(
        "actions.perform",
        json!({"pageId":page,"operation_id":operation,
            "action":{"kind":"fill","target":css("#missing"),"value":"o"},"options":{"timeout_ms":500}}),
    );
    let finished = tabs.ok(
        "operations.wait",
        json!({"id":operation,"timeout_ms":30_000}),
    );
    let stored = tabs.ok("operations.get", json!({"id":operation}));
    for record in [&finished, &stored] {
        let error = &record["error"];
        assert_eq!(
            error["message"],
            "Action deadline exceeded during preparation: target not found (css:#missing)",
            "{record}"
        );
        assert_eq!(error["code"], "action_timeout", "{record}");
        assert_eq!(error["context"]["phase"], "preparation", "{record}");
        assert!(!record.to_string().contains("[redacted]"), "{record}");
    }

    let directory = std::fs::canonicalize(tabs.root.path()).unwrap();
    let occupied = directory.join("occupied.png");
    std::fs::write(&occupied, b"keep").unwrap();
    let (refused, _) = tabs.call("screenshot", json!({"pageId":page,"output":occupied}));
    assert_eq!(refused["error"]["code"], "FileOutput", "{refused}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains(occupied.to_str().unwrap()), "{message}");
    assert!(message.contains("never overwrites"), "{message}");
    assert_eq!(std::fs::read(&occupied).unwrap(), b"keep");

    let recording = uuid::Uuid::new_v4().to_string();
    let (refused, _) = tabs.call(
        "recording.start",
        json!({"recordingId":recording,"pageId":page,"path":occupied}),
    );
    let failure = if refused.get("error").is_some() {
        refused["error"]["message"].clone()
    } else {
        refused["result"]["failure"]["message"].clone()
    };
    let message = failure.as_str().unwrap_or_else(|| panic!("{refused}"));
    assert!(message.contains(occupied.to_str().unwrap()), "{message}");
    assert!(message.contains("never overwrites"), "{message}");
    assert_eq!(std::fs::read(&occupied).unwrap(), b"keep");
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_tab_behind_another_is_captured_promptly_and_stays_behind() {
    let prompt = Duration::from_secs(5);
    let mut tabs = Blocked::serving(pointer_fixture());
    let (behind, front) = behind_and_front(&mut tabs, "/still");
    let directory = std::fs::canonicalize(tabs.root.path()).unwrap();

    let (first, elapsed) = tabs.call("screenshot", json!({"pageId":behind,"inline":true}));
    assert!(elapsed < prompt, "{elapsed:?}");
    let before = png(&first);
    let output = directory.join("behind.png");
    let (saved, elapsed) = tabs.call("screenshot", json!({"pageId":behind,"output":output}));
    assert!(elapsed < prompt, "{elapsed:?}");
    assert!(saved["result"]["bytes"].as_u64().unwrap() > 0, "{saved}");
    assert_eq!(&std::fs::read(&output).unwrap()[..8], PNG_SIGNATURE);
    let (ahead, elapsed) = tabs.call("screenshot", json!({"pageId":front,"inline":true}));
    assert!(elapsed < prompt, "{elapsed:?}");
    png(&ahead);

    let started = Instant::now();
    let together =
        [&behind, &front].map(|page| tabs.send("screenshot", json!({"pageId":page,"inline":true})));
    for id in together {
        let reply = tabs.inbox.take(&tabs.server, id, Duration::from_secs(40));
        png(&reply.unwrap());
    }
    assert!(started.elapsed() < Duration::from_secs(10));

    tabs.ok(
        "exec",
        json!({"pageId":behind,"function":true,"code":"()=>{document.body.style.background='rgb(200,0,0)'}"}),
    );
    std::thread::sleep(Duration::from_secs(3));
    let (repainted, elapsed) = tabs.call("screenshot", json!({"pageId":behind,"inline":true}));
    assert!(elapsed < prompt, "{elapsed:?}");
    assert_ne!(png(&repainted), before, "a stale frame was captured");
    let (whole, elapsed) = tabs.call(
        "screenshot",
        json!({"pageId":behind,"inline":true,"full_page":true,"format":"jpeg","quality":40}),
    );
    assert!(elapsed < prompt, "{elapsed:?}");
    assert!(
        whole["result"]["dataBase64"]
            .as_str()
            .is_some_and(|data| !data.is_empty()),
        "{whole}"
    );

    assert_eq!(tabs.seen(&behind), json!({"now":"hidden","changes":[]}));
    assert_eq!(tabs.seen(&front), json!({"now":"visible","changes":[]}));

    let recording = uuid::Uuid::new_v4().to_string();
    let video = directory.join("behind.mp4");
    let record = tabs.ok(
        "recording.start",
        json!({"recordingId":recording,"pageId":behind,"path":video}),
    );
    assert_eq!(record["state"], "running", "{record}");
    tabs.ok(
        "exec",
        json!({"pageId":behind,"function":true,"code":"()=>{let n=0;setInterval(()=>{document.body.style.background=++n%2?'rgb(0,0,200)':'rgb(0,200,0)'},100)}"}),
    );
    std::thread::sleep(Duration::from_millis(1500));
    let (during, elapsed) = tabs.call("screenshot", json!({"pageId":behind,"inline":true}));
    assert!(elapsed < prompt, "{elapsed:?}");
    png(&during);
    std::thread::sleep(Duration::from_millis(1000));
    let stopped = tabs.ok("recording.stop", json!({"recordingId":recording}));
    assert_eq!(stopped["state"], "completed", "{stopped}");
    let bytes = stopped["artifact"]["bytes"].as_u64().unwrap();
    assert!(bytes > 4096, "{stopped}");
    assert_eq!(std::fs::metadata(&video).unwrap().len(), bytes);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_slow_operation_on_one_page_does_not_delay_reads_or_input_on_another() {
    let mut blocked = Blocked::current();
    let busy = blocked.page();
    let other = blocked.page();
    let slow = blocked.send(
        "eval",
        json!({"pageId":busy,"code":"async () => { await new Promise(done => setTimeout(done, 4000)); return 1; }"}),
    );
    std::thread::sleep(Duration::from_millis(300));
    for (method, params) in [
        ("info", json!({"pageId":other})),
        ("text", json!({"pageId":other})),
        ("content", json!({"pageId":other})),
        ("exists", json!({"pageId":other,"selector":"body"})),
        (
            "get_attribute",
            json!({"pageId":other,"selector":"html","name":"lang"}),
        ),
        ("frames", json!({"pageId":other})),
        (
            "wait",
            json!({"pageId":other,"selector":"body","state":"attached","timeout":1000}),
        ),
        ("mouse.move", json!({"pageId":other,"x":5,"y":5})),
        ("key.down", json!({"pageId":other,"key":"Shift"})),
        ("key.up", json!({"pageId":other,"key":"Shift"})),
        ("release_all_inputs", json!({"pageId":other})),
    ] {
        let (reply, elapsed) = blocked.call(method, params);
        assert!(reply.get("result").is_some(), "{method}: {reply}");
        assert!(
            elapsed < QUICK,
            "{method} waited {elapsed:?} behind another page"
        );
    }
    let finished = blocked
        .inbox
        .take(&blocked.server, slow, Duration::from_secs(10))
        .expect("the slow evaluation must finish");
    assert!(finished.get("result").is_some(), "{finished}");
    blocked.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_slow_catalog_action_on_one_page_does_not_delay_catalog_commands_on_another() {
    let mut blocked = Blocked::current();
    let busy = blocked.page();
    let other = blocked.page();
    let never = shows("#s", "Never");
    let plain = shows("#s", "Plain");
    let started = Instant::now();
    let slow = blocked.send(
        "click",
        json!({"pageId":busy,"target":"css:#plain","expect":never,"timeout_ms":6000}),
    );
    std::thread::sleep(Duration::from_millis(500));
    for (method, params) in [
        ("snapshot", json!({"pageId":other})),
        ("find", json!({"pageId":other,"text":"Plain"})),
        ("scroll", json!({"pageId":other,"target":"down"})),
        (
            "screenshot",
            json!({"pageId":other,"annotate":true,"inline":true}),
        ),
        ("agent.observe", json!({"pageId":other})),
        (
            "click",
            json!({"pageId":other,"target":"css:#plain","expect":plain,"timeout_ms":5000}),
        ),
        (
            "fill",
            json!({"pageId":other,"target":"css:#plain","text":"x","timeout_ms":1000}),
        ),
        ("cookies", json!({"pageId":other})),
        ("console", json!({"pageId":other})),
        ("storage", json!({"pageId":other})),
        ("info", json!({"pageId":other})),
    ] {
        let (reply, elapsed) = blocked.call(method, params);
        let code = reply["error"]["data"]["detail"]["code"].as_str();
        assert_ne!(code, Some("page_unresponsive"), "{method}: {reply}");
        assert!(
            elapsed < QUICK,
            "{method} waited {elapsed:?} behind another page: {reply}"
        );
    }
    assert!(started.elapsed() < Duration::from_secs(5));
    let finished = blocked
        .inbox
        .take(&blocked.server, slow, Duration::from_secs(15))
        .expect("the slow click must answer");
    assert_eq!(
        finished["result"]["status"], "outcome_unknown",
        "{finished}"
    );
    blocked.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_waiting_agent_step_on_one_page_does_not_delay_agent_calls_on_another() {
    let mut blocked = Blocked::current();
    let busy = blocked.page();
    let other = blocked.page();
    let never = shows("#s", "Never");
    let plain = shows("#s", "Plain");
    let slow = blocked.send(
        "agent.step",
        json!({"pageId":busy,"operation_id":uuid::Uuid::new_v4().to_string(),
            "action":{"kind":"click","target":"css:#plain"},"expect":never,
            "action_timeout_ms":6000,"timeout_ms":9000}),
    );
    std::thread::sleep(Duration::from_millis(500));
    let (observed, elapsed) = blocked.call("agent.observe", json!({"pageId":other}));
    assert!(observed["result"]["controls"].is_array(), "{observed}");
    assert!(elapsed < QUICK, "agent.observe waited {elapsed:?}");
    let target = observed["result"]["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == "Plain")
        .expect("the Plain button is observed")["target"]
        .clone();
    let (stepped, elapsed) = blocked.call(
        "agent.step",
        json!({"pageId":other,"operation_id":uuid::Uuid::new_v4().to_string(),
            "action":{"kind":"click","target":target},"expect":plain,
            "action_timeout_ms":5000,"timeout_ms":8000}),
    );
    assert_eq!(
        stepped["result"]["status"], "verified_complete",
        "{stepped}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "agent.step waited {elapsed:?}"
    );
    let finished = blocked
        .inbox
        .take(&blocked.server, slow, Duration::from_secs(15))
        .expect("the slow step must answer");
    assert!(finished.get("result").is_some(), "{finished}");
    blocked.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn function_eval_names_the_raw_form_when_the_code_is_not_a_function() {
    let mut blocked = Blocked::current();
    let page = blocked.page();
    let (reply, _) = blocked.call(
        "eval",
        json!({"pageId":page,"function":true,"code":"document.title"}),
    );
    let message = reply["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("evaluate takes a function"), "{reply}");
    assert!(message.contains("evaluateRaw"), "{reply}");
    let sum = blocked.ok(
        "eval",
        json!({"pageId":page,"function":true,"code":"(a, b) => a + b // sum","arguments":[2, 3]}),
    );
    assert_eq!(sum, 5);
    blocked.finish();
}

#[test]
#[ignore = "requires Chrome; storage keys may be named like Storage members"]
fn saved_state_keeps_storage_keys_named_like_storage_members() {
    let (root, state, scratch) = directories();
    let mut server = Sidecar::start(&state, &scratch);
    let page = launch(&mut server, &root.path().join("profile"));
    let url = format!("http://{}/page", fixture_server());
    let mut id = 10;
    let mut call = |method: &str, mut params: Value| {
        id += 1;
        params["pageId"] = json!(page);
        let reply = server.request(id, method, params);
        assert!(reply.get("result").is_some(), "{method}: {reply}");
        reply["result"].clone()
    };
    let file = root.path().join("state.json").display().to_string();
    let keys = json!(["key", "length", "getItem", "__proto__", "plain"]);
    let read = format!(
        "() => {keys}.map(key => localStorage.getItem(key) + '/' + sessionStorage.getItem(key))"
    );
    call("open", json!({"url": url}));
    call(
        "exec",
        json!({"code": format!("() => {{ for (const key of {keys}) {{ localStorage.setItem(key, 'l'); sessionStorage.setItem(key, 's') }} }}")}),
    );
    call("save_state", json!({"path": file}));
    call(
        "exec",
        json!({"code": "() => { localStorage.clear(); sessionStorage.clear() }"}),
    );
    call("load_state", json!({"path": file}));
    let restored = call("eval", json!({"code": read}));
    assert_eq!(restored, json!(["l/s", "l/s", "l/s", "l/s", "l/s"]));
}

#[test]
#[ignore = "requires Chrome"]
fn scroll_moves_the_box_that_holds_the_page_and_says_when_nothing_moved() {
    let mut tabs = Blocked::current();
    let page = tabs.page();
    let draw = |tabs: &mut Blocked, html: &str| {
        let code = format!(
            "()=>{{document.body.innerHTML={};return 1}}",
            serde_json::to_string(html).unwrap()
        );
        tabs.ok("eval", json!({"pageId":page,"function":true,"code":code}));
    };
    let scroll = |tabs: &mut Blocked, target: &str| {
        let reply = tabs.ok("scroll", json!({"pageId":page,"target":target}));
        let at = tabs.ok(
            "eval",
            json!({"pageId":page,"function":true,
                "code":"()=>document.querySelector('#list')?.scrollTop??0"}),
        );
        (reply.as_str().unwrap().to_owned(), at.as_f64().unwrap())
    };
    draw(
        &mut tabs,
        "<style>html,body{margin:0;height:100%;overflow:hidden}</style><div id=list style='height:100%;overflow:auto'><div style='height:9000px'></div></div>",
    );
    let (down, first) = scroll(&mut tabs, "down");
    assert_eq!(down, "Scrolled down in div#list");
    assert!(first > 0.0);
    let (_, last) = scroll(&mut tabs, "bottom");
    assert!(last > first);
    let (stopped, still) = scroll(&mut tabs, "down");
    assert!(stopped.starts_with("Nothing moved"), "{stopped}");
    assert_eq!(still.to_bits(), last.to_bits());
    let (_, top) = scroll(&mut tabs, "top");
    assert!(top < 1.0);
    draw(
        &mut tabs,
        "<div id=list style='height:90vh;overflow:auto'><div style='height:9000px'></div></div><div style='height:9000px'></div>",
    );
    let (page_first, inner) = scroll(&mut tabs, "down");
    assert_eq!(page_first, "Scrolled down");
    assert!(inner < 1.0);
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn reads_of_a_page_that_keeps_reloading_answer_from_one_document() {
    let fixture = serve(|_| {
        (
            "text/html",
            "<p id=p data-a=x>hi</p><script>setTimeout(()=>location.reload(),150)</script>".into(),
        )
    });
    let mut tabs = Blocked::serving(fixture);
    let page = tabs.page();
    for _ in 0..60 {
        for (method, params) in [
            ("get_text", json!({"pageId":page,"selector":"#p"})),
            (
                "get_attribute",
                json!({"pageId":page,"selector":"#p","name":"data-a"}),
            ),
        ] {
            let (reply, _) = tabs.call(method, params);
            let unparsed = reply["error"]["data"]["detail"]["code"] == "element_not_found";
            let read = reply["result"] == "hi" || reply["result"]["value"] == "x";
            assert!(read || unparsed, "{reply}");
        }
    }
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_wasm_pattern_that_nearly_matches_everywhere_is_found_before_the_page_counts_as_stuck() {
    let mut tabs = Blocked::current();
    let page = tabs.page();
    tabs.ok(
        "exec",
        json!({"pageId":page,"code":"() => {
            window.memory = new WebAssembly.Memory({initial: 256});
            new Uint8Array(window.memory.buffer).set([7, 7, 7, 7], 100);
            new Uint8Array(window.memory.buffer).set([1], (16 << 20) - 1);
        }"}),
    );
    let mut find = |pattern: &str| {
        let found = tabs.ok("wasm.find", json!({"pageId":page,"pattern":pattern}));
        found.as_str().unwrap().to_owned()
    };
    assert_eq!(
        find("0707"),
        "Found 3 matches (searched 16777216 bytes):\n  0x00000064\n  0x00000065\n  0x00000066\n"
    );
    let nearly = format!("{}01", "00".repeat(16383));
    assert_eq!(
        find(&nearly),
        "Found 1 matches (searched 16777216 bytes):\n  0x00ffc000\n"
    );
    tabs.finish();
}

#[test]
#[ignore = "requires Chrome"]
fn a_page_too_tall_for_a_picture_format_says_which_one_takes_it() {
    let mut tabs = Blocked::current();
    let page = tabs.page();
    tabs.ok(
        "exec",
        json!({"pageId":page,"code":"() => { document.body.style.height = '17000px'; }"}),
    );
    let mut whole = |format: &str| {
        let wanted = json!({"pageId":page,"inline":true,"full_page":true,"format":format});
        tabs.call("screenshot", wanted).0
    };
    let refused = whole("webp");
    let detail = &refused["error"]["data"]["detail"];
    assert_eq!(detail["retryable"], false, "{refused}");
    assert!(
        detail["hint"].as_str().unwrap().contains("PNG"),
        "{refused}"
    );
    png(&whole("png"));
    tabs.finish();
}
