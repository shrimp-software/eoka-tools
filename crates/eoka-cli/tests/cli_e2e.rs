#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::{json, Value};
use support::{Reply, Session, Site};

const HAR_PAGE: &str = r"<html><body><script>
fetch('/api/data?from=page', {
  method: 'POST',
  headers: {'Content-Type': 'application/json'},
  body: JSON.stringify({from: 'page'})
});
</script></body></html>";

fn har_route(path: &str) -> Option<Reply> {
    if path.starts_with("/api/data") {
        Some(Reply {
            status: "201 Created",
            content_type: "application/json",
            body: r#"{"ok":true,"source":"e2e"}"#,
        })
    } else if path == "/page" {
        Reply::html(HAR_PAGE)
    } else {
        Reply::not_found()
    }
}

fn succeeds(session: &Session, args: &[&str]) {
    let output = session.command(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?}: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cdp_url_reports_the_browser_it_was_given_on_another_host() {
    let url = "wss://browser.example/devtools/browser/abc";
    let session = Session::agent("cdp-url").flags(&["--cdp", url]);
    assert_eq!(session.run(&["cdp-url"]), json!(url));
}

#[test]
fn commands_that_need_no_browser_do_not_look_for_one() {
    for flags in [&["--auto-connect"][..], &["--cdp", "auto"]] {
        let session = Session::agent("no-browser-needed").flags(flags);
        assert_eq!(session.run(&["status"])["running"], false);
        assert_eq!(session.run(&["kill"])["killed"], false);
        session.run(&["api", "list"]);
    }
}

#[test]
fn tools_manifest_matches_protocol_catalog() {
    let session = Session::new("eoka-manifest-test");
    let (output, actual, _) = session.output(&["tools", "manifest", "--json"]);
    assert!(output.status.success(), "{actual}");
    let expected = json!({
        "tools": eoka_protocol::manifest_for_operations("eoka", false)
    });

    assert_eq!(actual, expected);
}

#[test]
fn the_tool_manifest_agents_read_is_locked() {
    let session = Session::new("eoka-manifest-lock");
    let (output, manifest, _) = session.output(&["tools", "manifest", "--all", "--json"]);
    assert!(output.status.success(), "{manifest}");
    let actual: String = manifest["tools"]
        .as_array()
        .expect("the manifest lists tools")
        .iter()
        .map(|tool| tool.to_string() + "\n")
        .collect();
    let lock = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/locks/manifest.jsonl");
    if std::env::var_os("EOKA_UPDATE_LOCKS").is_some() {
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&lock).unwrap_or_default();
    let changed: Vec<String> = expected
        .lines()
        .filter(|line| !actual.lines().any(|other| other == *line))
        .map(|line| format!("- {}", line.chars().take(240).collect::<String>()))
        .chain(
            actual
                .lines()
                .filter(|line| !expected.lines().any(|other| other == *line))
                .map(|line| format!("+ {}", line.chars().take(240).collect::<String>())),
        )
        .collect();
    assert!(
        expected == actual,
        "The tool manifest changed. If that is intended, rerun with EOKA_UPDATE_LOCKS=1 and list it in the pull request.\n{}",
        changed.join("\n")
    );
}

#[test]
fn tack_executes_without_browser_tools() {
    let session = Session::new("eoka-tack-test");
    let actual = session.run(&["tack", "--raw-json", "return 5"]);

    assert_eq!(actual["ok"], json!(true));
    assert_eq!(actual["result"], json!(5));
}

#[test]
fn a_malformed_step_says_what_a_step_looks_like() {
    let output = Session::new("malformed-step")
        .command(&[
            "step",
            r#"{"action":{"kind":"click","target":"text:Go"},"expect":{"kind":"focused","value":true}}"#,
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("missing field `target`"), "{stderr}");
    assert!(stderr.contains(r#""mode":"explore""#), "{stderr}");
    assert!(stderr.contains(r#"{"kind":"url""#), "{stderr}");
}

#[test]
fn agent_mode_implies_json_and_meta() {
    let session = Session::new("eoka-agent-test");
    let (output, actual, _) = session.output(&["--agent", "doctor"]);
    assert!(output.status.success(), "{actual}");

    assert_eq!(actual["ok"], json!(true));
    assert_eq!(actual["meta"]["session"], json!(session.name));
    assert_eq!(actual["meta"]["cmd"], json!("doctor"));
    assert!(actual["data"]["tools"]["default"].as_u64().unwrap() > 0);
}

#[test]
fn agent_mode_formats_early_launch_errors_as_json() {
    let session = Session::new("eoka-agent-early-error-test");
    let (output, actual, _) = session.output(&["--agent", "--cdp", "not-a-cdp-spec", "doctor"]);

    assert!(!output.status.success());
    assert_eq!(actual["ok"], json!(false));
    assert_eq!(actual["error_detail"]["code"], json!("invalid_input"));
}

#[test]
fn tack_capability_exposes_opt_in_network_tools() {
    let session = Session::new("eoka-tack-network-test");
    let actual = session.run(&[
        "tack",
        "--raw-json",
        "--capability",
        "network",
        "const hits = await tools.search({ query: \"network.record\", limit: 5 }); return hits.data.map(t => t.path);",
    ]);
    let paths = actual["result"].as_array().unwrap();

    assert!(paths
        .iter()
        .any(|path| path.as_str() == Some("eoka.network.record.start")));
}

#[test]
fn tack_rejects_unknown_capability() {
    let session = Session::new("eoka-tack-bad-capability-test");
    let (output, actual, _) =
        session.output(&["tack", "--raw-json", "--capability", "nope", "return 1"]);

    assert!(!output.status.success());
    assert_eq!(actual["ok"], json!(false));
    assert_eq!(actual["error_detail"]["code"], json!("invalid_input"));
}

#[test]
#[ignore = "requires Chrome"]
fn spawns_daemon_and_completes_a_real_command() {
    let session = Session::new("eoka-e2e-test");

    session.run(&["--json", "open", "about:blank"]);
    assert_eq!(session.run(&["--json", "status"])["running"], json!(true));
    assert_eq!(session.run(&["--json", "kill"])["killed"], json!(true));
    let (_, status_after, _) = session.output(&["--json", "status"]);
    assert_eq!(status_after["data"]["running"], json!(false));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Chrome; a profile copy left by a killed session"]
fn a_profile_session_removes_the_copy_a_killed_session_left() {
    let temp = tempfile::tempdir().unwrap();
    let profile = temp.path().join("profile");
    let leftover = temp.path().join("eoka-profile-clone-left");
    for directory in [&profile, &leftover] {
        std::fs::create_dir_all(directory.join("Default")).unwrap();
    }
    std::fs::write(leftover.join(".eoka-owner"), "").unwrap();
    let clones = || {
        std::fs::read_dir(temp.path())
            .unwrap()
            .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
            .filter(|name| name.starts_with("eoka-profile-clone-"))
            .collect::<Vec<_>>()
    };
    let session = Session::new("profile")
        .env("TMPDIR", temp.path().display())
        .flags(&["--from-profile", profile.to_str().unwrap()]);

    session.run(&["--json", "open", "about:blank"]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while clones().iter().any(|name| name.contains("-left")) {
        assert!(std::time::Instant::now() < deadline, "{:?}", clones());
        std::thread::yield_now();
    }
    assert_eq!(clones().len(), 1, "the live copy stays: {:?}", clones());
    session.run(&["--json", "close"]);
}

#[test]
#[ignore = "requires Chrome; the JavaScript policy applies to reloads and new tabs"]
fn the_javascript_policy_follows_reloads_and_new_tabs() {
    let session = Session::new("eoka-js-policy-test");
    let page = "data:text/html,<title>plain</title><script>document.title='scripted'</script>";
    let title = || {
        session.run(&["--json", "info"])["title"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    succeeds(&session, &["--no-js", "open", page]);
    assert_eq!(title(), "plain");
    succeeds(&session, &["tab", "new", page]);
    assert_eq!(title(), "plain");
    succeeds(&session, &["js", "mode", "allow-all"]);
    succeeds(&session, &["reload"]);
    assert_eq!(title(), "scripted");
}

#[test]
#[ignore = "requires Chrome"]
fn network_record_exports_local_fetch_to_har() {
    let session = Session::new("eoka-har-e2e-test");
    let site = Site::start(har_route);
    let page_url = site.url("/page");
    let har_path = session.directory.path().join("capture.har");
    let json_path = session.directory.path().join("capture.json");
    let har_arg = har_path.to_string_lossy().into_owned();
    let json_arg = json_path.to_string_lossy().into_owned();

    succeeds(&session, &["open", "about:blank"]);
    let started = session.run(&[
        "--json",
        "network",
        "record",
        "start",
        "--pattern",
        "*/api/*",
    ]);
    assert_eq!(started["status"]["active"], true);

    session.run(&["--json", "open", &page_url]);

    let waited = session.run(&[
        "--json",
        "network",
        "wait",
        "--pattern",
        "*/api/*",
        "--status",
        "201",
        "--timeout",
        "5000",
        "--include-existing",
    ]);
    assert_eq!(waited["matched"], json!(true));
    assert_eq!(waited["entry"]["status"], 201);
    assert!(waited["meta"]["namespace"]
        .as_str()
        .unwrap_or_default()
        .starts_with("session:eoka-har-e2e-test-"));

    let log = session.run(&[
        "--json",
        "network",
        "log",
        "--pattern",
        "*/api/*",
        "--compact",
    ]);
    assert!(
        log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["url"]
                .as_str()
                .unwrap_or_default()
                .contains("/api/data?from=page")),
        "network log did not include api request: {log}"
    );

    let mut entry = None;
    for _ in 0..20 {
        let _ = std::fs::remove_file(&har_path);
        session.run(&["--json", "network", "har", &har_arg]);
        let har: Value =
            serde_json::from_slice(&std::fs::read(&har_path).expect("har file should exist"))
                .expect("har should be valid JSON");
        entry = har["log"]["entries"]
            .as_array()
            .expect("har entries should be an array")
            .iter()
            .find(|entry| {
                entry["request"]["url"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("/api/data?from=page")
            })
            .cloned();
        if entry.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let entry = entry.expect("har should include api request");

    assert_eq!(entry["request"]["method"], "POST");
    assert_eq!(entry["response"]["status"], 201);
    assert_eq!(
        entry["response"]["content"]["text"],
        r#"{"ok":true,"source":"e2e"}"#
    );
    assert_eq!(entry["_eoka"]["resource_type"], "Fetch");

    session.run(&["--json", "network", "export", &json_arg, "--format", "json"]);
    let exported: Value =
        serde_json::from_slice(&std::fs::read(&json_path).expect("json export should exist"))
            .expect("json export should be valid JSON");
    assert_eq!(exported["version"], 1);
    assert!(exported["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["url"]
            .as_str()
            .unwrap_or_default()
            .contains("/api/data?from=page")));

    let stopped = session.run(&["--json", "network", "record", "stop"]);
    assert_eq!(stopped["status"]["active"], false);
    session.run(&["--json", "network", "clear"]);
    let log = session.run(&["--json", "network", "log"]);
    assert_eq!(log["entries"].as_array().unwrap().len(), 0);
    succeeds(&session, &["open", "about:blank"]);
}

#[test]
#[ignore = "requires Chrome"]
fn save_state_keeps_every_sites_cookies() {
    let session = Session::new("eoka-state-e2e-test");
    let site = Site::start(|_| Reply::html("<title>state</title>"));
    let state = session.directory.path().join("state.json");
    let state = state.to_string_lossy().into_owned();
    succeeds(&session, &["open", &site.url("/")]);
    succeeds(&session, &["set-cookie", "here", "1"]);
    succeeds(
        &session,
        &["set-cookie", "sso", "2", "--domain", "accounts.example"],
    );
    succeeds(&session, &["save-state", &state]);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
    let mut names: Vec<&str> = saved["cookies"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|cookie| cookie["name"].as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["here", "sso"]);
}

#[test]
#[ignore = "requires Chrome"]
fn console_clear_with_a_level_keeps_the_other_levels_and_unknown_levels_are_refused() {
    let session = Session::new("eoka-console-e2e-test");
    succeeds(&session, &["open", "about:blank"]);
    succeeds(&session, &["console"]);
    succeeds(
        &session,
        &[
            "exec",
            "console.warn('w'); console.log('l'); console.warn('w2')",
        ],
    );
    let warnings = session.run(&["--json", "console", "--level", "warning", "--clear"]);
    assert_eq!(warnings.as_array().unwrap().len(), 2, "{warnings}");
    let rest = session.run(&["--json", "console"]);
    assert_eq!(rest[0]["text"], "l", "{rest}");
    assert_eq!(rest.as_array().unwrap().len(), 1, "{rest}");
    let (output, reply, _) = session.output(&["--json", "console", "--level", "warnings"]);
    assert!(!output.status.success());
    assert_eq!(reply["error_detail"]["code"], json!("invalid_params"));
}

#[test]
#[ignore = "requires Chrome"]
fn open_resolves_a_path_against_the_current_page() {
    let session = Session::new("eoka-relative-open-e2e-test");
    let site = Site::start(|_| Reply::html("<title>relative</title>"));
    succeeds(&session, &["open", &site.url("/docs/a/")]);
    succeeds(&session, &["open", "../b?q=1"]);
    let url = session.run(&["--json", "eval", "location.href"]);
    assert_eq!(url, json!(site.url("/docs/b?q=1")));
    succeeds(&session, &["open", "/top"]);
    let url = session.run(&["--json", "eval", "location.href"]);
    assert_eq!(url, json!(site.url("/top")));
    for path in [" ", "https://elsewhere.example/x"] {
        let (output, reply, _) = session.output(&["--json", "spa-navigate", path]);
        assert!(!output.status.success(), "{path}");
        assert_eq!(
            reply["error_detail"]["code"],
            json!("invalid_params"),
            "{reply}"
        );
    }
}

#[test]
#[ignore = "requires Chrome"]
fn delete_cookie_removes_domain_and_deeper_path_cookies_and_says_when_none_matched() {
    let session = Session::new("eoka-delete-cookie-e2e-test");
    let site = Site::start(|_| Reply::html("<title>cookies</title>"));
    let state = session.directory.path().join("state.json");
    let state = state.to_string_lossy().into_owned();
    succeeds(&session, &["open", &site.url("/")]);
    succeeds(&session, &["set-cookie", "deep", "1", "--path", "/sub"]);
    succeeds(
        &session,
        &["set-cookie", "sso", "2", "--domain", ".accounts.example"],
    );
    let deep = session.run_text(&["delete-cookie", "deep"]);
    assert!(deep.starts_with("Deleted cookie: deep"), "{deep}");
    let sso = session.run_text(&["delete-cookie", "sso", "--domain", "accounts.example"]);
    assert!(sso.starts_with("Deleted cookie: sso"), "{sso}");
    let none = session.run_text(&["delete-cookie", "never-set"]);
    assert!(none.contains("nothing deleted"), "{none}");
    succeeds(&session, &["save-state", &state]);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
    assert_eq!(saved["cookies"], json!([]));
}

#[test]
#[ignore = "requires Chrome"]
fn eval_prints_the_whole_value_and_exists_refuses_bad_css() {
    let session = Session::new("eoka-eval-e2e-test");
    succeeds(&session, &["open", "about:blank"]);
    let value = session.run(&["--json", "eval", "({text: 'hi', gone: null})"]);
    assert_eq!(value, json!({"text": "hi", "gone": null}));
    let printed = session.run_text(&["eval", "({text: 'hi', gone: null})"]);
    assert!(printed.contains("\"gone\": null"), "{printed}");
    assert_eq!(session.run_text(&["eval", "null"]).trim(), "null");
    let (output, reply, _) = session.output(&["--json", "exists", "a["]);
    assert!(!output.status.success());
    assert_eq!(reply["error_detail"]["code"], json!("invalid_argument"));
    let (output, reply, _) = session.output(&["--json", "find", " "]);
    assert!(!output.status.success());
    assert_eq!(reply["error_detail"]["code"], json!("invalid_params"));
    for args in [
        &["network", "intercept", "add", " ", "--status", "404"][..],
        &["network", "intercept", "add", "*/api/*", "--status", "999"][..],
        &["network", "export", "--format", "xml", "/tmp/eoka-e2e.xml"][..],
    ] {
        let (output, reply, _) = session.output(&[&["--json"][..], args].concat());
        assert!(!output.status.success(), "{args:?}");
        assert_eq!(
            reply["error_detail"]["code"],
            json!("invalid_params"),
            "{reply}"
        );
    }
    succeeds(
        &session,
        &[
            "exec",
            "window.onfocus = () => { document.title = 'called' }",
        ],
    );
    assert_eq!(
        session.run(&["--json", "eval", "document.title"]),
        json!("")
    );
    assert_eq!(
        session.run(&["--json", "eval", "// sum\n(a) => 2"]),
        json!(2)
    );
    for flags in [["--width", "0"], ["--dpr", "0"]] {
        let (output, reply, _) = session.output(&["--json", "emulate", flags[0], flags[1]]);
        assert!(!output.status.success(), "{flags:?}: {reply}");
    }
}

#[test]
#[ignore = "requires Chrome"]
fn open_headers_add_to_the_persistent_headers_for_one_navigation() {
    let session = Session::new("eoka-headers-e2e-test");
    let site = Site::start(|_| Reply::html("<title>headers</title>"));
    succeeds(&session, &["open", &site.url("/")]);
    succeeds(&session, &["headers", r#"{"X-Keep":"1"}"#]);
    session.run(&[
        "--json",
        "network",
        "record",
        "start",
        "--pattern",
        "*/visit*",
    ]);
    succeeds(
        &session,
        &[
            "open",
            &site.url("/visit-once"),
            "--headers",
            r#"{"X-Once":"2"}"#,
        ],
    );
    succeeds(&session, &["open", &site.url("/visit-after")]);
    let sent = |id: &str| {
        let shown = session.run(&["--json", "network", "show", id]);
        let headers = shown["entry"]["request"]["headers"]
            .as_object()
            .unwrap()
            .clone();
        (
            headers.get("X-Keep").cloned(),
            headers.get("X-Once").cloned(),
        )
    };
    assert_eq!(sent("1"), (Some(json!("1")), Some(json!("2"))));
    assert_eq!(sent("2"), (Some(json!("1")), None));
    let (output, reply, _) = session.output(&[
        "--json",
        "open",
        &site.url("/visit-bad"),
        "--headers",
        r#"{"X-Bad":5}"#,
    ]);
    assert!(!output.status.success(), "{reply}");
}
