use super::replay;
use super::save::{self, SaveOptions};
use super::trace::{Recorder, StepKind};
use crate::cli::test_support::parsed_command;
use crate::command_request::{command_to_request, with_action_settings};
use eoka_protocol::{ActionSettings, ErrorDetail, Request, Response};
use serde_json::{json, Value};

const EXPECT_SAVED: &str =
    r##"{"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"Saved"}"##;

fn request(args: &[&str]) -> Request {
    let (cli, command) = parsed_command(args);
    with_action_settings(
        command_to_request(&command, true),
        ActionSettings {
            operation_id: cli.operation_id.clone(),
            expect: cli
                .expect
                .as_deref()
                .map(|raw| serde_json::from_str(raw).unwrap()),
            timeout_ms: cli.action_timeout_ms,
        },
    )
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

fn observation(id: &str, controls: Value) -> Value {
    json!({
        "observation_id": id,
        "tab_id": "tab",
        "page": {"tab_id": "tab", "url": "https://shop.test/login", "title": "Login", "ready_state": "complete",
                 "headings": [], "messages": [], "text_excerpt": "", "truncated": false},
        "tabs": [],
        "controls": controls,
        "truncated": false,
        "next_cursor": null,
        "total_controls": 0,
        "warnings": []
    })
}

fn control(target: &str, role: &str, name: &str, editable: bool) -> Value {
    json!({"target": target, "role": role, "name": name, "disabled": false, "checked": null, "expanded": null,
           "focused": false, "editable": editable, "readonly": false, "required": false, "invalid": false,
           "validation_message": null})
}

fn login_view() -> Value {
    observation(
        "obs-1",
        json!([
            control("@ns:11", "textbox", "Email", true),
            control("@ns:12", "textbox", "Password", true),
            control("@ns:13", "button", "Sign in", false),
            control("@ns:14", "button", "Sign in with SSO", false),
            control("@ns:15", "button", "", false),
            control("@ns:16", "button", "", false),
        ]),
    )
}

fn recorder_with_view() -> Recorder {
    let mut recorder = Recorder::default();
    recorder.remember(&login_view());
    recorder
}

fn perform_action(recorder: &Recorder, index: usize) -> Value {
    match &recorder.trace().steps[index].kind {
        StepKind::Perform { action, .. } => action.clone(),
        other => panic!("step {index} is {other:?}"),
    }
}

fn options(name: &str) -> SaveOptions {
    SaveOptions {
        name: name.into(),
        inline_values: false,
        from_step: 1,
        allow_unstable: false,
    }
}

#[test]
fn only_verified_navigations_and_actions_are_recorded() {
    let mut recorder = Recorder::default();
    let open = request(&["eoka", "open", "https://shop.test/login"]);
    assert!(recorder.note(&open, &verified()));
    let click = request(&["eoka", "--expect", EXPECT_SAVED, "click", "css:#save"]);
    assert!(!recorder.note(&click, &failed("not_dispatched")));
    assert!(!recorder.note(&click, &failed("outcome_unknown")));
    let mut unknown = verified();
    unknown.data = Some(json!({"status": "outcome_unknown"}));
    assert!(!recorder.note(&click, &unknown));
    for raw in [
        request(&["eoka", "eval", "document.title"]),
        request(&["eoka", "mouse-move", "10", "10"]),
        request(&["eoka", "key-down", "Shift"]),
        request(&["eoka", "info"]),
    ] {
        assert!(!recorder.note(&raw, &Response::ok(json!({"status": "verified_complete"}))));
    }
    assert!(recorder.note(&click, &verified()));
    let back = request(&["eoka", "back"]);
    assert!(recorder.note(&back, &verified()));

    let steps = recorder.trace().steps;
    assert_eq!(steps.len(), 3);
    assert_eq!(
        steps[0].kind,
        StepKind::Goto {
            url: "https://shop.test/login".into()
        }
    );
    let StepKind::Perform { action, options } = &steps[1].kind else {
        panic!("{:?}", steps[1]);
    };
    assert_eq!(action["kind"], "click");
    assert_eq!(
        action["target"]["query"],
        json!({"kind": "css", "selector": "#save"})
    );
    assert_eq!(options["expect"]["value"], "Saved");
    assert!(options.get("timeout_ms").is_none());
    assert_eq!(perform_action(&recorder, 2)["kind"], "back");
    assert!(steps.iter().all(|step| step.unstable.is_none()));
    assert_eq!(recorder.clear(), 3);
    assert!(recorder.trace().steps.is_empty());
}

#[test]
fn view_references_become_role_and_name_locators() {
    let mut recorder = recorder_with_view();
    let click = request(&["eoka", "--expect", EXPECT_SAVED, "click", "@ns:13"]);
    recorder.note(&click, &verified());
    assert_eq!(
        perform_action(&recorder, 0)["target"],
        json!({"query": {"kind": "role", "role": "button", "name": "Sign in", "exact": false}, "frame_id": null, "index": 0})
    );
    let sso = request(&["eoka", "--expect", EXPECT_SAVED, "click", "@ns:14"]);
    recorder.note(&sso, &verified());
    assert_eq!(perform_action(&recorder, 1)["target"]["index"], Value::Null);
    assert_eq!(
        perform_action(&recorder, 1)["target"]["query"]["name"],
        "Sign in with SSO"
    );

    let step = json!({
        "operation_id": "11111111-1111-4111-8111-111111111111",
        "action": {"kind": "fill", "target": "@ns:11", "text": "ada@example.com"}
    })
    .to_string();
    let step = request(&["eoka", "step", &step]);
    let mut stepped = verified();
    stepped.data = Some(
        json!({"status": "verified_complete", "observation": observation("obs-2", json!([]))}),
    );
    recorder.note(&step, &stepped);
    assert_eq!(
        perform_action(&recorder, 2)["target"]["query"],
        json!({"kind": "role", "role": "textbox", "name": "Email", "exact": false})
    );

    let perform = json!({
        "operation_id": "11111111-1111-4111-8111-111111111111",
        "action": {"kind": "click", "target": {"query": {"kind": "backend_node", "id": 12}}},
        "options": {"expect": {"kind": "visible", "target": {"query": {"kind": "backend_node", "id": 11}}}}
    })
    .to_string();
    recorder.note(&request(&["eoka", "action", &perform]), &verified());
    let StepKind::Perform { action, options } = &recorder.trace().steps[3].kind else {
        panic!("not a perform step");
    };
    assert_eq!(action["target"]["query"]["name"], "Password");
    assert_eq!(options["expect"]["target"]["query"]["name"], "Email");
    assert!(recorder
        .trace()
        .steps
        .iter()
        .all(|step| step.unstable.is_none()));
}

#[test]
fn text_targets_for_fields_resolve_like_the_server_does() {
    let mut recorder = recorder_with_view();
    recorder.note(
        &request(&["eoka", "fill", "email", "ada@example.com"]),
        &verified(),
    );
    assert_eq!(
        perform_action(&recorder, 0)["target"]["query"],
        json!({"kind": "role", "role": "textbox", "name": "Email", "exact": false})
    );
    let mut blind = Recorder::default();
    blind.note(
        &request(&["eoka", "fill", "Email", "ada@example.com"]),
        &verified(),
    );
    assert_eq!(
        perform_action(&blind, 0)["target"]["query"],
        json!({"kind": "label", "text": "Email", "exact": false})
    );
    blind.note(&request(&["eoka", "fill", "label:Email", "x"]), &verified());
    blind.note(
        &request(&["eoka", "fill", "role:textbox:Email", "x"]),
        &verified(),
    );
    assert_eq!(
        perform_action(&blind, 1)["target"]["query"]["kind"],
        "label"
    );
    assert_eq!(perform_action(&blind, 2)["target"]["query"]["kind"], "role");
}

#[test]
fn steps_without_a_stable_locator_are_marked_and_refused_by_save() {
    let mut recorder = recorder_with_view();
    recorder.note(
        &request(&["eoka", "open", "https://shop.test/login"]),
        &verified(),
    );
    recorder.note(
        &request(&["eoka", "--expect", EXPECT_SAVED, "click", "@ns:15"]),
        &verified(),
    );
    recorder.note(
        &request(&["eoka", "--expect", EXPECT_SAVED, "click", "@gone:99"]),
        &verified(),
    );
    let steps = recorder.trace().steps;
    assert!(steps[1]
        .unstable
        .as_deref()
        .unwrap()
        .contains("no accessible name"));
    assert!(steps[2].unstable.as_deref().unwrap().contains("@gone:99"));

    let refused = save::build(&steps, &options("flow")).unwrap_err();
    assert!(refused.contains("step 2:"), "{refused}");
    assert!(refused.contains("step 3:"), "{refused}");
    assert!(refused.contains("--allow-unstable"), "{refused}");
    let saved = save::build(
        &steps,
        &SaveOptions {
            allow_unstable: true,
            ..options("flow")
        },
    )
    .unwrap();
    assert_eq!(saved.warnings.len(), 2);
    eoka_runner::Config::parse(&saved.yaml).unwrap();
}

fn login_trace() -> Vec<super::trace::Step> {
    let mut recorder = recorder_with_view();
    recorder.note(
        &request(&["eoka", "open", "https://shop.test/login"]),
        &verified(),
    );
    recorder.note(
        &request(&["eoka", "fill", "@ns:11", "ada@example.com"]),
        &verified(),
    );
    recorder.note(
        &request(&["eoka", "fill", "@ns:12", "hunter2-secret"]),
        &verified(),
    );
    let typed = json!({
        "operation_id": "11111111-1111-4111-8111-111111111111",
        "action": {"kind": "type", "target": "label:Email", "text": "ada@example.com"},
        "expect": {"kind": "value", "target": {"query": {"kind": "label", "text": "Email"}}, "value": "ada@example.com"}
    })
    .to_string();
    recorder.note(&request(&["eoka", "step", &typed]), &verified());
    recorder.note(
        &request(&[
            "eoka",
            "--expect",
            r#"{"kind":"url","value":"/account","contains":true}"#,
            "click",
            "@ns:13",
        ]),
        &verified(),
    );
    recorder.note(
        &request(&["eoka", "select", "label:Plan", "pro"]),
        &verified(),
    );
    recorder.trace().steps
}

#[test]
fn typed_values_become_params_and_passwords_are_never_written() {
    let steps = login_trace();
    let saved = save::build(&steps, &options("login")).unwrap();
    assert!(!saved.yaml.contains("hunter2"), "{}", saved.yaml);
    assert!(!saved.yaml.contains("ada@example.com"), "{}", saved.yaml);
    assert_eq!(saved.params, vec!["email", "password"]);
    assert_eq!(saved.steps, 6);
    assert_eq!(saved.url, "https://shop.test/login");
    assert!(saved.yaml.contains("${email}"));
    assert!(saved.yaml.contains("${password}"));
    assert!(saved.yaml.contains("value: pro"), "{}", saved.yaml);

    let config = eoka_runner::Config::parse_with_params(
        &saved.yaml,
        &eoka_runner::Params::new()
            .set("email", "grace@example.com")
            .set("password", "pw"),
    )
    .unwrap();
    assert_eq!(config.name, "login");
    assert_eq!(config.target.url, "https://shop.test/login");
    assert_eq!(config.actions.len(), 5);
    assert!(config.params["password"].required);
    let typed = config
        .actions
        .iter()
        .find_map(|action| match action {
            eoka_runner::Action::Perform(request) if request.action.kind() == "type" => {
                Some(request.clone())
            }
            _ => None,
        })
        .unwrap();
    assert!(typed.operation_id.is_empty());
    let expect = serde_json::to_value(typed.options.expect.unwrap()).unwrap();
    assert_eq!(expect["value"], "grace@example.com");
    assert!(eoka_runner::Config::parse(&saved.yaml).is_err());

    let inline = save::build(
        &steps,
        &SaveOptions {
            inline_values: true,
            ..options("login")
        },
    )
    .unwrap();
    assert!(inline.params.is_empty());
    assert!(inline.yaml.contains("hunter2-secret"));
    eoka_runner::Config::parse(&inline.yaml).unwrap();
}

#[test]
fn saving_from_a_later_step_starts_at_that_page() {
    let steps = login_trace();
    let saved = save::build(
        &steps,
        &SaveOptions {
            from_step: 5,
            ..options("tail")
        },
    )
    .unwrap();
    assert_eq!(saved.url, "https://shop.test/login");
    assert_eq!(saved.steps, 3);
    assert!(saved.params.is_empty());
    eoka_runner::Config::parse(&saved.yaml).unwrap();
    assert!(save::build(
        &steps,
        &SaveOptions {
            from_step: 9,
            ..options("x")
        }
    )
    .is_err());
    assert!(save::build(&[], &options("x"))
        .unwrap_err()
        .contains("Nothing is recorded"));
}

#[test]
fn every_saved_script_plans_for_replay() {
    let saved = save::build(&login_trace(), &options("login")).unwrap();
    let missing = replay::plan(&saved.yaml, &[]).unwrap_err();
    assert!(missing.contains("email, password"), "{missing}");
    let plan = replay::plan(
        &saved.yaml,
        &["email=grace@example.com".into(), "password=pw".into()],
    )
    .unwrap();
    assert_eq!(plan.steps.len(), 6);
    assert!(
        matches!(&plan.steps[0], replay::Planned::Goto(open) if open.url == "https://shop.test/login")
    );
    let replay::Planned::Perform(fill) = &plan.steps[2] else {
        panic!("not a perform step");
    };
    assert_eq!(serde_json::to_value(&fill.action).unwrap()["value"], "pw");
    assert!(replay::plan(&saved.yaml, &["nope=1".into()])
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
        let error = replay::plan(yaml, &[]).unwrap_err();
        assert!(error.contains(expected), "{yaml}: {error}");
    }
}

#[tokio::test]
async fn replay_stops_at_the_first_unverified_step_and_reports_where_to_continue() {
    let saved = save::build(&login_trace(), &options("login")).unwrap();
    let plan = replay::plan(&saved.yaml, &["email=a@b.c".into(), "password=pw".into()]).unwrap();
    let sent = std::sync::Mutex::new(Vec::new());
    let report = replay::replay(&plan, "login.yaml", "work", |request| {
        sent.lock().unwrap().push(request.clone());
        let count = sent.lock().unwrap().len();
        async move {
            match (&request, count) {
                (Request::AgentObserve(_), _) => Response::ok(login_view()),
                (_, 1..=4) => verified(),
                _ => failed("not_dispatched"),
            }
        }
    })
    .await;
    assert!(!report.ok);
    assert_eq!(report.exit_code, 1);
    let data = &report.data;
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
    assert!(data["next"]
        .as_str()
        .unwrap()
        .contains("script save login.yaml"));
    assert_eq!(report.error.unwrap().code, "script_step_failed");
    let sent = sent.into_inner().unwrap();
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

    let unknown = replay::replay(&plan, "login.yaml", "work", |request| async move {
        match request {
            Request::AgentObserve(_) => Response::err("tab closed"),
            _ => failed("outcome_unknown"),
        }
    })
    .await;
    assert_eq!(unknown.exit_code, 4);
    assert_eq!(unknown.data["completed"], 0);
    assert_eq!(unknown.data["observation_error"], "tab closed");

    let done = replay::replay(&plan, "login.yaml", "work", |_| async { verified() }).await;
    assert!(done.ok);
    assert_eq!(done.data["completed"], 6);
}

#[test]
fn a_relative_open_is_saved_as_the_url_it_reached() {
    let mut recorder = Recorder::default();
    recorder.note(&request(&["eoka", "open", "/login"]), &verified());
    recorder.landed("https://shop.test/login".into());
    recorder.note(&request(&["eoka", "fill", "css:#q", "x"]), &verified());
    recorder.landed("https://shop.test/login".into());
    let steps = recorder.trace().steps;
    assert_eq!(
        steps[0].kind,
        StepKind::Goto {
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
    let open = request(&["eoka", "open", "https://a.test/"]);
    for _ in 0..super::trace::MAX_STEPS + 3 {
        recorder.note(&open, &verified());
    }
    let trace = recorder.trace();
    assert_eq!(trace.steps.len(), super::trace::MAX_STEPS);
    assert_eq!(trace.dropped, 3);
}
