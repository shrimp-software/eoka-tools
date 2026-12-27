use crate::support::*;

fn warm_sidecar(state: &Path, scratch: &Path, browsers: &str) -> Sidecar {
    let settings = [(eoka_protocol::env::WARM_BROWSERS, browsers)];
    let mut server = Sidecar::start_with(state, scratch, scratch, &settings);
    server.request(900, "server.hello", json!({"protocol": PROTOCOL_VERSION}));
    server
}

fn chromes(server: &Sidecar) -> Vec<i32> {
    let parent = server.child.id().to_string();
    let mut found: Vec<i32> = std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let mut fields = stat.rsplit_once(") ")?.1.split(' ');
            let running = fields.next()? != "Z";
            let owned = fields.next()? == parent;
            let command = std::fs::read_to_string(entry.path().join("cmdline")).ok()?;
            (running && owned && command.contains("--user-data-dir=")).then_some(pid)
        })
        .collect();
    found.sort_unstable();
    found
}

fn warmed(server: &Sidecar) -> i32 {
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        if let [first, ..] = chromes(server)[..] {
            return first;
        }
        assert!(Instant::now() < deadline, "no browser was warmed");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires Chrome"]
fn any_number_of_warm_browsers_starts_the_one_the_launch_takes() {
    let (_root, state, scratch) = directories();
    for browsers in ["1", "4"] {
        let mut server = warm_sidecar(&state, &scratch, browsers);
        let warm = warmed(&server);
        let launched = server.request(1, "browser.launch", json!({}));
        assert_eq!(launched["result"]["ownership"], "owned", "{launched}");
        assert_eq!(chromes(&server), [warm], "{browsers} warm browsers");
        let page = server.request(2, "browser.new_page", json!({}));
        assert!(page["result"]["pageId"].is_string(), "{page}");
        assert_eq!(chromes(&server), [warm], "{browsers} warm browsers");
        assert_eq!(
            server.request(3, "browser.close", json!({}))["result"],
            json!({})
        );
        server.exit();
        assert_process_gone(warm);
    }
}

#[test]
#[ignore = "requires Chrome"]
fn a_launch_replaces_a_warm_browser_that_died() {
    let (_root, state, scratch) = directories();
    let mut server = warm_sidecar(&state, &scratch, "1");
    let warm = warmed(&server);
    let killed = Command::new("kill")
        .args(["-KILL", &warm.to_string()])
        .status();
    assert!(killed.unwrap().success());
    let launched = server.request(1, "browser.launch", json!({}));
    assert_eq!(launched["result"]["ownership"], "owned", "{launched}");
    let running = chromes(&server);
    assert_eq!(running.len(), 1);
    assert_ne!(running, [warm]);
    server.shutdown(2);
}

#[test]
#[ignore = "requires Chrome"]
fn a_session_that_cannot_use_the_warm_browser_closes_it() {
    let (root, state, scratch) = directories();
    let profile = root.path().join("profile");
    let mut custom = warm_sidecar(&state, &scratch, "1");
    let unused = warmed(&custom);
    let launched = custom.request(
        1,
        "browser.launch",
        json!({"userDataDir": profile, "extraArgs": ["--remote-debugging-port=0"]}),
    );
    assert_eq!(launched["result"]["ownership"], "owned", "{launched}");
    assert_process_gone(unused);
    let own = chromes(&custom);
    assert_eq!(own.len(), 1);

    let endpoint = std::fs::read_to_string(profile.join("DevToolsActivePort")).unwrap();
    let (port, path) = endpoint.split_once('\n').unwrap();
    let mut borrower = warm_sidecar(&root.path().join("borrower"), &scratch, "1");
    let unused = warmed(&borrower);
    let connected = borrower.request(
        1,
        "browser.connect",
        json!({"wsEndpoint": format!("ws://127.0.0.1:{port}{path}")}),
    );
    assert_eq!(connected["result"]["ownership"], "borrowed", "{connected}");
    assert_process_gone(unused);
    assert!(chromes(&borrower).is_empty());
    borrower.shutdown(2);

    assert_eq!(chromes(&custom), own);
    custom.shutdown(3);
}

#[test]
#[ignore = "requires Chrome"]
fn a_sidecar_that_never_launches_closes_its_warm_browser() {
    let (_root, state, scratch) = directories();
    let mut server = warm_sidecar(&state, &scratch, "1");
    let warm = warmed(&server);
    server.shutdown(1);
    assert_process_gone(warm);
}
