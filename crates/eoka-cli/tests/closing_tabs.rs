#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod support;

use serde_json::{json, Value};
use std::time::{Duration, Instant};
use support::{Reply, Session, Site};

const APP: &str = "<title>app</title><button id=signin onclick=\"window.open('/popup')\">Sign in</button><button id=allow onclick=\"hits++\">Allow</button><button id=next onclick=\"hits++\">Next</button><p class=note>Welcome</p><p class=note>Welcome</p><script>hits=0</script>";
const POPUP: &str = "<title>popup</title><button id=allow onclick=\"window.close()\">Allow</button><button id=later onclick=\"setTimeout(window.close,800)\">Later</button><button id=handover onclick=\"window.open('/last');window.close()\">Hand over</button>";
const LAST: &str = "<title>last</title><script>setTimeout(()=>document.body.insertAdjacentHTML('beforeend','<p id=done>Done</p>'),1500)</script><body></body>";
const OTHER: &str =
    "<title>other</title><button id=allow onclick=\"hits++\">Allow</button><script>hits=0</script>";

fn route(path: &str) -> Option<Reply> {
    match path {
        "/app" => Reply::html(APP),
        "/popup" => Reply::html(POPUP),
        "/last" => Reply::html(LAST),
        "/other" => Reply::html(OTHER),
        _ => Reply::not_found(),
    }
}

struct SignIn {
    site: Site,
    session: Session,
    app: String,
    popup: String,
}

impl SignIn {
    fn start(prefix: &str) -> Self {
        let site = Site::start(route);
        let session = Session::agent(prefix);
        session.run(&["open", &site.url("/app")]);
        let app = current(&session);
        let opened = session.run(&[
            "step",
            &json!({
                "action": {"kind": "click", "target": "css:#signin"},
                "destination": "new_tab",
                "expect": {"kind": "visible", "target": "css:#handover"}
            })
            .to_string(),
        ]);
        let popup = opened["observation"]["tab_id"].as_str().unwrap().to_owned();
        assert_eq!(current(&session), popup, "{opened}");
        Self {
            site,
            session,
            app,
            popup,
        }
    }

    fn explore(&self, target: &str) -> Value {
        let step = json!({"action": {"kind": "click", "target": target}, "mode": "explore"});
        self.session.output(&["step", &step.to_string()]).1
    }

    fn wait_until_closed(&self) {
        let started = Instant::now();
        while listed(&self.session).contains(&self.popup) {
            assert!(started.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn close_unnoticed(&self) {
        let later = self.explore("css:#later");
        assert_eq!(later["data"]["status"], "outcome_unknown", "{later}");
        self.wait_until_closed();
    }

    fn unclicked(&self) {
        assert_eq!(self.session.run(&["eval", "()=>hits"]), 0);
    }
}

fn listed(session: &Session) -> String {
    session.run(&["tab", "list"]).as_str().unwrap().to_owned()
}

fn current(session: &Session) -> String {
    listed(session)
        .lines()
        .find(|line| line.contains("] *"))
        .and_then(|line| line.strip_prefix('['))
        .and_then(|line| line.split(']').next())
        .unwrap_or_default()
        .to_owned()
}

fn title(session: &Session) -> Value {
    session.run(&["info"])["title"].clone()
}

fn told(response: &Value) -> &str {
    assert_eq!(
        response["error_detail"]["code"], "target_closed",
        "{response}"
    );
    response["error"].as_str().unwrap()
}

#[test]
#[ignore = "requires Chrome; a step that closes its own popup shows the page behind it"]
fn a_step_that_closes_its_popup_goes_back_to_the_opener() {
    for target in ["css:#allow", "css:#later"] {
        let popup = SignIn::start("closing-step");
        popup
            .session
            .run(&["tab", "new", &popup.site.url("/other")]);
        popup.session.run(&["tab", "switch", &popup.popup]);
        let step = json!({
            "action": {"kind": "click", "target": target},
            "expect": {"kind": "visible", "target": "text:Signed in"}
        });
        let (_, response, _) = popup.session.output(&["step", &step.to_string()]);
        assert!(
            told(&response).contains("back on the tab that opened it: \"app\""),
            "{response}"
        );
        assert_eq!(
            response["data"]["observation"]["tab_id"], popup.app,
            "{target}: {response}"
        );
        assert_eq!(current(&popup.session), popup.app);
        popup.unclicked();
        popup.explore("css:#allow");
        assert_eq!(popup.session.run(&["eval", "()=>hits"]), 1);
    }
}

#[test]
#[ignore = "requires Chrome; a click that closes its popup names the tab the session is on"]
fn a_click_that_closes_its_popup_names_the_tab_the_session_is_on() {
    let popup = SignIn::start("closing-click");
    let (_, response, _) = popup.session.output(&[
        "--expect",
        r#"{"kind":"visible","target":"text:Signed in"}"#,
        "click",
        "css:#allow",
    ]);
    let message = told(&response);
    assert!(
        message.contains("\"app\"") && message.contains("/app"),
        "{response}"
    );
    assert_eq!(
        response["error_detail"]["context"]["action_status"], "may_have_executed",
        "{response}"
    );
    popup.unclicked();
    popup.session.run(&["open", &popup.site.url("/other")]);
    assert_eq!(title(&popup.session), "other");
    assert_eq!(current(&popup.session), popup.app);
}

#[test]
#[ignore = "requires Chrome; input meant for a tab that closed itself reaches no other tab"]
fn a_command_after_the_tab_closed_itself_is_refused_once() {
    for command in [
        vec![
            "step",
            r#"{"action":{"kind":"click","target":"css:#allow"},"mode":"explore"}"#,
        ],
        vec!["text"],
        vec!["wait", "--selector", "#allow"],
        vec!["reload"],
        vec!["eval", "()=>hits++"],
        vec!["network", "record", "start"],
    ] {
        let popup = SignIn::start("closing-refusal");
        popup.close_unnoticed();
        let (_, response, _) = popup.session.output(&command);
        let message = told(&response);
        assert!(
            message.contains("was not started") && message.contains("/app"),
            "{command:?}: {response}"
        );
        assert_eq!(
            response["error_detail"]["context"]["action_status"], "not_attempted",
            "{command:?}: {response}"
        );
        popup.unclicked();
        assert_eq!(current(&popup.session), popup.app, "{command:?}");
    }
}

#[test]
#[ignore = "requires Chrome; a view after the tab closed itself shows the opener"]
fn a_view_after_the_tab_closed_itself_shows_the_opener() {
    let popup = SignIn::start("closing-view");
    popup.close_unnoticed();
    let view = popup.session.run(&["view"]);
    assert_eq!(view["tab_id"], popup.app, "{view}");
    popup.explore("css:#allow");
    assert_eq!(popup.session.run(&["eval", "()=>hits"]), 1);
}

#[test]
#[ignore = "requires Chrome; opening a page leaves the opener of a closed tab alone"]
fn an_unnoticed_closing_does_not_let_open_replace_the_opener() {
    let popup = SignIn::start("closing-open");
    popup.close_unnoticed();
    popup.session.run(&["open", &popup.site.url("/other")]);
    assert_eq!(title(&popup.session), "other");
    popup.session.run(&["tab", "switch", &popup.app]);
    assert_eq!(title(&popup.session), "app");
}

#[test]
#[ignore = "requires Chrome; without its opener a closed tab leads to no other tab"]
fn a_closed_tab_without_an_opener_leaves_the_session_on_no_tab() {
    let popup = SignIn::start("closing-orphan");
    popup
        .session
        .run(&["tab", "new", &popup.site.url("/other")]);
    let other = current(&popup.session);
    popup.session.run(&["tab", "switch", &popup.popup]);
    popup.session.run(&["tab", "close", &popup.app]);
    assert_eq!(current(&popup.session), popup.popup);
    let (_, response, _) = popup.session.output(&[
        "--expect",
        r#"{"kind":"visible","target":"text:Signed in"}"#,
        "click",
        "css:#allow",
    ]);
    assert!(told(&response).contains("on no tab"), "{response}");
    assert_eq!(current(&popup.session), "");
    let nowhere = popup.explore("css:#allow");
    assert_eq!(nowhere["data"]["status"], "not_dispatched", "{nowhere}");
    popup.session.run(&["tab", "switch", &other]);
    popup.unclicked();
}

#[test]
#[ignore = "requires Chrome; a popup that hands over to another tab is followed there"]
fn a_popup_that_opens_the_next_tab_before_it_closes_is_followed() {
    let popup = SignIn::start("closing-heir");
    let step = json!({
        "action": {"kind": "click", "target": "css:#handover"},
        "expect": {"kind": "visible", "target": "css:#done"},
        "timeout_ms": 20000
    });
    let done = popup.session.run(&["step", &step.to_string()]);
    assert_eq!(done["status"], "verified_complete", "{done}");
    assert_eq!(title(&popup.session), "last");
}

#[test]
#[ignore = "requires Chrome; a view that races the closing names it"]
fn a_view_that_races_the_closing_never_shows_a_protocol_error() {
    let popup = SignIn::start("closing-race");
    for delay in [0, 5, 10, 20, 40, 80, 160] {
        popup.session.run(&["tab", "switch", &popup.app]);
        let opened = popup.session.run(&[
            "step",
            &json!({
                "action": {"kind": "click", "target": "css:#signin"},
                "destination": "new_tab",
                "expect": {"kind": "visible", "target": "css:#handover"}
            })
            .to_string(),
        ]);
        popup
            .session
            .run(&["eval", &format!("void setTimeout(close,{delay})")]);
        let (output, view, _) = popup.session.output(&["view"]);
        if output.status.success() {
            assert!(
                view["data"]["tab_id"] == popup.app
                    || view["data"]["tab_id"] == opened["observation"]["tab_id"],
                "{view}"
            );
        } else {
            assert!(told(&view).contains("/app"), "{view}");
        }
    }
}

#[test]
#[ignore = "requires Chrome; closing a tab by command selects the next one as before"]
fn a_tab_closed_by_command_selects_another_without_a_refusal() {
    let popup = SignIn::start("closing-command");
    popup.session.run(&["tab", "close", &popup.popup]);
    assert_eq!(current(&popup.session), popup.app);
    popup.explore("css:#allow");
    assert_eq!(popup.session.run(&["eval", "()=>hits"]), 1);
}

#[test]
#[ignore = "requires Chrome; a listed popup nobody attached can be closed"]
fn a_listed_popup_that_was_never_attached_can_be_closed() {
    let site = Site::start(route);
    let session = Session::agent("closing-listed");
    session.run(&["open", &site.url("/app")]);
    let app = current(&session);
    let click = json!({"action": {"kind": "click", "target": "css:#signin"}, "mode": "explore"});
    session.output(&["step", &click.to_string()]);
    let started = Instant::now();
    let popup = loop {
        let tabs = listed(&session);
        let found = tabs
            .lines()
            .filter_map(|line| line.strip_prefix('[')?.split(']').next())
            .find(|id| *id != app);
        if let Some(found) = found {
            break found.to_owned();
        }
        assert!(started.elapsed() < Duration::from_secs(30), "{tabs}");
        std::thread::sleep(Duration::from_millis(50));
    };
    session.run(&["tab", "close", &popup]);
    assert_eq!(current(&session), app);
    assert!(!listed(&session).contains(&popup));
    let (_, last, _) = session.output(&["tab", "close", &app]);
    assert_eq!(last["error_detail"]["code"], "invalid_argument", "{last}");
}

#[test]
#[ignore = "requires Chrome; a wait is satisfied by any of several matches"]
fn a_wait_is_satisfied_by_text_or_a_selector_that_matches_twice() {
    let site = Site::start(route);
    let session = Session::agent("wait-twice");
    session.run(&["open", &site.url("/app")]);
    session.run(&["wait", "--text", "Welcome"]);
    session.run(&["wait", "--selector", ".note"]);
    session.run(&["exec", "()=>{document.querySelector('.note').hidden=true}"]);
    session.run(&["wait", "--selector", ".note"]);
    let hidden = [
        "wait",
        "--selector",
        ".note",
        "--state",
        "hidden",
        "--timeout",
        "500",
    ];
    let (_, still_shown, _) = session.output(&hidden);
    assert_eq!(
        still_shown["error_detail"]["code"], "timeout",
        "{still_shown}"
    );
    session.run(&[
        "exec",
        "()=>{for(const note of document.querySelectorAll('.note'))note.hidden=true}",
    ]);
    session.run(&["wait", "--selector", ".note", "--state", "hidden"]);
}

#[test]
#[ignore = "requires Chrome; a replay whose tab closed itself stops instead of acting on another tab"]
fn a_replay_does_not_go_on_in_another_tab_than_the_closed_one() {
    let popup = SignIn::start("closing-replay");
    let focus = json!({"action": {"kind": "focus", "target": "css:#later"}});
    popup.session.run(&["step", &focus.to_string()]);
    popup.close_unnoticed();
    popup.session.run(&["view"]);
    popup.explore("css:#next");
    assert_eq!(popup.session.run(&["eval", "()=>hits"]), 1);
    let script = popup.session.directory.path().join("signin.yaml");
    let script = script.to_string_lossy().into_owned();
    popup
        .session
        .run(&["script", "save", &script, "--allow-unstable"]);
    let steps = popup.session.run(&["script", "show"]);
    assert_eq!(steps["steps"].as_array().unwrap().len(), 5, "{steps}");

    let (output, replayed, _) = popup.session.output(&["script", "run", &script]);
    assert!(!output.status.success(), "{replayed}");
    assert_eq!(replayed["data"]["completed"], 4, "{replayed}");
    assert_eq!(
        replayed["data"]["failed_step"]["error"]["code"], "target_closed",
        "{replayed}"
    );
    popup.session.run(&["view"]);
    popup.unclicked();
}
