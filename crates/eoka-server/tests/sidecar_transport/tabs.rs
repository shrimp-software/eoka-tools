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
