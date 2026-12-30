use crate::support::*;

const TABS: usize = 20;

fn tabs(server: &mut Sidecar, id: u64) -> Vec<String> {
    let listed = server.request(id, "browser.tabs", json!({}));
    listed["result"]["tabs"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|tab| tab["id"].as_str().unwrap().to_owned())
        .collect()
}

fn open_from_outside(address: &str, url: &str) {
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    write!(
        stream,
        "PUT /json/new?{url} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut status = String::new();
    BufReader::new(stream).read_line(&mut status).unwrap();
    assert!(status.contains("200"), "{status}");
}

#[test]
#[ignore = "requires Chrome"]
fn tabs_opened_by_others_all_get_the_session_identity() {
    let (root, state, scratch) = directories();
    let profile = root.path().join("profile");
    let origin = fixture_server();
    let mut params = json!({
        "headless":true,"userDataDir":profile,"timezone":"Pacific/Kiritimati",
        "extraArgs":["--remote-debugging-port=0"],
    });
    if let Ok(executable) = std::env::var("EOKA_TEST_CHROME_PATH") {
        params["executablePath"] = json!(executable);
    }
    let mut owner = Sidecar::start(&state, &scratch);
    let launched = owner.request(1, "browser.launch", params);
    assert_eq!(launched["result"]["ownership"], "owned", "{launched}");
    let endpoint = std::fs::read_to_string(profile.join("DevToolsActivePort")).unwrap();
    let (port, path) = endpoint.trim().split_once('\n').unwrap();
    let address = format!("127.0.0.1:{port}");
    for tab in 0..TABS {
        open_from_outside(&address, &format!("http://{origin}/{tab}"));
    }

    let open = tabs(&mut owner, 2);
    assert!(open.len() >= TABS, "{open:?}");
    let mut id = 2;
    for page in &open {
        id += 1;
        let zone = owner.request(
            id,
            "eval",
            json!({"pageId":page,"raw":true,"json":true,
                "code":"Intl.DateTimeFormat().resolvedOptions().timeZone"}),
        );
        assert_eq!(zone["result"], "Pacific/Kiritimati", "{zone}");
    }

    let mut guest = Sidecar::start(&root.path().join("guest"), &scratch);
    let connected = guest.request(
        1,
        "browser.connect",
        json!({"wsEndpoint":format!("ws://{address}{path}")}),
    );
    assert_eq!(connected["result"]["ownership"], "borrowed", "{connected}");
    assert_eq!(tabs(&mut guest, 2), open);
    guest.shutdown(3);
    assert_eq!(tabs(&mut owner, id + 1), open);
    owner.shutdown(id + 2);
}

fn eval(server: &mut Sidecar, id: u64, page: &str, code: &str) -> Value {
    server.request(
        id,
        "eval",
        json!({"pageId":page,"raw":true,"json":true,"code":code}),
    )
}

fn unresponsive(server: &mut Sidecar, id: u64) -> Vec<(String, bool)> {
    let listed = server.request(id, "browser.tabs", json!({}));
    listed["result"]["tabs"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|tab| {
            let id = tab["id"].as_str().unwrap().to_owned();
            (id, tab["unresponsive"] == json!(true))
        })
        .collect()
}

#[test]
#[ignore = "requires Chrome"]
fn connecting_to_a_browser_with_a_frozen_tab_keeps_the_others_usable() {
    let (root, state, scratch) = directories();
    let profile = root.path().join("profile");
    let origin = fixture_server();
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let gate = held.local_addr().unwrap();
    let mut params = json!({
        "headless":true,"userDataDir":profile,"extraArgs":["--remote-debugging-port=0"],
    });
    if let Ok(executable) = std::env::var("EOKA_TEST_CHROME_PATH") {
        params["executablePath"] = json!(executable);
    }
    let mut owner = Sidecar::start(&state, &scratch);
    let launched = owner.request(1, "browser.launch", params);
    assert_eq!(launched["result"]["ownership"], "owned", "{launched}");
    let mut id = 1;
    let mut pages = Vec::new();
    for tab in 0..4 {
        id += 1;
        let url = format!("http://{origin}/{tab}");
        let opened = owner.request(id, "browser.new_page", json!({"url":url}));
        pages.push(opened["result"]["pageId"].as_str().unwrap().to_owned());
    }
    let frozen = pages[1].clone();
    let freeze = format!(
        "setTimeout(()=>{{const held=new XMLHttpRequest();held.open('GET','http://{gate}/',false);\
         try{{held.send()}}catch{{}}}},0)&&1"
    );
    eval(&mut owner, id + 1, &frozen, &freeze);
    let (holding, _) = held.accept().unwrap();

    let endpoint = std::fs::read_to_string(profile.join("DevToolsActivePort")).unwrap();
    let (port, path) = endpoint.trim().split_once('\n').unwrap();
    let mut guest = Sidecar::start(&root.path().join("guest"), &scratch);
    let connected = guest.request(
        1,
        "browser.connect",
        json!({"wsEndpoint":format!("ws://127.0.0.1:{port}{path}")}),
    );
    assert_eq!(connected["result"]["ownership"], "borrowed", "{connected}");
    let listed = unresponsive(&mut guest, 2);
    for page in &pages {
        assert!(
            listed.contains(&(page.clone(), *page == frozen)),
            "{page}: {listed:?}"
        );
    }
    let title = eval(&mut guest, 3, &pages[2], "document.title");
    assert_eq!(title["result"], "fixture", "{title}");
    let refused = eval(&mut guest, 4, &frozen, "document.title");
    assert_eq!(refused["error"]["code"], "PageUnresponsive", "{refused}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains(&frozen), "{message}");

    drop((holding, held));
    let title = eval(&mut guest, 5, &frozen, "document.title");
    assert_eq!(title["result"], "fixture", "{title}");
    assert!(unresponsive(&mut guest, 6).iter().all(|(_, stuck)| !stuck));
    guest.shutdown(7);
    owner.shutdown(id + 2);
}

#[test]
#[ignore = "requires Chrome"]
fn a_page_that_closed_itself_stays_the_callers_to_handle() {
    let mut tabs = Blocked::current();
    let opener = tabs.page();
    let before: Vec<String> = tabs.ok("browser.tabs", json!({}))["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tab| tab["id"].as_str().unwrap().to_owned())
        .collect();
    tabs.ok(
        "eval",
        json!({"pageId":opener,"function":true,"code":"()=>{const go=document.createElement('button');go.id='signin';go.textContent='Sign in';go.onclick=()=>{const child=window.open('about:blank');child.document.body.innerHTML='<button id=allow onclick=\"window.close()\">Allow</button>';document.querySelector('#s').textContent='Opened'};document.body.append(go);return 1}"}),
    );
    let (opened, _) = tabs.act(
        &opener,
        json!({"kind":"click","target":css("#signin")}),
        Some(shows("#s", "Opened")),
        5000,
    );
    assert_eq!(opened["outcome"], "verified_complete", "{opened}");
    let deadline = Instant::now() + Duration::from_secs(30);
    let popup = loop {
        let listed = tabs.ok("browser.tabs", json!({}));
        let opened = listed["tabs"].as_array().unwrap().iter().find_map(|tab| {
            tab["id"]
                .as_str()
                .filter(|id| !before.contains(&(*id).to_owned()))
        });
        if let Some(opened) = opened {
            break opened.to_owned();
        }
        assert!(Instant::now() < deadline, "{listed}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let (record, _) = tabs.act(
        &popup,
        json!({"kind":"click","target":css("#allow")}),
        Some(shows("#s", "Signed in")),
        3000,
    );
    assert_eq!(record["error_code"], "action_timeout", "{record}");
    assert_eq!(record["outcome"], "outcome_unknown", "{record}");
    for (method, params) in [
        ("info", json!({"pageId":popup})),
        ("eval", json!({"pageId":popup,"code":"1"})),
        ("agent.observe", json!({"pageId":popup})),
        ("browser.close_tab", json!({"pageId":popup})),
    ] {
        let (reply, _) = tabs.call(method, params);
        assert_eq!(reply["error"]["code"], "Cdp", "{method}: {reply}");
        assert_eq!(
            reply["error"]["data"]["detail"]["code"], "target_closed",
            "{method}: {reply}"
        );
    }
    tabs.title(&opener, QUICK);
    tabs.finish();
}
