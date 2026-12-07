use crate::support::*;

fn result(server: &mut Sidecar, id: u64, method: &str, params: Value) -> Value {
    let reply = server.request(id, method, params);
    assert!(reply.get("result").is_some(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
#[ignore = "requires Chrome; sidecar actions are recorded, saved and replayed"]
fn sidecar_steps_are_recorded_saved_and_replayed() {
    let (root, state, scratch) = directories();
    let mut server = Sidecar::start(&state, &scratch);
    let page = launch(&mut server, &root.path().join("profile"));
    let url = format!("http://{}/page", fixture_server());
    let clicked = json!({"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"clicked"});

    let navigated = result(
        &mut server,
        10,
        "actions.perform",
        json!({"pageId":page,"operation_id":uuid(),"action":{"kind":"navigate","url":url}}),
    );
    wait(&mut server, 11, &navigated);
    let view = result(&mut server, 12, "agent.observe", json!({"pageId":page}));
    let name = view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == "Name")
        .unwrap_or_else(|| panic!("no Name field: {view}"))["target"]
        .clone();
    let filled = result(
        &mut server,
        13,
        "agent.step",
        json!({"pageId":page,"action":{"kind":"fill","target":name,"text":"ada"}}),
    );
    assert_eq!(filled["status"], "verified_complete", "{filled}");
    let pressed = result(
        &mut server,
        14,
        "actions.perform",
        json!({"pageId":page,"operation_id":uuid(),"action":{"kind":"click","target":{"query":{"kind":"css","selector":"#go"}}},
               "options":{"expect":clicked,"timeout_ms":3000}}),
    );
    wait(&mut server, 15, &pressed);
    result(
        &mut server,
        16,
        "eval",
        json!({"pageId":page,"code":"() => document.title"}),
    );

    let shown = result(&mut server, 20, "script.show", json!({"pageId":page}));
    let steps = shown["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3, "{shown}");
    assert_eq!(steps[0]["step"], "goto");
    assert_eq!(steps[0]["command"], "perform");
    assert_eq!(steps[1]["command"], "step");
    assert_eq!(steps[1]["action"]["value"], "<3 characters>");
    assert_eq!(
        steps[1]["action"]["target"]["query"],
        json!({"kind":"role","role":"textbox","name":"Name","exact":false})
    );

    let saved = result(
        &mut server,
        21,
        "script.save",
        json!({"pageId":page,"name":"fixture"}),
    );
    assert_eq!(saved["params"], json!(["name"]), "{saved}");
    let yaml = saved["yaml"].as_str().unwrap().to_owned();
    assert!(!yaml.contains("ada"), "{yaml}");
    assert!(yaml.contains("role: textbox"), "{yaml}");

    result(
        &mut server,
        22,
        "exec",
        json!({"pageId":page,"code":"() => { location.href = 'about:blank' }"}),
    );
    let replayed = result(
        &mut server,
        23,
        "script.run",
        json!({"pageId":page,"yaml":yaml,"params":{"name":"grace"}}),
    );
    assert_eq!(replayed["status"], "verified_complete", "{replayed}");
    assert_eq!(replayed["completed"], 3);
    let value = result(
        &mut server,
        24,
        "eval",
        json!({"pageId":page,"code":"() => document.querySelector('#name').value + '/' + document.querySelector('#status').textContent"}),
    );
    assert_eq!(value, "grace/clicked");
    let again = result(&mut server, 25, "script.show", json!({"pageId":page}));
    assert_eq!(again["steps"].as_array().unwrap().len(), 3, "{again}");

    let broken = yaml.replace("'#go'", "'#gone'");
    assert_ne!(broken, yaml, "{yaml}");
    let stopped = result(
        &mut server,
        26,
        "script.run",
        json!({"pageId":page,"yaml":broken,"params":{"name":"x"}}),
    );
    assert_eq!(stopped["status"], "not_dispatched", "{stopped}");
    assert_eq!(stopped["completed"], 2);
    assert_eq!(stopped["failed_step"]["index"], 3);
    assert_eq!(stopped["failed_step"]["locator"], "css:#gone");
    assert!(stopped["observation"]["controls"].is_array(), "{stopped}");
    assert!(stopped["next"].as_str().unwrap().contains("script.save"));

    let missing = server.request(27, "script.run", json!({"pageId":page,"yaml":yaml}));
    assert!(
        missing["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Missing required params: name"),
        "{missing}"
    );
    let cleared = result(&mut server, 28, "script.clear", json!({"pageId":page}));
    assert_eq!(cleared["cleared"], 2);
    server.shutdown(29);
}

fn serve(listener: std::net::TcpListener, page: impl Fn(&str) -> String + Send + Sync + 'static) {
    let page = std::sync::Arc::new(page);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let page = page.clone();
            std::thread::spawn(move || {
                let mut request = [0u8; 4096];
                let read = std::io::Read::read(&mut stream, &mut request).unwrap_or(0);
                let head = String::from_utf8_lossy(&request[..read]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let body = page(&path);
                let _ = std::io::Write::write_all(
                    &mut stream,
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
            });
        }
    });
}

fn checkout_servers() -> (String, String) {
    let shop = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let auth = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let shop_url = format!("http://127.0.0.1:{}", shop.local_addr().unwrap().port());
    let login_url = format!(
        "http://localhost:{}/login",
        auth.local_addr().unwrap().port()
    );
    let embedded = login_url.clone();
    serve(shop, move |path| {
        if path.starts_with("/coupon") {
            "<!doctype html><label>Coupon code <input id=code></label>".into()
        } else {
            format!(
                "<!doctype html><title>checkout</title><h1>Checkout</h1><p id=result></p>\
                 <iframe id=coupon src='/coupon?visit=1'></iframe>\
                 <iframe id=login src='{embedded}?state=abc'></iframe>\
                 <script>addEventListener('message', event => {{ const result = document.getElementById('result'); result.dataset.creds = event.data; result.textContent = 'signed in'; }});</script>"
            )
        }
    });
    serve(auth, |_| {
        "<!doctype html><label>Email <input id=email></label><label>Password <input id=password type=password></label>\
         <button onclick=\"parent.postMessage(document.getElementById('email').value + '/' + document.getElementById('password').value, '*')\">Sign in</button>"
            .into()
    });
    (format!("{shop_url}/checkout"), login_url)
}

fn control(view: &Value, name: &str) -> Value {
    let control = view["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == name)
        .unwrap_or_else(|| panic!("no {name} control: {view}"));
    assert!(control["frame"].is_string(), "{control}");
    control["target"].clone()
}

#[test]
#[ignore = "requires Chrome; steps inside same-origin and cross-origin iframes are saved and replayed"]
fn steps_inside_iframes_are_saved_with_a_frame_address_and_replayed() {
    let (root, state, scratch) = directories();
    let mut server = Sidecar::start(&state, &scratch);
    let page = launch(&mut server, &root.path().join("profile"));
    let (url, login_url) = checkout_servers();
    let navigated = result(
        &mut server,
        10,
        "actions.perform",
        json!({"pageId":page,"operation_id":uuid(),"action":{"kind":"navigate","url":url}}),
    );
    wait(&mut server, 11, &navigated);
    let mut view = Value::Null;
    for attempt in 0..50 {
        view = result(&mut server, 12, "agent.observe", json!({"pageId":page}));
        let names: Vec<&str> = view["controls"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|control| control["name"].as_str())
            .collect();
        if ["Coupon code", "Email", "Password", "Sign in"]
            .iter()
            .all(|name| names.contains(name))
        {
            break;
        }
        assert!(attempt < 49, "iframes never loaded: {view}");
        std::thread::sleep(Duration::from_millis(100));
    }
    let signed_in = json!({"kind":"text","target":{"query":{"kind":"css","selector":"#result"}},"value":"signed in"});
    for (id, name, text) in [
        (13, "Coupon code", "SAVE10"),
        (14, "Email", "ada@x.test"),
        (15, "Password", "pw1"),
    ] {
        let filled = result(
            &mut server,
            id,
            "agent.step",
            json!({"pageId":page,"action":{"kind":"fill","target":control(&view, name),"text":text}}),
        );
        assert_eq!(filled["status"], "verified_complete", "{filled}");
    }
    let clicked = result(
        &mut server,
        16,
        "agent.step",
        json!({"pageId":page,"action":{"kind":"click","target":control(&view, "Sign in")},"expect":signed_in}),
    );
    assert_eq!(clicked["status"], "verified_complete", "{clicked}");

    let shown = result(&mut server, 20, "script.show", json!({"pageId":page}));
    let steps = shown["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 5, "{shown}");
    assert!(
        steps.iter().all(|step| step["unstable"].is_null()),
        "{shown}"
    );
    assert_eq!(
        steps[1]["frame"]["url"],
        format!("{}", url.replace("/checkout", "/coupon"))
    );
    assert_eq!(steps[2]["frame"]["url"], login_url);
    assert_eq!(steps[4]["action"]["target"]["frame_id"], "@frame");
    assert!(
        steps[4]["options"]["expect"]["target"]["frame_id"].is_null(),
        "{shown}"
    );

    let saved = result(
        &mut server,
        21,
        "script.save",
        json!({"pageId":page,"name":"checkout"}),
    );
    assert_eq!(
        saved["params"],
        json!(["coupon_code", "email", "password"]),
        "{saved}"
    );
    let yaml = saved["yaml"].as_str().unwrap().to_owned();
    assert!(yaml.contains(&format!("url: {login_url}\n")), "{yaml}");
    assert!(!yaml.contains("ada@x.test"), "{yaml}");

    result(
        &mut server,
        22,
        "exec",
        json!({"pageId":page,"code":"() => { location.href = 'about:blank' }"}),
    );
    let replayed = result(
        &mut server,
        23,
        "script.run",
        json!({"pageId":page,"yaml":yaml,"params":{"coupon_code":"FREE","email":"grace@y.test","password":"pw2"}}),
    );
    assert_eq!(replayed["status"], "verified_complete", "{replayed}");
    assert_eq!(replayed["completed"], 5);
    assert_eq!(
        replayed["steps"][2]["frame"],
        format!("iframe (url {login_url})")
    );
    let landed = result(
        &mut server,
        24,
        "eval",
        json!({"pageId":page,"code":"() => document.getElementById('result').dataset.creds + '|' + document.getElementById('coupon').contentDocument.getElementById('code').value"}),
    );
    assert_eq!(landed, "grace@y.test/pw2|FREE");

    let moved = yaml.replace(&login_url, &format!("{login_url}-moved"));
    let stopped = result(
        &mut server,
        25,
        "script.run",
        json!({"pageId":page,"yaml":moved,"params":{"coupon_code":"X","email":"e","password":"p"},"timeout_ms":5000}),
    );
    assert_eq!(stopped["status"], "not_dispatched", "{stopped}");
    assert_eq!(stopped["completed"], 2, "{stopped}");
    assert_eq!(stopped["failed_step"]["error"]["code"], "frame_not_found");
    assert!(
        stopped["failed_step"]["frame"]
            .as_str()
            .unwrap()
            .contains("-moved"),
        "{stopped}"
    );
    assert!(stopped["observation"]["controls"].is_array(), "{stopped}");
    server.shutdown(26);
}

fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn wait(server: &mut Sidecar, id: u64, record: &Value) {
    let finished = if record["state"] == "running" {
        result(
            server,
            id,
            "operations.wait",
            json!({"id":record["id"],"timeout_ms":30000}),
        )
    } else {
        record.clone()
    };
    assert_eq!(finished["outcome"], "verified_complete", "{finished}");
}
