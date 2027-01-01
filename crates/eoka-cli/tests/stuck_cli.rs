#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::Value;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use support::{Reply, Session, Site};

const HOME: &str = "<title>home</title><h1>Home</h1><a id=\"hang\" href=\"/hang\">Slow link</a>";
const LEAVE: &str = "<title>leave</title><textarea id=\"note\"></textarea><a id=\"summary\" href=\"/summary\">Summary</a><script>note.addEventListener('input',()=>{window.onbeforeunload=e=>{e.preventDefault();e.returnValue=''}})</script>";
const SUMMARY: &str = "<title>summary</title><h1>Summary</h1>";
const DIALOG: &str = "<title>dialog</title><button id=\"alert\" onclick=\"alert('saved')\">Save</button><button id=\"plain\" onclick=\"document.title='clicked'\">Plain</button>";

fn route(path: &str) -> Option<Reply> {
    match path {
        "/hang" => None,
        "/dialog" => Reply::html(DIALOG),
        "/leave" => Reply::html(LEAVE),
        "/summary" => Reply::html(SUMMARY),
        "/" => Reply::html(HOME),
        _ => Reply::not_found(),
    }
}

fn session(prefix: &str) -> Session {
    Session::agent(prefix).env(eoka_protocol::env::QUEUE_WAIT_MS, 1000)
}

impl Session {
    fn refused(&self, args: &[&str], code: &str, within: Duration) -> Value {
        let (output, response, elapsed) = self.output(args);
        assert!(!output.status.success(), "{args:?} succeeded: {response}");
        assert_eq!(
            response["error_detail"]["code"], code,
            "{args:?}: {response}"
        );
        assert!(
            elapsed < within,
            "{args:?} took {elapsed:?}, expected under {within:?}: {response}"
        );
        response
    }
}

fn daemon_pid(session: &Session) -> String {
    std::fs::read_to_string(eoka_sdk::session::pid_path(&session.name))
        .unwrap()
        .trim()
        .to_owned()
}

fn signal(pid: &str, signal: &str) -> bool {
    std::process::Command::new("kill")
        .args([signal, pid])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn until(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "waited for {what}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn hint(response: &Value) -> &str {
    response["error_detail"]["hint"]
        .as_str()
        .unwrap_or_default()
}

#[test]
#[ignore = "requires Chrome; an open JavaScript dialog is named instead of timing out"]
fn an_open_dialog_is_reported_with_the_command_that_clears_it() {
    let site = Site::start(route);
    let session = session("stuck-dialog");
    let fast = Duration::from_secs(8);
    session.run(&["open", &site.url("/dialog")]);

    let step = r#"{"action":{"kind":"click","target":"css:#alert"},"mode":"explore"}"#;
    let (output, response, elapsed) = session.output(&["step", step]);
    assert_eq!(output.status.code(), Some(4), "{response}");
    assert!(elapsed < fast, "step waited {elapsed:?}: {response}");
    assert_eq!(
        response["error_detail"]["code"], "dialog_open",
        "{response}"
    );
    assert!(response["error"].as_str().unwrap().contains("saved"));
    assert!(hint(&response).contains("dialog accept"), "{response}");
    assert!(hint(&response).contains(&session.name), "{response}");
    let operation = response["data"]["operation_id"]
        .as_str()
        .unwrap()
        .to_owned();

    for read in [
        vec!["view"],
        vec!["info"],
        vec!["text"],
        vec!["snapshot", "-i"],
        vec!["eval", "() => document.title"],
        vec!["screenshot"],
    ] {
        let refused = session.refused(&read, "dialog_open", fast);
        assert!(hint(&refused).contains("dialog dismiss"), "{refused}");
        assert_eq!(
            refused["error_detail"]["context"]["action_status"], "not_attempted",
            "{refused}"
        );
    }
    let click = r#"{"action":{"kind":"click","target":"css:#plain"},"mode":"explore"}"#;
    let refused = session.refused(&["step", click], "dialog_open", fast);
    assert_eq!(refused["data"]["status"], "not_dispatched", "{refused}");

    let status = session.run(&["status"]);
    assert_eq!(status["blocker"]["kind"], "dialog", "{status}");
    assert_eq!(status["blocker"]["dialog_type"], "alert", "{status}");

    session.run(&["dialog", "accept"]);
    let view = session.run(&["view"]);
    assert_eq!(view["page"]["title"], "dialog", "{view}");
    assert!(session.run(&["status"])["blocker"].is_null());
    let (_, record, _) =
        session.output(&["operations", "wait", &operation, "--timeout-ms", "5000"]);
    assert_eq!(record["data"]["dispatch_intent"], true, "{record}");
    assert_eq!(record["data"]["state"], "finished", "{record}");
    assert_eq!(session.run(&["eval", "() => document.title"]), "dialog");

    let confirm = session.refused(&["eval", "() => confirm('really?')"], "dialog_open", fast);
    assert!(confirm["error"].as_str().unwrap().contains("really?"));
    assert_eq!(
        confirm["error_detail"]["context"]["action_status"], "may_have_executed",
        "{confirm}"
    );
    session.run(&["dialog", "dismiss"]);
    assert_eq!(session.run(&["info"])["title"], "dialog");
}

#[test]
#[ignore = "requires Chrome; waits for eoka to give up on the page"]
fn a_view_of_a_frozen_page_says_so_and_names_the_way_out() {
    let site = Site::start(route);
    let session = session("stuck-frozen");
    session.run(&["open", &site.url("/")]);
    session.run(&["eval", "void setTimeout(()=>{while(true){}},0)"]);
    let response = session.refused(&["view"], "page_unresponsive", Duration::from_secs(40));
    assert!(hint(&response).contains("tab new"), "{response}");
}

#[test]
#[ignore = "requires Chrome; staying on a page stops the click that tried to leave it"]
fn dismissing_a_leave_page_dialog_frees_the_tab_for_the_next_click() {
    let site = Site::start(route);
    let session = session("stuck-leave");
    let fast = Duration::from_secs(5);
    session.run(&["open", &site.url("/leave")]);
    session.run(&[
        "step",
        r#"{"action":{"kind":"fill","target":"css:#note","text":"draft"}}"#,
    ]);
    let leave = r#"{"action":{"kind":"click","target":"css:#summary"},"expect":{"kind":"url","value":"/summary","contains":true}}"#;

    let first = session.refused(&["step", leave], "dialog_open", fast);
    let operation = first["data"]["operation_id"].as_str().unwrap().to_owned();
    assert_eq!(
        session.run(&["status"])["blocker"]["dialog_type"],
        "beforeunload"
    );

    let dismissed = session.run(&["dialog", "dismiss"]);
    assert!(
        dismissed.as_str().unwrap().contains(&operation),
        "{dismissed}"
    );
    let (_, record, _) =
        session.output(&["operations", "wait", &operation, "--timeout-ms", "1000"]);
    assert_eq!(record["data"]["state"], "finished", "{record}");
    assert_eq!(session.run(&["info"])["title"], "leave");

    let again = session.refused(&["step", leave], "dialog_open", fast);
    assert_eq!(
        again["data"]["operation"]["dispatch_intent"], true,
        "{again}"
    );
    session.run(&["dialog", "accept"]);
    let (_, record, _) = session.output(&[
        "operations",
        "wait",
        again["data"]["operation_id"].as_str().unwrap(),
        "--timeout-ms",
        "10000",
    ]);
    assert_eq!(record["data"]["outcome"], "verified_complete", "{record}");
    assert_eq!(session.run(&["info"])["title"], "summary");
}

#[test]
#[ignore = "requires Chrome; a server that never answers cannot wedge the tab"]
fn a_silent_server_is_reported_and_the_tab_stays_usable() {
    let site = Site::start(route);
    let session = session("stuck-navigation");
    session.run(&["open", &site.url("/")]);

    let (output, response, elapsed) =
        session.output(&["--action-timeout-ms", "2000", "open", &site.url("/hang")]);
    assert_eq!(output.status.code(), Some(4), "{response}");
    assert_eq!(
        response["error_detail"]["code"], "navigation_timeout",
        "{response}"
    );
    assert!(response["error"].as_str().unwrap().contains("/hang"));
    assert!(elapsed < Duration::from_secs(10), "open took {elapsed:?}");
    assert_eq!(response["data"]["status"], "outcome_unknown", "{response}");
    assert_eq!(session.run(&["view"])["page"]["title"], "home");

    let click =
        r#"{"action":{"kind":"click","target":"css:#hang"},"mode":"explore","timeout_ms":6000}"#;
    let (_, clicked, _) = session.output(&["step", click]);
    assert_ne!(clicked["data"]["status"], "not_dispatched", "{clicked}");
    let waiting = Instant::now();
    let pending = loop {
        let (output, response, elapsed) = session.output(&["info"]);
        assert!(elapsed < Duration::from_secs(8), "info took {elapsed:?}");
        if !output.status.success() {
            break response;
        }
        assert!(
            waiting.elapsed() < Duration::from_secs(20),
            "the pending navigation was never reported: {response}"
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(
        pending["error_detail"]["code"], "navigation_pending",
        "{pending}"
    );
    assert!(pending["error"].as_str().unwrap().contains("/hang"));
    assert!(hint(&pending).contains("reload"), "{pending}");
    assert!(hint(&pending).contains("open URL"), "{pending}");
    std::thread::sleep(Duration::from_secs(5));
    let fast = Duration::from_secs(4);
    session.refused(&["view"], "navigation_pending", fast);
    session.refused(&["eval", "() => 1"], "navigation_pending", fast);
    session.refused(&["text"], "navigation_pending", fast);
    let status = session.run(&["status"]);
    assert_eq!(status["blocker"]["kind"], "navigation", "{status}");
    assert!(session.run(&["tab", "list"]).is_string());

    let started = Instant::now();
    session.run(&["--action-timeout-ms", "10000", "reload"]);
    assert!(started.elapsed() < Duration::from_secs(8));
    assert_eq!(session.run(&["view"])["page"]["title"], "home");

    session.run(&["eval", "() => { location.href = '/hang'; return 1 }"]);
    std::thread::sleep(Duration::from_secs(6));
    session.refused(&["info"], "navigation_pending", fast);
    session.run(&["--action-timeout-ms", "10000", "open", &site.url("/dialog")]);
    assert_eq!(session.run(&["info"])["title"], "dialog");
}

#[test]
#[ignore = "requires Chrome; a busy session answers with what it is doing"]
fn a_busy_session_says_what_it_is_running_and_frees_itself_when_the_caller_leaves() {
    let site = Site::start(route);
    let session = session("stuck-busy");
    session.run(&["open", &site.url("/")]);

    let mut sleeper = session
        .command(&["wait", "20000"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    loop {
        if session.run(&["status"])["busy"]["cmd"] == "wait" {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "wait never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    for read in [vec!["view"], vec!["info"]] {
        let busy = session.refused(&read, "daemon_busy", Duration::from_secs(5));
        assert!(busy["error"].as_str().unwrap().contains("`wait`"), "{busy}");
        assert!(hint(&busy).contains("status"), "{busy}");
        assert_eq!(
            busy["error_detail"]["context"]["action_status"], "not_attempted",
            "{busy}"
        );
    }
    assert!(session
        .run(&["operations", "list", "--limit", "1"])
        .is_array());

    sleeper.kill().unwrap();
    sleeper.wait().unwrap();
    let freed = Instant::now();
    loop {
        let (output, response, _) = session.output(&["info"]);
        if output.status.success() {
            assert_eq!(response["data"]["title"], "home", "{response}");
            break;
        }
        assert!(
            freed.elapsed() < Duration::from_secs(5),
            "the abandoned wait still held the session: {response}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(session.run(&["status"])["busy"].is_null());
}

#[test]
#[ignore = "requires Chrome; a wait on one tab leaves the others usable"]
fn a_wait_holds_only_its_own_tab_and_names_itself_there() {
    let site = Site::start(route);
    let session = session("stuck-tabs");
    session.run(&["open", &site.url("/")]);
    let tabs = session.run(&["tab", "list"]);
    let first = tabs
        .as_str()
        .unwrap()
        .split(&['[', ']'][..])
        .nth(1)
        .unwrap()
        .to_owned();
    let mut sleeper = session
        .command(&["wait", "15000"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while session.run(&["status"])["busy"]["cmd"] != "wait" {
        assert!(started.elapsed() < Duration::from_secs(5), "wait never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    session.run(&["tab", "new", &site.url("/summary")]);
    assert_eq!(session.run(&["view"])["page"]["title"], "summary");
    assert_eq!(session.run(&["info"])["title"], "summary");
    session.run(&["reload"]);
    session.run(&["tab", "switch", &first]);
    for command in [&["info"][..], &["reload"], &["cookies"]] {
        let busy = session.refused(command, "daemon_busy", Duration::from_secs(5));
        assert!(busy["error"].as_str().unwrap().contains("`wait`"), "{busy}");
    }
    assert!(
        sleeper.try_wait().unwrap().is_none(),
        "the wait ended early"
    );
    sleeper.kill().unwrap();
    sleeper.wait().unwrap();
}

const ORDER: &str = "<title>order</title><button id=\"go\" onclick=\"fetch('/api').then(()=>setTimeout(()=>{document.body.append(Object.assign(document.createElement('p'),{id:'done',textContent:'All done'}))},200))\">Go</button>";

const SHOWN: &str = r#"{"kind":"visible","target":"css:#done"}"#;

#[test]
#[ignore = "requires Chrome; a click from another command ends a wait on the same tab"]
fn a_wait_ends_with_the_click_another_command_makes() {
    let site = Site::start(|_| Reply::html(ORDER));
    let session = session("stuck-satisfied");
    session.run(&["open", &site.url("/")]);
    session.run(&["network", "record", "start"]);
    for wait in [
        &["wait", "--text", "All done", "--timeout", "30000"][..],
        &[
            "network",
            "wait",
            "--pattern",
            "*/api",
            "--timeout",
            "30000",
        ],
    ] {
        session.run(&["reload"]);
        let waiting = session
            .command(wait)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        until("the wait to run", || {
            session.run(&["status"])["busy"]["cmd"]
                .as_str()
                .is_some_and(|busy| busy.contains("wait"))
        });
        let refused = session.refused(&["info"], "daemon_busy", Duration::from_secs(20));
        assert!(
            refused["error"].as_str().unwrap().contains("wait"),
            "{refused}"
        );
        session.run(&["click", "css:#go", "--expect", SHOWN]);
        let answer = support::parse(wait, &waiting.wait_with_output().unwrap());
        assert_eq!(answer["ok"], true, "{answer}");
        assert!(session.run(&["status"])["busy"].is_null());
    }
    let script = session.run(&["script", "show"]);
    let recorded: Vec<&str> = script["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["command"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        recorded,
        ["open", "reload", "click", "reload", "click"],
        "{script}"
    );
}

#[test]
#[ignore = "requires Chrome; a tack program can wait for what it does next"]
fn a_tack_program_waits_and_acts_together() {
    let site = Site::start(|_| Reply::html(ORDER));
    let session = session("stuck-tack");
    session.run(&["open", &site.url("/")]);
    session.run(&["network", "record", "start"]);
    let program = "const eoka = tools.eoka;
        const answers = await Promise.all([
            ...Array.from({length: 40}, () => eoka.wait({text: 'All done', timeout: 30000})),
            eoka.network.wait({pattern: '*/api', timeout: 30000}),
            eoka.click({target: 'css:#go', expect: {kind: 'visible', target: 'css:#done'}}),
        ]);
        return answers.filter(answer => !answer.ok).map(answer => answer.error);";
    let failed = session.run(&["tack", "--all-tools", "--raw-json", program]);
    assert_eq!(failed["result"], serde_json::json!([]), "{failed}");
}

#[test]
#[ignore = "requires Chrome; a tack program's scripts that only fetch overlap and none is refused"]
fn a_tack_program_runs_scripts_that_only_fetch_together() {
    let site = Site::start(|path| {
        if path.starts_with("/fetch") {
            std::thread::sleep(Duration::from_millis(1500));
        }
        Reply::html(HOME)
    });
    let session = session("stuck-scripts");
    session.run(&["open", &site.url("/")]);
    let program = "const eoka = tools.eoka;
        const code = 'async path => { await fetch(path); return path; }';
        const answers = await Promise.all(Array.from({length: 5}, (_, k) =>
            eoka.eval({code, function: true, arguments: ['/fetch?' + k]})));
        return answers.map((answer, k) => answer.ok ? answer.data === '/fetch?' + k : answer.error);";
    let answers = session.run(&["tack", "--all-tools", "--raw-json", program]);
    assert_eq!(
        answers["result"],
        serde_json::json!(vec![true; 5]),
        "{answers}"
    );
    assert!(session.run(&["status"])["busy"].is_null());
}

#[test]
#[ignore = "requires Chrome; fetches overlap and none is refused"]
fn parallel_fetches_wait_for_their_server_and_not_for_each_other() {
    let site = Site::start(|path| {
        if path.starts_with("/fetch") {
            std::thread::sleep(Duration::from_millis(1500));
        }
        Reply::html(HOME)
    });
    let session = session("stuck-fetch");
    session.run(&["open", &site.url("/")]);
    let running: Vec<_> = (0..5)
        .map(|k| {
            session
                .command(&["fetch", &site.url(&format!("/fetch?{k}"))])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for fetch in running {
        let output = fetch.wait_with_output().unwrap();
        let response = support::parse(&["fetch"], &output);
        assert_eq!(response["ok"], true, "{response}");
    }
}

#[test]
#[ignore = "requires Chrome; tabs opened together load together and none is refused"]
fn tabs_opened_together_load_together_and_the_last_recorded_is_current() {
    static LOADING: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);
    let site = Site::start(|path| {
        if path.starts_with("/load") {
            MOST.fetch_max(LOADING.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1500));
            LOADING.fetch_sub(1, Ordering::SeqCst);
        }
        Reply::html(SUMMARY)
    });
    let session = Session::agent("stuck-tab-loads").env(eoka_protocol::env::QUEUE_WAIT_MS, 30_000);
    session.run(&["open", &site.url("/")]);
    let opening: Vec<_> = (0..5)
        .map(|k| {
            session
                .command(&[
                    "tab",
                    "new",
                    &site.on(&format!("s{k}"), &format!("/load?{k}")),
                ])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for tab in opening {
        let output = tab.wait_with_output().unwrap();
        let response = support::parse(&["tab", "new"], &output);
        assert_eq!(response["ok"], true, "{response}");
    }
    assert!(MOST.load(Ordering::SeqCst) > 1, "every page loaded alone");
    let tabs = session.run(&["tab", "list"]);
    let tabs = tabs.as_str().unwrap();
    assert_eq!(tabs.matches("/load?").count(), 5, "{tabs}");
    let script = session.run(&["script", "show"]);
    let opened: Vec<&str> = script["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["url"].as_str().unwrap())
        .collect();
    let info = session.run(&["info"]);
    assert_eq!(opened.len(), 6, "{script}");
    assert_eq!(info["url"].as_str(), opened.last().copied(), "{script}");
}

#[test]
#[ignore = "requires Chrome; a slow tab holds back its own site for the queue limit and no other site"]
fn a_slow_tab_leaves_other_sites_alone_and_refuses_its_own_in_time() {
    static HELD: AtomicUsize = AtomicUsize::new(0);
    let site = Site::start(|path| {
        if path == "/slow" {
            HELD.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_secs(4));
        }
        Reply::html(SUMMARY)
    });
    let session = session("stuck-one-site");
    session.run(&["open", &site.url("/")]);
    let open = |host: &str, path: &str| {
        session
            .command(&["tab", "new", &site.on(host, path)])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let slow = open("a", "/slow");
    until("the slow load", || HELD.load(Ordering::SeqCst) == 1);
    let behind = open("a", "/behind");
    let beside = open("b", "/beside");
    let answer = |tab: std::process::Child| {
        support::parse(&["tab", "new"], &tab.wait_with_output().unwrap())
    };
    let (slow, behind, beside) = (answer(slow), answer(behind), answer(beside));
    assert_eq!(slow["ok"], true, "{slow}");
    assert_eq!(beside["ok"], true, "{beside}");
    let refusal = &behind["error_detail"];
    assert_eq!(refusal["code"], "daemon_busy", "{behind}");
    assert_eq!(
        refusal["context"]["action_status"], "not_attempted",
        "{behind}"
    );
    let tabs = session.run(&["tab", "list"]);
    assert_eq!(
        tabs.as_str().unwrap().matches("http://").count(),
        3,
        "{tabs}"
    );
}

#[test]
#[ignore = "requires Chrome; a tab whose caller left still opens and is not left behind untracked"]
fn a_tab_whose_caller_left_opens_as_if_the_caller_had_stayed() {
    static HELD: AtomicUsize = AtomicUsize::new(0);
    let site = Site::start(|path| {
        if path == "/slow" {
            HELD.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_secs(1));
        }
        Reply::html(SUMMARY)
    });
    let session = Session::agent("stuck-left").env(eoka_protocol::env::QUEUE_WAIT_MS, 30_000);
    session.run(&["open", &site.url("/")]);
    let mut caller = session
        .command(&["tab", "new", &site.url("/slow")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    until("the slow load", || HELD.load(Ordering::SeqCst) == 1);
    caller.kill().unwrap();
    caller.wait().unwrap();
    let info = session.run(&["info"]);
    assert_eq!(info["url"].as_str(), Some(site.url("/slow").as_str()));
    let tabs = session.run(&["tab", "list"]);
    assert_eq!(
        tabs.as_str().unwrap().matches("http://").count(),
        2,
        "{tabs}"
    );
    assert!(!tabs.as_str().unwrap().contains("about:blank"), "{tabs}");
}

#[test]
#[ignore = "requires Chrome; download queries answer while a command runs"]
fn download_queries_answer_while_another_command_runs() {
    let site = Site::start(route);
    let session = session("stuck-downloads");
    session.run(&["open", &site.url("/")]);
    let mut busy = session
        .command(&["eval", "() => new Promise(done => setTimeout(done, 4000))"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let (output, response, elapsed) = session.output(&["download", "list"]);
    assert!(output.status.success(), "{response}");
    assert_eq!(response["data"], serde_json::json!([]), "{response}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    busy.wait().unwrap();
}

#[test]
#[ignore = "requires Chrome; SIGTERM stops a daemon that is running a command"]
fn sigterm_stops_the_daemon_mid_command_and_answers_the_caller() {
    let site = Site::start(route);
    let session = session("stuck-sigterm");
    session.run(&["open", &site.url("/")]);
    let pid = daemon_pid(&session);
    let sleeper = session
        .command(&["wait", "20000"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while session.run(&["status"])["busy"]["cmd"] != "wait" {
        assert!(started.elapsed() < Duration::from_secs(5), "wait never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    let signalled = Instant::now();
    assert!(signal(&pid, "-TERM"));
    let output = sleeper.wait_with_output().unwrap();
    let response = support::parse(&["wait", "20000"], &output);
    assert_eq!(
        response["error_detail"]["code"], "shutting_down",
        "{response}"
    );
    while signal(&pid, "-0") {
        assert!(
            signalled.elapsed() < Duration::from_secs(10),
            "the daemon outlived SIGTERM by 10s"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(signalled.elapsed() < Duration::from_secs(10));
}

#[test]
#[ignore = "requires Chrome; SIGTERM answers every tab that is still loading"]
fn sigterm_answers_every_tab_that_is_still_loading() {
    static HELD: AtomicUsize = AtomicUsize::new(0);
    let site = Site::start(|path| {
        if path.starts_with("/hang") {
            HELD.fetch_add(1, Ordering::SeqCst);
            return None;
        }
        route(path)
    });
    let session = session("stuck-load-sigterm");
    session.run(&["open", &site.url("/")]);
    let loading: Vec<_> = (0..2)
        .map(|k| {
            session
                .command(&["tab", "new", &site.on(&format!("s{k}"), "/hang")])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    until("both tabs to load", || HELD.load(Ordering::SeqCst) == 2);
    assert!(signal(&daemon_pid(&session), "-TERM"));
    for tab in loading {
        let output = tab.wait_with_output().unwrap();
        let response = support::parse(&["tab", "new"], &output);
        assert_eq!(
            response["error_detail"]["code"], "shutting_down",
            "{response}"
        );
    }
}

#[test]
#[ignore = "requires Chrome; suspended daemons are asked at the same time"]
fn listing_sessions_waits_once_for_all_suspended_daemons() {
    const ONE_SILENT_DAEMON: Duration = Duration::from_millis(6500);
    let suspended: Vec<Session> = (0..4)
        .map(|_| {
            let session = session("stuck-suspended");
            session.run(&["open", "about:blank"]);
            session
        })
        .collect();
    let pids: Vec<String> = suspended.iter().map(daemon_pid).collect();
    for pid in &pids {
        assert!(signal(pid, "-STOP"));
    }
    let (_, response, elapsed) = suspended[0].output(&["sessions"]);
    for pid in &pids {
        assert!(signal(pid, "-CONT"));
    }
    let listed = response["data"]["sessions"].as_array().unwrap();
    for session in &suspended {
        let row = listed.iter().find(|row| row["session"] == session.name);
        assert_eq!(row.unwrap()["running"], true, "{response}");
    }
    assert!(elapsed < ONE_SILENT_DAEMON * 3, "{elapsed:?}");
}

#[cfg(target_os = "linux")]
fn only_process(arguments: &[&str]) -> String {
    let found = std::process::Command::new("pgrep")
        .args(arguments)
        .output()
        .unwrap();
    let found = String::from_utf8(found.stdout).unwrap();
    let mut lines = found.lines();
    let pid = lines.next().unwrap_or_default().to_owned();
    assert!(!pid.is_empty(), "pgrep {arguments:?} found nothing");
    assert_eq!(lines.next(), None, "pgrep {arguments:?} found more");
    pid
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires Chrome; a session whose Chrome hangs still closes"]
fn a_session_closes_although_its_chrome_does_not_answer() {
    let site = Site::start(route);
    let starter = session("stuck-chrome");
    starter.run(&["open", &site.url("/")]);
    let session =
        session("stuck-closed").env(eoka_protocol::env::STATE_DIR, starter.state_dir().display());
    session.run(&["open", &site.url("/")]);
    let host = only_process(&[
        "-f",
        "--",
        &format!("--chrome-host {}", starter.state_dir().display()),
    ]);
    let chrome = only_process(&["-P", &host]);
    assert!(signal(&chrome, "-STOP"));
    let (output, response, _) = session.output(&["close"]);
    let next = Instant::now();
    session.run(&["open", &site.url("/")]);
    let next = next.elapsed();
    assert!(signal(&chrome, "-KILL"), "Chrome did not stay stopped");
    assert!(output.status.success(), "{response}");
    assert!(next < Duration::from_secs(25), "{next:?}");
    session.run(&["close"]);
    assert!(!eoka_sdk::session::pid_path(&session.name).exists());
}
