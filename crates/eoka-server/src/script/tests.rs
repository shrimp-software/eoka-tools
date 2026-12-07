use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use eoka::{Action, ActionOptions, InputMode, LocatorQuery, LocatorSpec};
use eoka_protocol::{
    ErrorDetail, OperationStatus, Request, Response, ScriptSaveArgs, ScriptStep, ScriptStepKind,
    SCRIPT_MAX_STEPS,
};
use serde_json::{json, Value};

use super::*;
use crate::engine::blockers::{Remedies, Surface};

fn remedies() -> Remedies<'static> {
    Remedies::for_surface(Surface::Cli, Some("work"))
}

fn css(selector: &str) -> LocatorSpec {
    LocatorSpec {
        query: LocatorQuery::Css {
            selector: selector.into(),
        },
        frame_id: None,
        index: None,
    }
}

fn label(text: &str) -> LocatorSpec {
    LocatorSpec {
        query: LocatorQuery::Label {
            text: text.into(),
            exact: false,
        },
        frame_id: None,
        index: None,
    }
}

fn backend(id: i64) -> LocatorSpec {
    LocatorSpec {
        query: LocatorQuery::BackendNode { id },
        frame_id: None,
        index: None,
    }
}

fn expect(value: Value) -> ActionOptions {
    ActionOptions {
        expect: Some(serde_json::from_value(value).unwrap()),
        ..Default::default()
    }
}

fn saved_status() -> ActionOptions {
    expect(
        json!({"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"Saved"}),
    )
}

fn login_controls() -> Vec<Control> {
    [
        (11, "textbox", "Email"),
        (12, "textbox", "Password"),
        (13, "button", "Sign in"),
        (14, "button", "Sign in with SSO"),
        (15, "button", ""),
        (16, "button", ""),
    ]
    .into_iter()
    .map(|(backend, role, name)| Control {
        backend,
        role: role.into(),
        name: name.into(),
    })
    .collect()
}

fn through_view(command: &str, id: i64) -> Origin {
    Origin::new(command).with_target(Some(replayable(
        &login_controls(),
        id,
        &format!("@ns:{id}"),
    )))
}

fn navigate(url: &str) -> Action {
    Action::Navigate {
        url: url.into(),
        referrer: None,
    }
}

fn fill(target: LocatorSpec, value: &str) -> Action {
    Action::Fill {
        target,
        value: value.into(),
        input_mode: InputMode::Sequential,
    }
}

fn click(target: LocatorSpec) -> Action {
    Action::Click {
        target,
        human: false,
        double: false,
    }
}

fn perform(step: &ScriptStep) -> (&Value, &Value) {
    match &step.kind {
        ScriptStepKind::Perform { action, options } => (action, options),
        other => panic!("not a perform step: {other:?}"),
    }
}

fn login_trace() -> Vec<ScriptStep> {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record(
        Some(&Origin::new("open")),
        &navigate("https://shop.test/login"),
        &defaults,
    );
    recorder.landed("https://shop.test/login".into());
    recorder.record(
        Some(&through_view("fill", 11)),
        &fill(backend(11), "ada@example.com"),
        &defaults,
    );
    recorder.record(
        Some(&through_view("fill", 12)),
        &fill(backend(12), "hunter2-secret"),
        &defaults,
    );
    recorder.record(
        Some(&Origin::new("step")),
        &Action::Type {
            target: label("Email"),
            text: "ada@example.com".into(),
            input_mode: InputMode::Sequential,
        },
        &expect(json!({"kind":"value","target":{"query":{"kind":"label","text":"Email"}},"value":"ada@example.com"})),
    );
    recorder.record(
        Some(&through_view("click", 13)),
        &click(backend(13)),
        &expect(json!({"kind":"url","value":"/account","contains":true})),
    );
    recorder.record(
        Some(&Origin::new("select")),
        &Action::SelectOption {
            target: label("Plan"),
            value: "pro".into(),
        },
        &defaults,
    );
    recorder.steps()
}

fn options(name: &str) -> ScriptSaveArgs {
    ScriptSaveArgs {
        name: Some(name.into()),
        ..Default::default()
    }
}

#[test]
fn navigations_become_goto_steps_and_actions_keep_only_non_default_options() {
    let mut recorder = Recorder::default();
    recorder.record(
        Some(&Origin::new("open")),
        &navigate("https://shop.test/login"),
        &ActionOptions::default(),
    );
    recorder.record(None, &click(css("#save")), &saved_status());
    recorder.record(
        Some(&Origin::new("back")),
        &Action::Back,
        &ActionOptions::default(),
    );
    recorder.record(
        None,
        &Action::NavigateWithHeaders {
            url: "https://shop.test/".into(),
            headers: [("authorization".into(), "secret".into())].into(),
        },
        &ActionOptions::default(),
    );
    let steps = recorder.steps();
    assert_eq!(steps.len(), 3);
    assert_eq!(
        steps[0].kind,
        ScriptStepKind::Goto {
            url: "https://shop.test/login".into()
        }
    );
    assert_eq!(steps[0].command, "open");
    let (action, options) = perform(&steps[1]);
    assert_eq!(steps[1].command, "click");
    assert_eq!(action["kind"], "click");
    assert_eq!(
        action["target"]["query"],
        json!({"kind": "css", "selector": "#save"})
    );
    assert_eq!(options["expect"]["value"], "Saved");
    assert!(options.get("timeout_ms").is_none());
    assert_eq!(perform(&steps[2]).0["kind"], "back");
    assert!(steps.iter().all(|step| step.unstable.is_none()));
    assert_eq!(recorder.clear(), 3);
    assert!(recorder.steps().is_empty());
}

#[test]
fn view_targets_become_role_and_name_locators() {
    let controls = login_controls();
    let sign_in = replayable(&controls, 13, "@ns:13");
    assert_eq!(
        serde_json::to_value(&sign_in.locator).unwrap(),
        json!({"query": {"kind": "role", "role": "button", "name": "Sign in", "exact": false}, "frame_id": null, "index": 0})
    );
    assert!(sign_in.unstable.is_none());
    let sso = replayable(&controls, 14, "@ns:14");
    assert_eq!(sso.locator.index, None);
    let email = replayable(&controls, 11, "@ns:11");
    assert_eq!(
        serde_json::to_value(&email.locator.query).unwrap(),
        json!({"kind": "role", "role": "textbox", "name": "Email", "exact": false})
    );

    let mut recorder = Recorder::default();
    recorder.record(
        Some(&through_view("step", 12)),
        &click(backend(12)),
        &saved_status(),
    );
    let step = &recorder.steps()[0];
    assert_eq!(perform(step).0["target"]["query"]["name"], "Password");
    assert_eq!(step.command, "step");
    assert!(step.unstable.is_none());
}

#[test]
fn steps_without_a_stable_locator_are_marked_and_refused_by_save() {
    let controls = login_controls();
    let nameless = replayable(&controls, 15, "@ns:15");
    assert!(nameless
        .unstable
        .as_deref()
        .unwrap()
        .contains("no accessible name"));
    let unknown = replayable(&controls, 99, "@ns:99");
    assert!(unknown.unstable.as_deref().unwrap().contains("@ns:99"));

    let mut recorder = Recorder::default();
    recorder.record(
        None,
        &navigate("https://shop.test/login"),
        &ActionOptions::default(),
    );
    recorder.record(
        Some(&Origin::new("click").with_target(Some(nameless))),
        &click(backend(15)),
        &saved_status(),
    );
    recorder.record(
        Some(&Origin::new("perform")),
        &click(backend(40)),
        &saved_status(),
    );
    let mut framed = css("#pay");
    framed.frame_id = Some("F1".into());
    recorder.record(None, &click(framed), &saved_status());
    let steps = recorder.steps();
    assert!(steps[2]
        .unstable
        .as_deref()
        .unwrap()
        .contains("backend node 40"));
    assert!(steps[3].unstable.as_deref().unwrap().contains("frame id"));

    let refused = save(&steps, &options("flow"), remedies()).unwrap_err();
    for step in ["step 2:", "step 3:", "step 4:", "--allow-unstable"] {
        assert!(refused.contains(step), "{refused}");
    }
    let saved = save(
        &steps,
        &ScriptSaveArgs {
            allow_unstable: true,
            ..options("flow")
        },
        remedies(),
    )
    .unwrap();
    assert_eq!(saved.warnings.len(), 3);
    let mcp = save(
        &steps,
        &options("flow"),
        Remedies::for_surface(Surface::Mcp, None),
    )
    .unwrap_err();
    assert!(mcp.contains("`allow_unstable`"), "{mcp}");
}

#[test]
fn typed_values_become_params_and_passwords_are_never_written() {
    let steps = login_trace();
    let saved = save(&steps, &options("login"), remedies()).unwrap();
    assert!(!saved.yaml.contains("hunter2"), "{}", saved.yaml);
    assert!(!saved.yaml.contains("ada@example.com"), "{}", saved.yaml);
    assert_eq!(saved.params, vec!["email", "password"]);
    assert_eq!(saved.steps, 6);
    assert_eq!(saved.url, "https://shop.test/login");
    assert!(saved.yaml.contains("${email}"));
    assert!(saved.yaml.contains("${password}"));
    assert!(saved.yaml.contains("value: pro"), "{}", saved.yaml);
    assert!(saved.yaml.contains("role: textbox"), "{}", saved.yaml);

    let mut recorder = Recorder::default();
    recorder.record(
        None,
        &navigate("https://shop.test/"),
        &ActionOptions::default(),
    );
    recorder.record(
        None,
        &fill(css("#q"), "secret words"),
        &ActionOptions::default(),
    );
    recorder.record(
        None,
        &click(css("#go")),
        &expect(json!({"kind":"text","target":{"query":{"kind":"css","selector":"#echo"}},"value":"secret words"})),
    );
    let later = save(&recorder.steps(), &options("echo"), remedies()).unwrap();
    assert!(!later.yaml.contains("secret words"), "{}", later.yaml);
    assert_eq!(later.yaml.matches("${q}").count(), 2, "{}", later.yaml);

    let inline = save(
        &steps,
        &ScriptSaveArgs {
            inline_values: true,
            ..options("login")
        },
        remedies(),
    )
    .unwrap();
    assert!(inline.params.is_empty());
    assert!(inline.yaml.contains("hunter2-secret"));
    let unnamed = save(&steps, &ScriptSaveArgs::default(), remedies()).unwrap();
    assert_eq!(unnamed.name, DEFAULT_NAME);
}

#[test]
fn the_trace_redacts_typed_text() {
    let mut recorder = Recorder::default();
    for step in login_trace() {
        let ScriptStepKind::Perform { action, options } = step.kind else {
            continue;
        };
        if action["kind"] == "fill" {
            let action: Action = serde_json::from_value(action).unwrap();
            let options: ActionOptions = serde_json::from_value(options).unwrap();
            recorder.record(Some(&Origin::new("fill")), &action, &options);
        }
    }
    let trace = serde_json::to_value(recorder.trace()).unwrap();
    assert_eq!(trace["steps"][0]["index"], 1);
    assert_eq!(trace["steps"][1]["action"]["value"], "<14 characters>");
    assert!(!trace.to_string().contains("hunter2"));
}

#[test]
fn saving_from_a_later_step_starts_at_that_page() {
    let steps = login_trace();
    let saved = save(
        &steps,
        &ScriptSaveArgs {
            from_step: 5,
            ..options("tail")
        },
        remedies(),
    )
    .unwrap();
    assert_eq!(saved.url, "https://shop.test/login");
    assert_eq!(saved.steps, 3);
    assert!(saved.params.is_empty());
    assert!(save(
        &steps,
        &ScriptSaveArgs {
            from_step: 9,
            ..options("x")
        },
        remedies(),
    )
    .is_err());
    assert!(save(&[], &options("x"), remedies())
        .unwrap_err()
        .contains("Nothing is recorded"));
}

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn every_saved_script_plans_for_replay() {
    let saved = save(&login_trace(), &options("login"), remedies()).unwrap();
    let missing = plan(&saved.yaml, &BTreeMap::new(), remedies()).unwrap_err();
    assert!(missing.contains("email, password"), "{missing}");
    assert!(missing.contains("--param NAME=VALUE"), "{missing}");
    let planned = plan(
        &saved.yaml,
        &values(&[("email", "grace@example.com"), ("password", "pw")]),
        remedies(),
    )
    .unwrap();
    assert_eq!(planned.steps.len(), 6);
    assert!(
        matches!(&planned.steps[0], Planned::Goto(open) if open.url == "https://shop.test/login")
    );
    let Planned::Perform(fill) = &planned.steps[2] else {
        panic!("not a perform step");
    };
    assert_eq!(serde_json::to_value(&fill.action).unwrap()["value"], "pw");
    assert!(plan(&saved.yaml, &values(&[("nope", "1")]), remedies())
        .unwrap_err()
        .contains("`nope`"));
}

#[test]
fn replay_refuses_runner_only_steps_before_any_input() {
    for (yaml, expected) in [
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - wait: { ms: 5 }\n",
            "eoka-runner",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - reload\n",
            "eoka-runner",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nsuccess: { any: [ { url_contains: x } ] }\n",
            "eoka-runner",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - perform: { action: { kind: nope } }\n",
            "actions[0].perform",
        ),
    ] {
        let error = plan(yaml, &BTreeMap::new(), remedies()).unwrap_err();
        assert!(error.contains(expected), "{yaml}: {error}");
    }
}

fn verified() -> Response {
    Response::ok(
        json!({"id": "11111111-1111-4111-8111-111111111111", "status": "verified_complete"}),
    )
}

fn failed(status: &str) -> Response {
    let mut response =
        Response::err_detail(ErrorDetail::new("target_unavailable", "no element matched"));
    response.data = Some(json!({"id": "11111111-1111-4111-8111-111111111111", "status": status}));
    response
}

fn observation() -> Value {
    json!({
        "observation_id": "obs",
        "tab_id": "tab",
        "page": {"tab_id": "tab", "url": "https://shop.test/login", "title": "Login", "ready_state": "complete",
                 "headings": [], "messages": [], "text_excerpt": "", "truncated": false},
        "tabs": [],
        "controls": [{"target": "@ns:11", "role": "textbox", "name": "Email", "disabled": false, "checked": null,
                      "expanded": null, "focused": false, "editable": true, "readonly": false, "required": false,
                      "invalid": false, "validation_message": null}],
        "truncated": false,
        "next_cursor": null,
        "total_controls": 1,
        "warnings": []
    })
}

struct Fake<F> {
    answer: F,
    sent: Arc<Mutex<Vec<Request>>>,
}

impl<F: FnMut(&Request, usize) -> Response + Send> Driver for Fake<F> {
    fn send(&mut self, request: Request) -> Sent<'_> {
        let count = {
            let mut sent = self.sent.lock().unwrap();
            sent.push(request.clone());
            sent.len()
        };
        let response = (self.answer)(&request, count);
        Box::pin(async move { response })
    }
}

#[tokio::test]
async fn replay_stops_at_the_first_unverified_step_and_reports_where_to_continue() {
    let saved = save(&login_trace(), &options("login"), remedies()).unwrap();
    let planned = plan(
        &saved.yaml,
        &values(&[("email", "a@b.c"), ("password", "pw")]),
        remedies(),
    )
    .unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut driver = Fake {
        sent: sent.clone(),
        answer: |request: &Request, count| match (request, count) {
            (Request::AgentObserve(_), _) => Response::ok(observation()),
            (_, 1..=4) => verified(),
            _ => failed("not_dispatched"),
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    let response = Response::script_result(result, detail);
    assert!(!response.ok);
    assert_eq!(response.exit_code(), 1);
    let detail = response.error_detail.clone().unwrap();
    assert_eq!(detail.code, "script_step_failed");
    let data = response.data.unwrap();
    assert_eq!(data["status"], "not_dispatched");
    assert_eq!(data["completed"], 4);
    assert_eq!(data["total"], 6);
    assert_eq!(data["failed_step"]["index"], 5);
    assert_eq!(data["failed_step"]["action"], "click");
    assert_eq!(
        data["failed_step"]["locator"],
        "role:button:Sign in [match 1]"
    );
    assert_eq!(data["failed_step"]["status"], "not_dispatched");
    assert_eq!(data["failed_step"]["error"]["code"], "target_unavailable");
    assert_eq!(
        data["remaining"],
        json!([{"index": 6, "action": "select_option", "locator": "label:Plan"}])
    );
    assert_eq!(data["observation"]["controls"][0]["name"], "Email");
    let next = data["next"].as_str().unwrap();
    assert!(next.contains("Steps 1-4 replayed"), "{next}");
    assert!(
        next.contains("`eoka --session work script save FILE`"),
        "{next}"
    );
    assert_eq!(detail.hint.as_deref(), Some(next));
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 6);
    let ids: std::collections::BTreeSet<String> = sent
        .iter()
        .filter_map(|request| match request {
            Request::ActionPerform(perform) => Some(perform.operation_id.clone()),
            Request::Open(open) => open.operation.operation_id.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 5);
    assert!(matches!(sent[5], Request::AgentObserve(_)));

    let mut unknown = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |request: &Request, _| match request {
            Request::AgentObserve(_) => Response::err("tab closed"),
            _ => failed("outcome_unknown"),
        },
    };
    let (result, detail) = replay(&planned, &mut unknown, 60_000, remedies()).await;
    let response = Response::script_result(result, detail);
    assert_eq!(response.exit_code(), 4);
    let data = response.data.unwrap();
    assert_eq!(data["completed"], 0);
    assert_eq!(data["observation_error"], "tab closed");

    let mut done = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |_: &Request, _| verified(),
    };
    let (result, detail) = replay(&planned, &mut done, 60_000, remedies()).await;
    assert!(detail.is_none());
    assert_eq!(result.status, OperationStatus::VerifiedComplete);
    assert_eq!(result.completed, 6);
    let response = Response::script_result(result, None);
    assert!(response.ok);
    assert_eq!(response.exit_code(), 0);
}

#[tokio::test]
async fn a_step_that_outlives_the_run_deadline_is_reported_as_uncertain() {
    struct Slow;
    impl Driver for Slow {
        fn send(&mut self, request: Request) -> Sent<'_> {
            Box::pin(async move {
                match request {
                    Request::AgentObserve(_) => Response::ok(observation()),
                    _ => {
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                        verified()
                    }
                }
            })
        }
    }
    let planned = plan(
        "name: t\ntarget: { url: https://a.test }\n",
        &BTreeMap::new(),
        remedies(),
    )
    .unwrap();
    let (result, detail) = replay(&planned, &mut Slow, 20, remedies()).await;
    assert_eq!(result.status, OperationStatus::OutcomeUnknown);
    assert_eq!(
        result.failed_step.unwrap().error.unwrap().code,
        "script_timeout"
    );
    assert!(detail.is_some());
}

#[test]
fn a_relative_navigation_is_saved_as_the_url_it_reached() {
    let mut recorder = Recorder::default();
    recorder.record(None, &navigate("/login"), &ActionOptions::default());
    recorder.landed("https://shop.test/login".into());
    recorder.record(None, &fill(css("#q"), "x"), &ActionOptions::default());
    recorder.landed("https://shop.test/login".into());
    let steps = recorder.steps();
    assert_eq!(
        steps[0].kind,
        ScriptStepKind::Goto {
            url: "https://shop.test/login".into()
        }
    );
    assert_eq!(
        steps[1].page_url.as_deref(),
        Some("https://shop.test/login")
    );
}

#[test]
fn the_trace_is_bounded() {
    let mut recorder = Recorder::default();
    for _ in 0..SCRIPT_MAX_STEPS + 3 {
        recorder.record(
            None,
            &navigate("https://a.test/"),
            &ActionOptions::default(),
        );
    }
    let trace = recorder.trace();
    assert_eq!(trace.steps.len(), SCRIPT_MAX_STEPS);
    assert_eq!(trace.dropped, 3);
}

#[test]
fn the_operation_manager_answers_script_queries_without_a_browser() {
    let recorder = Mutex::new(Recorder::default());
    recorder.lock().unwrap().record(
        None,
        &navigate("https://a.test/"),
        &ActionOptions::default(),
    );
    let shown = answer(&recorder, "script_show", &Value::Null).unwrap();
    assert_eq!(shown.data.unwrap()["steps"][0]["url"], "https://a.test/");
    let saved = answer(&recorder, "script_save", &json!({"name": "a"})).unwrap();
    assert!(saved.ok, "{saved:?}");
    assert!(saved.data.unwrap()["yaml"]
        .as_str()
        .unwrap()
        .contains("url: https://a.test/"));
    let refused = answer(&recorder, "script_save", &json!({"from_step": 4})).unwrap();
    assert_eq!(refused.error_detail.unwrap().code, "script_not_saved");
    let cleared = answer(&recorder, "script_clear", &Value::Null).unwrap();
    assert_eq!(cleared.data.unwrap()["cleared"], 1);
    assert!(answer(&recorder, "operation_get", &Value::Null).is_none());
}
