use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka::{Action, ActionOptions, LocatorQuery, LocatorSpec};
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
    LocatorSpec::css(selector)
}

fn label(text: &str) -> LocatorSpec {
    LocatorSpec::new(LocatorQuery::Label {
        text: text.into(),
        matching: eoka::TextMatch::Contains,
    })
}

fn backend(id: i64) -> LocatorSpec {
    LocatorSpec::new(LocatorQuery::BackendNode { id: id.into() })
}

fn expect(value: Value) -> ActionOptions {
    let mut options = ActionOptions::default();
    options.expect = Some(serde_json::from_value(value).unwrap());
    options
}

fn did(recorder: &mut Recorder, action: &Action) {
    recorder.record("op", None, action, &ActionOptions::default(), &[]);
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
        frame: None,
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
    Action::navigate(url)
}

fn fill(target: LocatorSpec, value: &str) -> Action {
    Action::Fill {
        target,
        value: value.into(),
        input_mode: None,
    }
}

fn click(target: LocatorSpec) -> Action {
    Action::click(target)
}

#[expect(
    clippy::match_wildcard_for_single_variants,
    reason = "any other step fails the test"
)]
fn perform(step: &ScriptStep) -> (&Value, &Value) {
    match &step.kind {
        ScriptStepKind::Perform {
            action, options, ..
        } => (action, options),
        other => panic!("not a perform step: {other:?}"),
    }
}

fn login_trace() -> Vec<ScriptStep> {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record(
        "op",
        Some(&Origin::new("open")),
        &navigate("https://shop.test/login"),
        &defaults,
        &[],
    );
    recorder.landed("https://shop.test/login".into());
    recorder.record(
        "op",
        Some(&through_view("fill", 11)),
        &fill(backend(11), "ada@example.com"),
        &defaults,
        &[],
    );
    recorder.record(
        "op",
        Some(&through_view("fill", 12)),
        &fill(backend(12), "hunter2-secret"),
        &defaults,
        &[],
    );
    recorder.record("op", 
        Some(&Origin::new("step")),
        &Action::Type {
            target: Some(label("Email")),
            text: "ada@example.com".into(),
            input_mode: None,
        },
        &expect(json!({"kind":"value","target":{"query":{"kind":"label","text":"Email"}},"value":"ada@example.com"})), &[],
    );
    recorder.record(
        "op",
        Some(&through_view("click", 13)),
        &click(backend(13)),
        &expect(json!({"kind":"url","value":"/account","contains":true})),
        &[],
    );
    recorder.record(
        "op",
        Some(&Origin::new("select")),
        &Action::Select {
            target: label("Plan"),
            values: vec!["pro".into()],
            by: eoka::OptionMatch::ValueOrLabel,
        },
        &defaults,
        &[],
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
        "op",
        Some(&Origin::new("open")),
        &navigate("https://shop.test/login"),
        &ActionOptions::default(),
        &[],
    );
    recorder.record("op", None, &click(css("#save")), &saved_status(), &[]);
    recorder.record(
        "op",
        Some(&Origin::new("back")),
        &Action::back(),
        &ActionOptions::default(),
        &[],
    );
    recorder.record(
        "op",
        None,
        &Action::Navigate {
            url: "https://shop.test/".into(),
            referrer: None,
            headers: [("authorization".into(), "secret".into())].into(),
        },
        &ActionOptions::default(),
        &[],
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
    assert_eq!(
        *perform(&steps[2]).0,
        json!({"kind": "history", "delta": -1})
    );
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
        "op",
        Some(&through_view("step", 12)),
        &click(backend(12)),
        &saved_status(),
        &[],
    );
    let step = &recorder.steps()[0];
    assert_eq!(perform(step).0["target"]["query"]["name"], "Password");
    assert_eq!(step.command, "step");
    assert!(step.unstable.is_none());
}

#[test]
fn an_expectation_on_the_view_target_is_recorded_with_its_replayable_locator() {
    let mut recorder = Recorder::default();
    recorder.record(
        "op",
        Some(&through_view("step", 13)),
        &click(backend(13)),
        &expect(json!({"kind":"checked","target":{"query":{"kind":"backend_node","id":13}},"checked":true})),
        &[],
    );
    let step = &recorder.steps()[0];
    let (action, options) = perform(step);
    assert_eq!(options["expect"]["target"], action["target"]);
    assert_eq!(options["expect"]["target"]["query"]["name"], "Sign in");
    assert!(step.unstable.is_none(), "{:?}", step.unstable);
}

#[test]
fn a_saved_script_names_the_sent_actions_it_leaves_out() {
    let recorder = Mutex::new(Recorder::default());
    let fill = |target: LocatorSpec, value: &str| -> Action {
        serde_json::from_value(json!({"kind": "fill", "target": target, "value": value})).unwrap()
    };
    let warnings = |args: Value| {
        let saved = Response::answered(answer(&recorder, "script_save", &args).unwrap());
        saved.data.unwrap()["warnings"].clone()
    };
    {
        let mut recorder = recorder.lock().unwrap();
        did(&mut recorder, &navigate("https://shop.test/pay"));
        recorder.landed("https://shop.test/pay".into());
        recorder.leave_out(
            Some(&through_view("fill", 12)),
            &fill(backend(12), "4242424242424242"),
            "value_mismatch",
        );
        did(&mut recorder, &fill(css("#zip"), "12345"));
    }
    let named = warnings(json!({}));
    assert_eq!(named.as_array().unwrap().len(), 1, "{named}");
    let warning = named[0].as_str().unwrap();
    assert!(
        warning.starts_with(
            "fill role:textbox:Password (after step 1) was sent but ended in value_mismatch"
        ),
        "{warning}"
    );
    assert!(!warning.contains("4242"), "{warning}");
    assert_eq!(warnings(json!({"from_step": 2})), json!([]));

    let mut recorder = recorder.lock().unwrap();
    recorder.clear();
    assert!(recorder.left_out(1).is_empty());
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
    did(&mut recorder, &navigate("https://shop.test/login"));
    recorder.record(
        "op",
        Some(&Origin::new("click").with_target(Some(nameless))),
        &click(backend(15)),
        &saved_status(),
        &[],
    );
    recorder.record(
        "op",
        Some(&Origin::new("perform")),
        &click(backend(40)),
        &saved_status(),
        &[],
    );
    let mut framed = css("#pay");
    framed.frame_id = Some("F1".into());
    recorder.record("op", None, &click(framed), &saved_status(), &[]);
    let steps = recorder.steps();
    assert!(steps[2]
        .unstable
        .as_deref()
        .unwrap()
        .contains("backend node 40"));
    assert!(steps[3].unstable.as_deref().unwrap().contains("frame F1"));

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
    assert!(saved.yaml.contains("- pro"), "{}", saved.yaml);
    assert!(saved.yaml.contains("role: textbox"), "{}", saved.yaml);

    let mut recorder = Recorder::default();
    did(&mut recorder, &navigate("https://shop.test/"));
    did(&mut recorder, &fill(css("#q"), "secret words"));
    recorder.record("op", 
        None,
        &click(css("#go")),
        &expect(json!({"kind":"text","target":{"query":{"kind":"css","selector":"#echo"}},"value":"secret words"})), &[],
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
fn a_typed_value_equal_to_its_param_name_is_replaced_once() {
    let mut recorder = Recorder::default();
    did(&mut recorder, &navigate("https://shop.test/"));
    did(&mut recorder, &fill(label("Email"), "email"));
    recorder.record(
        "op",
        None,
        &click(css("#go")),
        &expect(
            json!({"kind":"visible","target":{"query":{"kind":"text","text":"Sent to email"}}}),
        ),
        &[],
    );
    let saved = save(&recorder.steps(), &ScriptSaveArgs::default(), remedies()).unwrap();
    assert_eq!(saved.params, ["email"]);
    assert!(
        saved.yaml.contains("text: Sent to ${email}"),
        "{}",
        saved.yaml
    );
}

#[test]
fn a_typed_value_inside_an_expectation_becomes_its_param() {
    let mut recorder = Recorder::default();
    did(&mut recorder, &navigate("https://shop.test/"));
    did(&mut recorder, &fill(css("#name"), "Ada"));
    recorder.record("op", 
        None,
        &click(css("#go")),
        &expect(json!({"kind":"visible","target":{"query":{"kind":"text","text":"Order placed for Ada, Adam's friend (Ada)"}}})), &[],
    );
    let saved = save(&recorder.steps(), &options("order"), remedies()).unwrap();
    assert!(
        saved
            .yaml
            .contains("Order placed for ${name}, Adam's friend (${name})"),
        "{}",
        saved.yaml
    );
}

#[test]
fn the_trace_redacts_typed_text() {
    let mut recorder = Recorder::default();
    for step in login_trace() {
        let ScriptStepKind::Perform {
            action, options, ..
        } = step.kind
        else {
            continue;
        };
        if action["kind"] == "fill" {
            let action: Action = serde_json::from_value(action).unwrap();
            let options: ActionOptions = serde_json::from_value(options).unwrap();
            recorder.record("op", Some(&Origin::new("fill")), &action, &options, &[]);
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
    let missing = plan(&saved.yaml, &BTreeMap::new(), remedies())
        .unwrap_err()
        .to_string();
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
    let Planned::Perform(fill, None, ..) = &planned.steps[2] else {
        panic!("not a perform step");
    };
    assert_eq!(serde_json::to_value(&fill.action).unwrap()["value"], "pw");
    assert!(plan(&saved.yaml, &values(&[("nope", "1")]), remedies())
        .unwrap_err()
        .to_string()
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
            "`perform`: unknown variant `nope`",
        ),
    ] {
        let refusal = plan(yaml, &BTreeMap::new(), remedies()).unwrap_err();
        assert_eq!(
            matches!(refusal, crate::script::Refusal::RunnerOnly(_)),
            expected == "eoka-runner",
            "{yaml}: {refusal:?}"
        );
        let error = refusal.to_string();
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
    fn page(&self) -> Option<eoka::Page> {
        None
    }

    fn send(&mut self, request: Request) -> Sent<'_> {
        let count = {
            let mut sent = self.sent.lock().unwrap();
            sent.push(request.clone());
            sent.len()
        };
        let response = (self.answer)(&request, count);
        Box::pin(async move { response })
    }

    fn find_in_row<'a>(
        &'a mut self,
        _: &'a str,
        _: LocatorSpec,
        row: &'a [String],
        _: std::time::Duration,
    ) -> Found<'a> {
        Box::pin(async move {
            if row == ["Lamp 9"] {
                Ok(backend(77))
            } else {
                Err(format!("no row says {row:?}"))
            }
        })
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
    let response = Reply::Script(result, detail).into_response();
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
        json!([{"index": 6, "action": "select", "locator": "label:Plan"}])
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
    let response = Reply::Script(result, detail).into_response();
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
    let response = Reply::Script(result, None).into_response();
    assert!(response.ok);
    assert_eq!(response.exit_code(), 0);
}

fn sent_unverified() -> Response {
    let mut response = failed("outcome_unknown");
    response.data = Some(json!({
        "id": "11111111-1111-4111-8111-111111111111",
        "status": "outcome_unknown",
        "dispatch_intent": true,
        "error_code": null
    }));
    response
}

#[tokio::test]
async fn replay_accepts_an_exploratory_step_once_it_was_sent() {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record("op", None, &navigate("http://shop.test/"), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    recorder.record_unverified("op", "tab", None, &click(text("More")), &defaults, &[]);
    recorder.record("op", None, &click(text("Buy")), &saved_status(), &[]);
    let saved = save(&recorder.steps(), &options("more"), remedies()).unwrap();
    let planned = plan(&saved.yaml, &BTreeMap::new(), remedies()).unwrap();
    let explored = |request: &Request| matches!(request, Request::ActionPerform(perform) if perform.exploratory);
    let mut driver = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: move |request: &Request, _| {
            if explored(request) {
                sent_unverified()
            } else {
                verified()
            }
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    assert!(detail.is_none(), "{detail:?}");
    assert_eq!(result.completed, 3);

    let mut unsent = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: move |request: &Request, _| match request {
            Request::AgentObserve(_) => Response::ok(observation()),
            request if explored(request) => failed("outcome_unknown"),
            _ => verified(),
        },
    };
    let (result, _) = replay(&planned, &mut unsent, 60_000, remedies()).await;
    assert_eq!(result.completed, 1);

    let mut strict = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |request: &Request, _| match request {
            Request::AgentObserve(_) => Response::ok(observation()),
            Request::Open(_) => verified(),
            _ => sent_unverified(),
        },
    };
    let (result, _) = replay(&planned, &mut strict, 60_000, remedies()).await;
    assert_eq!(result.completed, 2);
}

#[tokio::test]
async fn a_step_that_outlives_the_run_deadline_is_reported_as_uncertain() {
    struct Slow;
    impl Driver for Slow {
        fn page(&self) -> Option<eoka::Page> {
            None
        }

        fn send(&mut self, request: Request) -> Sent<'_> {
            Box::pin(async move {
                if let Request::AgentObserve(_) = request {
                    Response::ok(observation())
                } else {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    verified()
                }
            })
        }

        fn find_in_row<'a>(
            &'a mut self,
            _: &'a str,
            _: LocatorSpec,
            _: &'a [String],
            _: std::time::Duration,
        ) -> Found<'a> {
            Box::pin(async { Err("no rows here".into()) })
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
    did(&mut recorder, &navigate("/login"));
    recorder.landed("https://shop.test/login".into());
    did(&mut recorder, &fill(css("#q"), "x"));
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

fn text(value: &str) -> LocatorSpec {
    LocatorSpec::text(value)
}

#[test]
fn an_unverified_click_is_saved_with_the_url_it_led_to() {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record("op", None, &navigate("http://shop.test/"), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    recorder.record_unverified("op", "tab", None, &click(text("Sign in")), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    assert!(recorder.awaits_url("tab"));
    assert!(!recorder.awaits_url("other"));
    recorder.arrived("http://shop.test/login.html?next=%2F#form".into());
    assert!(!recorder.awaits_url("tab"));
    did(&mut recorder, &fill(label("Email"), "ada@example.com"));
    let steps = recorder.steps();
    assert_eq!(steps.len(), 3);
    assert!(steps[1].unverified);
    assert_eq!(
        perform(&steps[1]).1["expect"],
        json!({"kind": "url", "value": "http://shop.test/login.html", "contains": true})
    );
    assert_eq!(
        steps[2].page_url.as_deref(),
        Some("http://shop.test/login.html?next=%2F#form")
    );

    let saved = save(&steps, &options("login"), remedies()).unwrap();
    assert_eq!(saved.url, "http://shop.test/");
    assert_eq!(saved.steps, 3);
    assert!(saved.yaml.contains("Sign in"), "{}", saved.yaml);
    assert!(
        saved.yaml.contains("http://shop.test/login.html"),
        "{}",
        saved.yaml
    );
    assert_eq!(saved.warnings.len(), 1, "{:?}", saved.warnings);
    assert!(saved.warnings[0].starts_with("step 2 (click) ran without an expectation"));
    assert!(
        saved.warnings[0].contains("URL contains"),
        "{:?}",
        saved.warnings
    );
    let planned = plan(
        &saved.yaml,
        &values(&[("email", "grace@example.com")]),
        remedies(),
    )
    .unwrap();
    assert_eq!(planned.steps.len(), 3);
}

#[test]
fn an_unverified_click_that_stays_on_the_page_is_saved_as_exploratory() {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record("op", None, &navigate("http://shop.test/"), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    recorder.record_unverified("op", "tab", None, &click(text("More")), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    recorder.arrived("http://shop.test/?page=2".into());
    recorder.record_unverified("op", "tab", None, &click(text("Close")), &defaults, &[]);
    recorder.landed("http://shop.test/".into());
    let steps = recorder.steps();
    for step in &steps[1..] {
        assert!(step.unverified);
        assert!(perform(step).1.get("expect").is_none());
    }
    let saved = save(&steps, &options("more"), remedies()).unwrap();
    assert_eq!(saved.warnings.len(), 2, "{:?}", saved.warnings);
    assert!(
        saved.warnings[1].contains("exploratory"),
        "{:?}",
        saved.warnings
    );
    assert_eq!(
        saved.yaml.matches("exploratory: true").count(),
        2,
        "{}",
        saved.yaml
    );
    let planned = plan(&saved.yaml, &BTreeMap::new(), remedies()).unwrap();
    assert!(matches!(&planned.steps[1], Planned::Perform(request, ..) if request.exploratory));
    assert!(recorder.trace().steps[1].step.unverified);
    recorder.clear();
    assert!(!recorder.awaits_url("tab"));
}

#[test]
fn the_trace_is_bounded() {
    let mut recorder = Recorder::default();
    for _ in 0..SCRIPT_MAX_STEPS + 3 {
        did(&mut recorder, &navigate("https://a.test/"));
    }
    let trace = recorder.trace();
    assert_eq!(trace.steps.len(), SCRIPT_MAX_STEPS);
    assert_eq!(trace.dropped, 3);
}

#[test]
fn the_operation_manager_answers_script_queries_without_a_browser() {
    let recorder = Mutex::new(Recorder::default());
    recorder.lock().unwrap().record(
        "op",
        None,
        &navigate("https://a.test/"),
        &ActionOptions::default(),
        &[],
    );
    let shown = Response::answered(answer(&recorder, "script_show", &Value::Null).unwrap());
    assert_eq!(shown.data.unwrap()["steps"][0]["url"], "https://a.test/");
    let saved =
        Response::answered(answer(&recorder, "script_save", &json!({"name": "a"})).unwrap());
    assert!(saved.ok, "{saved:?}");
    assert!(saved.data.unwrap()["yaml"]
        .as_str()
        .unwrap()
        .contains("url: https://a.test/"));
    let refused =
        Response::answered(answer(&recorder, "script_save", &json!({"from_step": 4})).unwrap());
    assert_eq!(refused.error_detail.unwrap().code, "script_not_saved");
    let cleared = Response::answered(answer(&recorder, "script_clear", &Value::Null).unwrap());
    assert_eq!(cleared.data.unwrap()["cleared"], 1);
    assert!(answer(&recorder, "operation_get", &Value::Null).is_none());
}

fn frame(id: &str, url: &str, name: Option<&str>) -> eoka_protocol::FrameSummary {
    eoka_protocol::FrameSummary {
        id: id.into(),
        url: url.into(),
        name: name.map(str::to_owned),
    }
}

fn checkout_frames(ids: [&str; 4]) -> Vec<eoka_protocol::FrameSummary> {
    vec![
        frame(ids[0], "https://shop.test/checkout", None),
        frame(ids[1], "https://pay.test:8443/card?session=1#x", None),
        frame(ids[2], "https://pay.test:8443/card?session=2", None),
        frame(ids[3], "about:srcdoc", None),
    ]
}

fn in_frame(mut locator: LocatorSpec, frame_id: &str) -> LocatorSpec {
    locator.frame_id = Some(frame_id.into());
    locator
}

fn framed_trace() -> Vec<ScriptStep> {
    let frames = checkout_frames(["T", "F1", "F2", "F3"]);
    let mut recorder = Recorder::default();
    did(&mut recorder, &navigate("https://shop.test/checkout"));
    let mut options = expect(json!({"kind": "all", "conditions": [
        {"kind": "value", "target": {"query": {"kind": "label", "text": "Card", "exact": false}, "frame_id": "F2"}, "value": "4242"},
        {"kind": "visible", "target": {"query": {"kind": "css", "selector": "#total"}}}
    ]}));
    options.timeout_ms = 150;
    recorder.record(
        "op",
        Some(
            &Origin::new("step").with_target(Some(Replayable::live(in_frame(label("Card"), "F2")))),
        ),
        &fill(in_frame(backend(7), "F2"), "4242"),
        &options,
        &frames,
    );
    recorder.record(
        "op",
        None,
        &click(in_frame(css("#pay"), "T")),
        &ActionOptions::default(),
        &frames,
    );
    recorder.steps()
}

#[test]
fn a_step_inside_an_iframe_records_the_frame_address_instead_of_its_id() {
    let steps = framed_trace();
    let ScriptStepKind::Perform {
        action,
        options,
        frame,
        ..
    } = &steps[1].kind
    else {
        panic!("not a perform step");
    };
    assert!(steps[1].unstable.is_none(), "{:?}", steps[1].unstable);
    assert_eq!(
        frame,
        &Some(eoka_protocol::ScriptFrame {
            url: Some("https://pay.test:8443/card".into()),
            name: None,
            index: Some(1),
        })
    );
    assert_eq!(action["target"]["frame_id"], "@frame");
    assert_eq!(action["target"]["query"]["kind"], "label");
    let expectations = &options["expect"]["conditions"];
    assert_eq!(expectations[0]["target"]["frame_id"], "@frame");
    assert!(expectations[1]["target"]["frame_id"].is_null());
    let (top, _) = perform(&steps[2]);
    assert!(top["target"]["frame_id"].is_null());
    assert!(steps[2].unstable.is_none());
    assert!(!serde_json::to_string(&steps).unwrap().contains("F2"));
}

#[test]
fn frames_without_an_address_stay_unstable() {
    let frames = checkout_frames(["T", "F1", "F2", "F3"]);
    let mut blank = frames.clone();
    blank[3] = frame("F3", "about:blank", None);
    let mut recorder = Recorder::default();
    recorder.record(
        "op",
        None,
        &click(in_frame(css("#a"), "F3")),
        &ActionOptions::default(),
        &blank,
    );
    recorder.record("op", 
        None,
        &click(in_frame(css("#a"), "F1")),
        &expect(json!({"kind": "visible", "target": {"query": {"kind": "css", "selector": "#b"}, "frame_id": "F3"}})),
        &frames,
    );
    recorder.record(
        "op",
        None,
        &click(in_frame(css("#a"), "GONE")),
        &ActionOptions::default(),
        &frames,
    );
    let steps = recorder.steps();
    let reasons: Vec<&str> = steps
        .iter()
        .map(|step| step.unstable.as_deref().unwrap())
        .collect();
    assert!(
        reasons[0].contains("neither a stable URL nor a name"),
        "{}",
        reasons[0]
    );
    assert!(reasons[1].contains("2 different iframes"), "{}", reasons[1]);
    assert!(reasons[2].contains("frame GONE"), "{}", reasons[2]);
    let mut named = blank;
    named[3].name = Some("widget".into());
    let mut recorder = Recorder::default();
    recorder.record(
        "op",
        None,
        &click(in_frame(css("#a"), "F3")),
        &ActionOptions::default(),
        &named,
    );
    let ScriptStepKind::Perform { frame, .. } = &recorder.steps()[0].kind else {
        panic!("not a perform step");
    };
    assert_eq!(
        frame.as_ref().unwrap(),
        &eoka_protocol::ScriptFrame {
            url: None,
            name: Some("widget".into()),
            index: None,
        }
    );
}

#[test]
fn a_framed_step_saves_its_address_and_plans_with_it() {
    let saved = save(&framed_trace(), &options("pay"), remedies()).unwrap();
    assert!(
        saved
            .yaml
            .contains("- perform:\n    frame:\n      url: https://pay.test:8443/card\n      index: 1\n    action:"),
        "{}",
        saved.yaml
    );
    assert!(saved.yaml.contains("frame_id: '@frame'"), "{}", saved.yaml);
    assert!(!saved.yaml.contains("F2"), "{}", saved.yaml);
    let planned = plan(&saved.yaml, &values(&[("card", "5555")]), remedies()).unwrap();
    let Planned::Perform(_, Some(frame), ..) = &planned.steps[1] else {
        panic!("the frame address was not planned");
    };
    assert_eq!(frame.index, Some(1));
    assert_eq!(
        planned.steps[1].summary(2).frame.as_deref(),
        Some("iframe (url https://pay.test:8443/card, match 2)")
    );
    for (yaml, expected) in [
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - perform: { frame: { url: https://b.test/ }, action: { kind: click, target: { query: { kind: css, selector: a } } } }\n",
            "no locator names frame_id",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - perform: { action: { kind: click, target: { query: { kind: css, selector: a }, frame_id: '@frame' } } }\n",
            "no frame address",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - perform: { frame: { selector: iframe }, action: { kind: click, target: { query: { kind: css, selector: a }, frame_id: '@frame' } } }\n",
            "unknown key `selector` in `perform.frame`",
        ),
        (
            "name: t\ntarget: { url: https://a.test }\nactions:\n  - perform: { frame: { index: 1 }, action: { kind: click, target: { query: { kind: css, selector: a }, frame_id: '@frame' } } }\n",
            "url or a name",
        ),
    ] {
        let error = plan(yaml, &BTreeMap::new(), remedies())
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{yaml}: {error}");
    }
}

#[tokio::test]
async fn replay_finds_the_frame_again_and_sends_its_current_id() {
    let saved = save(&framed_trace(), &options("pay"), remedies()).unwrap();
    let planned = plan(&saved.yaml, &values(&[("card", "5555")]), remedies()).unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut driver = Fake {
        sent: sent.clone(),
        answer: |request: &Request, count| match request {
            Request::Frames if count < 3 => {
                Response::ok(json!([frame("N0", "https://shop.test/checkout", None)]))
            }
            Request::Frames => Response::ok(
                serde_json::to_value(checkout_frames(["N0", "N1", "N2", "N3"])).unwrap(),
            ),
            _ => verified(),
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    assert!(detail.is_none(), "{detail:?}");
    assert_eq!(result.completed, 3);
    let sent = sent.lock().unwrap().clone();
    let performed: Vec<Value> = sent
        .iter()
        .filter_map(|request| match request {
            Request::ActionPerform(perform) => Some(serde_json::to_value(perform).unwrap()),
            _ => None,
        })
        .collect();
    assert_eq!(performed[0]["action"]["target"]["frame_id"], "N2");
    assert_eq!(performed[0]["action"]["value"], "5555");
    assert_eq!(
        performed[0]["options"]["expect"]["conditions"][0]["target"]["frame_id"],
        "N2"
    );
    assert!(performed[0]["options"]["expect"]["conditions"][1]["target"]["frame_id"].is_null());
    assert!(performed[1]["action"]["target"]["frame_id"].is_null());
    assert_eq!(
        sent.iter()
            .filter(|request| matches!(request, Request::Frames))
            .count(),
        2
    );

    let mut missing = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |request: &Request, _| match request {
            Request::Frames => Response::ok(json!([
                frame("N0", "https://shop.test/checkout", None),
                frame("N1", "https://ads.test/banner", None)
            ])),
            Request::AgentObserve(_) => Response::ok(observation()),
            _ => verified(),
        },
    };
    let (result, detail) = replay(&planned, &mut missing, 60_000, remedies()).await;
    let response = Reply::Script(result, detail).into_response();
    let data = response.data.unwrap();
    assert_eq!(data["completed"], 1);
    assert_eq!(data["status"], "not_dispatched");
    let failed = &data["failed_step"];
    assert_eq!(failed["index"], 2);
    assert_eq!(failed["error"]["code"], "frame_not_found");
    assert_eq!(
        failed["frame"],
        "iframe (url https://pay.test:8443/card, match 2)"
    );
    let message = failed["error"]["message"].as_str().unwrap();
    assert!(message.contains("https://ads.test/banner"), "{message}");
    assert!(failed["operation_id"].is_null());
    assert!(response
        .error_detail
        .unwrap()
        .message
        .contains("No iframe (url https://pay.test:8443/card"));
}

#[tokio::test]
async fn replay_follows_a_step_into_the_tab_it_opened() {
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
        answer: |_: &Request, count| match count {
            2 => Response::ok(json!({
                "id": "11111111-1111-4111-8111-111111111111",
                "status": "verified_complete",
                "target_id": "first",
                "receipt": {"destination_target_id": "second"}
            })),
            _ => verified(),
        },
    };
    let (_, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    assert!(detail.is_none());
    let sent = sent.lock().unwrap().clone();
    assert!(
        matches!(&sent[2], Request::TabSwitch(args) if args.tab_id == "second"),
        "{:?}",
        sent[2]
    );
    assert_eq!(
        sent.iter()
            .filter(|request| matches!(request, Request::TabSwitch(_)))
            .count(),
        1
    );
}

#[tokio::test]
async fn a_step_that_opened_a_dialog_is_not_resent() {
    let saved = save(&login_trace(), &options("login"), remedies()).unwrap();
    let planned = plan(
        &saved.yaml,
        &values(&[("email", "a@b.c"), ("password", "pw")]),
        remedies(),
    )
    .unwrap();
    let mut driver = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |request: &Request, count| match (request, count) {
            (Request::AgentObserve(_), _) => Response::ok(observation()),
            (_, 1..=4) => verified(),
            _ => {
                let mut response = Response::err_detail(ErrorDetail::new(
                    "dialog_open",
                    "a confirm dialog is open",
                ));
                response.data = Some(
                    json!({"id": "11111111-1111-4111-8111-111111111111", "status": "outcome_unknown"}),
                );
                response
            }
        },
    };
    let (result, _) = replay(&planned, &mut driver, 60_000, remedies()).await;
    let next = result.next.unwrap();
    assert!(
        next.contains("Step 5 was sent and a dialog is open"),
        "{next}"
    );
    assert!(next.contains("do not repeat step 5"), "{next}");
    assert!(next.contains("continue from step 6"), "{next}");
}

const DRIFTED: &str = r"
name: drift
target:
  url: https://shop.test/login
actions:
- perform:
    action:
      kind: click
      target: role:button:Sign in
    fallback:
    - css:#signin
    - text:Sign in
    options:
      missing_target_ms: 50
      expect:
        kind: url
        value: /home
        contains: true
";

fn missing() -> Response {
    let mut response = failed("not_dispatched");
    response.data = Some(json!({"status": "not_dispatched", "error_code": "target_unavailable"}));
    response
}

fn clicked(request: &Request) -> Option<(String, u64)> {
    let Request::ActionPerform(perform) = request else {
        return None;
    };
    let action = serde_json::to_value(&perform.action).unwrap();
    let target: LocatorSpec = serde_json::from_value(action["target"].clone()).unwrap();
    Some((target.to_string(), perform.options.missing_target_ms))
}

#[tokio::test]
async fn a_drifted_target_runs_on_its_recorded_fallback_and_says_so() {
    let planned = plan(DRIFTED, &BTreeMap::new(), remedies()).unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut driver = Fake {
        sent: sent.clone(),
        answer: |request: &Request, _| match clicked(request) {
            Some((target, _)) if target == "css:#signin" => verified(),
            Some(_) => missing(),
            None => verified(),
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    assert!(detail.is_none(), "{detail:?}");
    assert_eq!(
        result.retargeted,
        vec![eoka_protocol::ScriptRetarget {
            step: 2,
            recorded: "role:button:Sign in".into(),
            used: "css:#signin".into(),
        }]
    );
    let clicks: Vec<(String, u64)> = sent.lock().unwrap().iter().filter_map(clicked).collect();
    assert_eq!(
        clicks,
        vec![
            ("role:button:Sign in".into(), 500),
            ("css:#signin".into(), 500)
        ]
    );
}

#[tokio::test]
async fn a_step_whose_every_target_is_gone_fails_naming_them_and_what_is_there_now() {
    let planned = plan(DRIFTED, &BTreeMap::new(), remedies()).unwrap();
    let mut driver = Fake {
        sent: Arc::new(Mutex::new(Vec::new())),
        answer: |request: &Request, _| match request {
            Request::AgentObserve(_) => {
                let mut page = observation();
                page["controls"][0]["role"] = json!("button");
                page["controls"][0]["name"] = json!("Log in");
                Response::ok(page)
            }
            Request::ActionPerform(_) => missing(),
            _ => verified(),
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    let message = detail.unwrap().message;
    assert!(
        message.contains("none of its recorded targets matched within 50 ms (role:button:Sign in, css:#signin, text:Sign in)"),
        "{message}"
    );
    assert!(
        message.contains(r#"button controls on the page now: @ns:11 button "Log in""#),
        "{message}"
    );
    let error = result.failed_step.unwrap().error.unwrap();
    assert_eq!(error.code, "target_unavailable");
    assert!(error
        .message
        .starts_with("the page changed since recording"));
    assert!(result.retargeted.is_empty());
}

#[test]
fn fallbacks_come_from_test_ids_stable_ids_names_placeholders_and_names() {
    let attributes = [
        ("data-testid", "signin \"main\""),
        ("id", "signin"),
        ("name", "go"),
        ("placeholder", "Search"),
    ];
    let attribute = |name: &str| {
        attributes
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    };
    let found: Vec<String> = super::fallback::candidates(
        "button",
        attribute,
        Some(("button", " Sign  in ")),
        eoka::TextMatch::Contains,
    )
    .into_iter()
    .map(|query| LocatorSpec::new(query).to_string())
    .collect();
    assert_eq!(
        found,
        [
            r#"css:[data-testid="signin \"main\""]"#,
            "css:#signin",
            r#"css:button[name="go"]"#,
            "placeholder:Search",
            "text:Sign in",
        ]
    );
    let generated = |name: &str| match name {
        "id" => Some("field-18342".to_owned()),
        "name" => Some("q:r1:".to_owned()),
        _ => None,
    };
    let link = |name: &str| match name {
        "href" => Some("/gems/nokogiri".to_owned()),
        _ => None,
    };
    let found: Vec<String> = super::fallback::candidates(
        "a",
        link,
        Some(("link", "nokogiri 1.19.7 1,321,528,187 downloads")),
        eoka::TextMatch::Contains,
    )
    .into_iter()
    .map(|query| LocatorSpec::new(query).to_string())
    .collect();
    assert_eq!(found[0], r#"css:a[href="/gems/nokogiri"]"#);
    let tokened = |name: &str| (name == "href").then(|| "/go?session=abc".to_owned());
    assert!(
        !super::fallback::candidates("a", tokened, None, eoka::TextMatch::Contains)
            .iter()
            .any(|query| matches!(query, LocatorQuery::Css { .. }))
    );
    let found = super::fallback::candidates(
        "input",
        generated,
        Some(("textbox", "Email")),
        eoka::TextMatch::Contains,
    );
    assert_eq!(
        found,
        [LocatorQuery::Label {
            text: "Email".into(),
            matching: eoka::TextMatch::Contains
        }]
    );
}

#[test]
fn saved_fallbacks_are_one_line_unless_they_address_an_iframe() {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    recorder.record(
        "op",
        Some(&Origin::new("open")),
        &navigate("https://shop.test/login"),
        &defaults,
        &[],
    );
    let mut target = super::Replayable::live(LocatorSpec::new(LocatorQuery::Role {
        role: "button".into(),
        name: Some("Sign in".into()),
        matching: eoka::TextMatch::Contains,
    }));
    target.fallback = vec![css("#signin"), LocatorSpec::text("Sign in")];
    recorder.record(
        "op",
        Some(&Origin::new("click").with_target(Some(target))),
        &click(css("#signin")),
        &defaults,
        &[],
    );
    let saved = save(&recorder.steps(), &options("login"), remedies()).unwrap();
    assert!(
        saved
            .yaml
            .contains("    fallback:\n    - css:#signin\n    - text:Sign in\n"),
        "{}",
        saved.yaml
    );
    let planned = plan(&saved.yaml, &BTreeMap::new(), remedies()).unwrap();
    let Planned::Perform(_, None, fallback, ..) = &planned.steps[1] else {
        panic!("not a perform step");
    };
    assert_eq!(fallback, &[css("#signin"), LocatorSpec::text("Sign in")]);
}

const KEPT: &str = "# Recorded by eoka script save.\nname: Log in\nparams:\n  email:\n    required: true\n  plan:\n    default: free\ntarget:\n  url: https://www.shop.test:8443/login\nactions:\n- perform: { action: { kind: fill, target: { query: { kind: label, text: Email } }, value: \"${email}\" } }\n- perform: { action: { kind: click, target: { query: { kind: role, role: button, name: Go } } } }\n";

#[test]
fn kept_scripts_are_named_by_a_key_of_their_name() {
    assert_eq!(super::library::key(" Log in! ").unwrap(), "log-in");
    assert_eq!(super::library::key("Café 2").unwrap(), "café-2");
    assert!(super::library::key("--").is_err());
    assert_eq!(
        super::library::key(&"a".repeat(100))
            .unwrap()
            .chars()
            .count(),
        64
    );
    assert_eq!(super::library::key("Cafe\u{301} 2").unwrap(), "café-2");
    for device in ["CON", "nul", "Aux", "prn", "COM1", "lpt9", "com²"] {
        let key = super::library::key(device).unwrap();
        assert!(key.ends_with("-script"), "{device} -> {key}");
    }
    for name in ["console", "com10", "lpt", "nullable"] {
        assert!(
            !super::library::key(name).unwrap().ends_with("-script"),
            "{name}"
        );
    }
    let wide = super::library::key(&"\u{1D400}".repeat(64)).unwrap();
    assert!(wide.len() + ".yaml".len() <= 255, "{} bytes", wide.len());
}

#[test]
fn a_script_named_like_a_windows_device_is_kept_and_loaded() {
    let directory = tempfile::tempdir().unwrap();
    let key = super::library::keep_in(directory.path(), "NUL", KEPT).unwrap();
    assert_eq!(key, "nul-script");
    assert_eq!(
        super::library::load_from(directory.path(), "nul").unwrap(),
        KEPT
    );
    assert_eq!(
        super::library::list_in(directory.path(), None).scripts[0].name,
        "nul-script"
    );
}

#[test]
fn a_kept_script_of_another_site_is_recognized_without_reading_it_whole() {
    use super::library::{list_in, names_another_site};
    let address = ["target", "url"];
    let steps = "actions:\n- fill:\n    value: 'target: https://shop.test/'\n";
    let told_apart = [
        format!("name: a\ntarget:\n  url: https://other.test/login\n{steps}"),
        format!("target:\n\n# start\n  headless: true\n  url: \"https://other.test\"\n{steps}"),
        format!("{steps}target: {{ url: 'http://www.OTHER.test:81/' }}\n"),
    ];
    let read_whole = [
        format!("\"target\":\n  url: https://other.test/\n{steps}"),
        format!("target: {{\n  url: https://other.test/\n}}\n{steps}"),
        format!("name: &start https://other.test/\ntarget:\n  url: *start\n{steps}"),
        "{ target: { url: https://other.test/ }, name: b }".to_owned(),
    ];
    let same_site = [
        format!("name: https://other.test/\ntarget:\n  url: https://www.shop.test/x\n{steps}"),
        format!("\"target\": {{ url: https://shop.test/ }}\n{steps}"),
        format!("target: {{\n  url: https://shop.test/\n}}\n{steps}"),
        format!("name: &start https://shop.test/\ntarget:\n  url: *start\n{steps}"),
    ];
    let directory = tempfile::tempdir().unwrap();
    for (kind, yamls) in [
        ("apart", told_apart.as_slice()),
        ("whole", &read_whole),
        ("same", &same_site),
    ] {
        for (index, yaml) in yamls.iter().enumerate() {
            assert_eq!(
                names_another_site(yaml, &address, Some("shop.test")),
                kind == "apart",
                "{yaml}"
            );
            let path = directory.path().join(format!("{kind}-{index}.yaml"));
            std::fs::write(path, yaml).unwrap();
        }
    }
    let names = |url: Option<&str>| -> Vec<String> {
        list_in(directory.path(), url)
            .scripts
            .into_iter()
            .map(|script| script.name)
            .collect()
    };
    assert_eq!(names(None).len(), 11);
    assert_eq!(
        names(Some("https://shop.test/cart")),
        ["same-0", "same-1", "same-2", "same-3"]
    );
    assert_eq!(names(Some("https://other.test/")).len(), 7);
    assert!(names(Some("about:blank")).is_empty());
}

#[test]
fn a_kept_script_is_listed_for_its_site_and_loaded_by_name() {
    let directory = tempfile::tempdir().unwrap();
    let library = directory.path().join("scripts");
    assert!(super::library::list_in(&library, None).scripts.is_empty());
    let key = super::library::keep_in(&library, "Log in", KEPT).unwrap();
    assert_eq!(key, "log-in");
    assert_eq!(super::library::load_from(&library, "LOG IN").unwrap(), KEPT);
    let missing = super::library::load_from(&library, "checkout").unwrap_err();
    assert!(missing.contains("kept scripts: log-in"), "{missing}");
    let listed = super::library::list_in(&library, Some("http://shop.test/cart?x=1"));
    assert_eq!(
        listed.scripts,
        vec![eoka_protocol::KeptScript {
            name: "log-in".into(),
            title: "Log in".into(),
            url: "https://www.shop.test:8443/login".into(),
            steps: 3,
            params: vec!["email".into()],
        }]
    );
    assert!(
        super::library::list_in(&library, Some("https://other.test/"))
            .scripts
            .is_empty()
    );
    assert!(super::library::list_in(&library, Some("about:blank"))
        .scripts
        .is_empty());
    assert_eq!(super::library::list_in(&library, None).scripts.len(), 1);
    super::library::keep_in(
        &library,
        "log in",
        "name: Log in\ntarget: { url: https://shop.test/ }\nactions: []\n",
    )
    .unwrap();
    let replaced = super::library::list_in(&library, None);
    assert_eq!(replaced.scripts.len(), 1);
    assert_eq!(replaced.scripts[0].steps, 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(library.join("log-in.yaml"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn a_run_takes_yaml_or_a_kept_name() {
    let run = |yaml: &str, name: Option<&str>| eoka_protocol::ScriptRunArgs {
        yaml: yaml.into(),
        name: name.map(str::to_owned),
        params: Default::default(),
        fast: false,
        timeout_ms: 1,
        base_dir: None,
    };
    assert_eq!(super::source(&run("name: x", None)).unwrap(), "name: x");
    assert!(super::source(&run("name: x", Some("x"))).is_err());
    assert!(super::source(&run(" ", None)).is_err());
}

#[test]
fn keep_needs_a_name() {
    let saved = super::save(
        &[eoka_protocol::ScriptStep {
            command: "open".into(),
            page_url: None,
            kind: eoka_protocol::ScriptStepKind::Goto {
                url: "https://a.test/".into(),
            },
            unstable: None,
            unverified: false,
        }],
        &eoka_protocol::ScriptSaveArgs {
            keep: true,
            ..Default::default()
        },
        Remedies::new(None),
    )
    .unwrap();
    let refused = super::kept(
        saved,
        &eoka_protocol::ScriptSaveArgs {
            keep: true,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(refused.contains("needs a name"), "{refused}");
}

#[test]
fn a_dialog_answered_while_its_step_ran_is_saved_with_the_step() {
    let mut recorder = Recorder::default();
    recorder.record(
        "open",
        None,
        &navigate("https://shop.test/"),
        &ActionOptions::default(),
        &[],
    );
    recorder.answered(
        ["subscribe".to_owned()],
        &eoka_protocol::ScriptDialog::Accept,
    );
    recorder.answered(
        ["rename".to_owned()],
        &eoka_protocol::ScriptDialog::Prompt("Ada's list".into()),
    );
    recorder.record(
        "subscribe",
        None,
        &click(text("Subscribe")),
        &saved_status(),
        &[],
    );
    recorder.record("other", None, &click(text("Again")), &saved_status(), &[]);
    recorder.record("rename", None, &click(text("Rename")), &saved_status(), &[]);
    let dialogs: Vec<_> = recorder
        .steps()
        .iter()
        .map(|step| match &step.kind {
            ScriptStepKind::Perform { dialog, .. } => dialog.clone(),
            ScriptStepKind::Goto { .. } => None,
        })
        .collect();
    assert_eq!(
        dialogs,
        vec![
            None,
            Some(eoka_protocol::ScriptDialog::Accept),
            None,
            Some(eoka_protocol::ScriptDialog::Prompt("Ada's list".into()))
        ]
    );
    let shown = serde_json::to_string(&recorder.trace()).unwrap();
    assert!(!shown.contains("Ada's list"), "{shown}");
    assert!(shown.contains("<10 characters>"), "{shown}");

    let saved = save(&recorder.steps(), &options("subscribe"), remedies()).unwrap();
    assert!(saved.yaml.contains("dialog: accept"), "{}", saved.yaml);
    assert!(saved.yaml.contains("prompt: ${prompt}"), "{}", saved.yaml);
    assert!(!saved.yaml.contains("Ada's list"), "{}", saved.yaml);
    assert_eq!(saved.params, vec!["prompt".to_owned()]);
    let inline = save(
        &recorder.steps(),
        &ScriptSaveArgs {
            inline_values: true,
            ..options("subscribe")
        },
        remedies(),
    )
    .unwrap();
    assert!(
        inline.yaml.contains("prompt: Ada's list"),
        "{}",
        inline.yaml
    );
    let planned = plan(&saved.yaml, &values(&[("prompt", "Lists")]), remedies()).unwrap();
    assert!(matches!(
        &planned.steps[3],
        Planned::Perform(.., Some(eoka_protocol::ScriptDialog::Prompt(text))) if text == "Lists"
    ));
    recorder.answered(["late".to_owned()], &eoka_protocol::ScriptDialog::Dismiss);
    recorder.clear();
    recorder.record("late", None, &click(text("Late")), &saved_status(), &[]);
    assert!(matches!(
        &recorder.steps()[0].kind,
        ScriptStepKind::Perform { dialog: None, .. }
    ));
}

#[tokio::test]
async fn replay_answers_the_dialog_its_step_recorded_and_waits_for_the_step() {
    let yaml = "name: subscribe\ntarget: { url: https://shop.test/ }\nactions:\n- perform:\n    action: { kind: click, target: { query: { kind: role, role: button, name: Subscribe } } }\n    dialog: dismiss\n    options: { expect: { kind: text, target: { query: { kind: role, role: status } }, value: Kept, contains: true } }\n";
    let planned = plan(yaml, &BTreeMap::new(), remedies()).unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut driver = Fake {
        sent: sent.clone(),
        answer: |request: &Request, _| match request {
            Request::ActionPerform(perform) => {
                let mut response = Response::err_detail(ErrorDetail::new(
                    "dialog_open",
                    "a confirm dialog is open",
                ));
                response.data = Some(json!({"id": perform.operation_id, "status": "running"}));
                response
            }
            Request::DialogDismiss => Response::ok(json!("Dialog dismissed")),
            _ => verified(),
        },
    };
    let (result, detail) = replay(&planned, &mut driver, 60_000, remedies()).await;
    assert!(detail.is_none(), "{detail:?}");
    assert_eq!(result.completed, 2);
    let sent = sent.lock().unwrap().clone();
    let Request::ActionPerform(click) = &sent[1] else {
        panic!("{:?}", sent[1]);
    };
    assert!(matches!(sent[2], Request::DialogDismiss), "{:?}", sent[2]);
    assert!(
        matches!(&sent[3], Request::OperationWait(wait) if wait.id == click.operation_id),
        "{:?}",
        sent[3]
    );
    assert_eq!(sent.len(), 4);
}

#[test]
fn secrets_in_recorded_urls_become_params() {
    let goto = |url: &str| eoka_protocol::ScriptStep {
        command: "open".into(),
        page_url: None,
        kind: ScriptStepKind::Goto { url: url.into() },
        unstable: None,
        unverified: false,
    };
    let steps = [
        goto("http://bob:pa55word@host.test/admin"),
        goto("https://shop.test/reset?reset_token=SECRET1&lang=en"),
        goto("https://app.test/callback#access_token=SECRET2&state=x"),
        goto("https://:onlypass@host.test/"),
    ];
    let saved = save(&steps, &options("Secrets"), remedies()).unwrap();
    for secret in ["pa55word", "SECRET1", "SECRET2", "onlypass"] {
        assert!(
            !saved.yaml.contains(secret),
            "{secret} leaked:\n{}",
            saved.yaml
        );
    }
    assert!(
        saved
            .yaml
            .contains("http://bob:${url_password}@host.test/admin"),
        "{}",
        saved.yaml
    );
    assert!(
        saved.yaml.contains("?reset_token=${reset_token}&lang=en"),
        "{}",
        saved.yaml
    );
    assert!(
        saved.yaml.contains("#access_token=${access_token}&state=x"),
        "{}",
        saved.yaml
    );
    assert!(
        saved.yaml.contains("https://:${url_password_2}@host.test/"),
        "{}",
        saved.yaml
    );
    assert_eq!(
        saved.params,
        [
            "url_password",
            "reset_token",
            "access_token",
            "url_password_2"
        ]
    );
    let inline = save(
        &steps,
        &ScriptSaveArgs {
            inline_values: true,
            ..options("Secrets")
        },
        remedies(),
    )
    .unwrap();
    assert!(inline.yaml.contains("reset_token=SECRET1"));
}

#[test]
fn fast_replay_paces_only_what_names_no_pace() {
    let paced = |yaml: &str| {
        let mut action: Action = serde_yaml::from_str(yaml).unwrap();
        let changed = hasten(&mut action);
        let value = serde_json::to_value(&action).unwrap();
        let pace = value
            .get("pace")
            .or(value.get("input_mode"))
            .cloned()
            .unwrap_or_default();
        (changed, pace, types_fast(&action))
    };
    let target = "target: { query: { kind: css, selector: a } }";
    for (yaml, expected) in [
        ("kind: click", (true, json!("native"), false)),
        ("kind: hover", (true, json!("native"), false)),
        ("kind: click, pace: human", (false, json!("human"), false)),
        ("kind: fill, value: x", (true, json!("sequential"), true)),
        ("kind: type, text: x", (true, json!("sequential"), true)),
        (
            "kind: fill, value: x, input_mode: human",
            (false, json!("human"), false),
        ),
        (
            "kind: fill, value: x, input_mode: bulk",
            (false, json!("bulk"), true),
        ),
        ("kind: focus", (false, json!(null), false)),
    ] {
        assert_eq!(
            paced(&format!("{{ {yaml}, {target} }}")),
            expected,
            "{yaml}"
        );
    }
}

#[test]
fn a_fast_replay_is_recorded_without_the_pace_it_was_given() {
    let mut fast = click(text("Buy"));
    assert!(hasten(&mut fast));
    let mut recorder = Recorder::default();
    recorder.hastened("hastened");
    recorder.record("hastened", None, &fast, &saved_status(), &[]);
    recorder.forget("hastened");
    recorder.record("own", None, &fast, &saved_status(), &[]);
    let paces: Vec<Value> = recorder
        .steps()
        .iter()
        .map(|step| match &step.kind {
            ScriptStepKind::Perform { action, .. } => action["pace"].clone(),
            ScriptStepKind::Goto { .. } => json!("goto"),
        })
        .collect();
    assert_eq!(paces, [json!(null), json!("native")]);
}

#[tokio::test]
async fn a_row_step_takes_its_typed_text_from_a_param_and_never_acts_without_its_row() {
    let mut recorder = Recorder::default();
    did(&mut recorder, &navigate("https://shop.test/"));
    did(&mut recorder, &fill(label("Name"), "Lamp 3"));
    let delete = LocatorSpec::role_named("button", "Delete");
    let checked = |target: &LocatorSpec| {
        expect(json!({"kind": "checked", "target": target, "checked": true}))
    };
    recorder.record(
        "op",
        Some(&Origin::new("click").with_target(Some(Replayable {
            row: vec!["Lamp 3".into()],
            ..Replayable::live(delete)
        }))),
        &click(backend(12)),
        &checked(&backend(12)),
        &[],
    );
    let saved = save(&recorder.steps(), &options("rows"), remedies()).unwrap();
    assert!(saved.warnings.is_empty(), "{:?}", saved.warnings);
    assert!(!saved.yaml.contains("Lamp 3"), "{}", saved.yaml);
    for (name, completed) in [("Lamp 9", 3), ("Lamp 30", 2)] {
        let planned = plan(&saved.yaml, &values(&[("name", name)]), remedies()).unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let mut driver = Fake {
            sent: sent.clone(),
            answer: |request: &Request, _| match request {
                Request::AgentObserve(_) => Response::ok(observation()),
                _ => verified(),
            },
        };
        let (result, _) = replay(&planned, &mut driver, 60_000, remedies()).await;
        assert_eq!(result.completed, completed, "{name}");
        let clicked = sent
            .lock()
            .unwrap()
            .iter()
            .find_map(|request| match request {
                Request::ActionPerform(perform)
                    if perform.action.kind() == eoka::ActionKind::Click =>
                {
                    Some(perform.clone())
                }
                _ => None,
            });
        assert_eq!(clicked.is_some(), completed == 3);
        if let Some(clicked) = clicked {
            assert_eq!(clicked.action.target(), Some(&backend(77)));
            assert_eq!(
                serde_json::to_value(&clicked.options.expect).unwrap(),
                serde_json::to_value(checked(&backend(77)).expect).unwrap()
            );
        } else {
            let failed = result.failed_step.unwrap();
            assert_eq!(failed.status, OperationStatus::NotDispatched);
            assert_eq!(
                failed.step.locator.as_deref(),
                Some("role:button:Delete in the row \"Lamp 30\"")
            );
        }
    }
}

fn in_new_tab(opened: &[&str]) -> Recorder {
    let mut recorder = Recorder::default();
    let defaults = ActionOptions::default();
    did(&mut recorder, &navigate("https://shop.test/reports"));
    recorder.ran_in("A", None, Vec::new());
    recorder.landed("https://shop.test/reports".into());
    recorder.record_unverified("op", "A", None, &click(text("Open")), &defaults, &[]);
    recorder.ran_in("A", None, vec!["older".into()]);
    recorder.landed("https://shop.test/reports".into());
    let opened: Vec<String> = opened.iter().map(ToString::to_string).collect();
    recorder.switched("B", &opened);
    if recorder.awaits_url("B") {
        recorder.arrived("https://shop.test/report/7?from=list".into());
    }
    recorder.record("op", None, &click(text("Approve")), &saved_status(), &[]);
    recorder.ran_in("B", None, Vec::new());
    recorder
}

#[test]
fn switching_to_the_tab_a_click_opened_makes_the_click_lead_there() {
    let recorder = in_new_tab(&["older", "B"]);
    assert_eq!(recorder.stranded(1), Vec::<String>::new());
    let saved = save(&recorder.steps(), &options("report"), remedies()).unwrap();
    let planned = plan(&saved.yaml, &BTreeMap::new(), remedies()).unwrap();
    let Planned::Perform(request, ..) = &planned.steps[1] else {
        panic!("not a perform step");
    };
    assert!(!request.exploratory);
    assert_eq!(request.options.destination, eoka::Destination::NewTab);
    assert_eq!(
        serde_json::to_value(&request.options.expect).unwrap()["value"],
        "https://shop.test/report/7"
    );
}

#[test]
fn a_switch_to_a_tab_the_last_step_did_not_open_strands_the_next_step() {
    for opened in [&["older"][..], &[]] {
        let recorder = in_new_tab(opened);
        assert_eq!(recorder.stranded(1).len(), 1);
        assert_eq!(recorder.stranded(2).len(), 1);
        assert!(recorder.stranded(3).is_empty());
        let shared = Mutex::new(recorder);
        let answer = |args: Value| super::answer(&shared, "script_save", &args).unwrap();
        assert!(answer(json!({"name": "report"})).is_err());
        assert!(answer(json!({"name": "report", "allow_unstable": true})).is_ok());
        assert!(answer(json!({"name": "report", "from_step": 3})).is_ok());
    }
}

#[test]
fn a_select_through_a_view_reference_replays_with_the_usual_wait_for_its_target() {
    let mut recorder = Recorder::default();
    let select: Action = serde_json::from_value(json!({
        "kind": "select",
        "target": backend(11),
        "values": ["Blue"],
    }))
    .unwrap();
    let wait = |ms| ActionOptions::default().with_missing_target(Duration::from_millis(ms));
    let origin = through_view("step", 11);
    recorder.record("op", Some(&origin), &select, &wait(1_000), &[]);
    recorder.record("op", Some(&origin), &select, &wait(2_000), &[]);
    let steps = recorder.steps();
    assert_eq!(perform(&steps[0]).1, &json!({}));
    assert_eq!(perform(&steps[1]).1, &json!({"missing_target_ms": 2_000}));
}

#[test]
fn a_misspelled_script_is_answered_without_reading_the_others() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("checkout.yaml"), "name: [").unwrap();
    std::fs::write(directory.path().join("notes.txt"), "").unwrap();
    let missing = super::library::load_from(directory.path(), "chekout").unwrap_err();
    assert!(missing.ends_with("kept scripts: checkout"), "{missing}");
}
