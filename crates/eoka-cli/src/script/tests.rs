use super::*;
use crate::cli::test_support::parsed_command;
use crate::cli::{Cli, Command};
use clap::CommandFactory;
use eoka_protocol::operation_by_cmd;

fn script_action(args: &[&str]) -> ScriptAction {
    match parsed_command(args).1 {
        Command::Script { action } => action,
        _ => panic!("{args:?} is not a script command"),
    }
}

#[test]
fn script_operations_are_spelled_the_way_the_cli_spells_them() {
    for cmd in [
        "script_save",
        "script_run",
        "script_list",
        "script_show",
        "script_clear",
    ] {
        let named = operation_by_cmd(cmd).unwrap().cli_command();
        let mut command = Cli::command();
        for word in named.split(' ') {
            command = command
                .find_subcommand(word)
                .unwrap_or_else(|| panic!("{cmd}: hints say `eoka {named}`, which has no `{word}`"))
                .clone();
        }
    }
}

#[test]
fn save_names_the_script_after_its_file_unless_told() {
    let ScriptAction::Save(args) = script_action(&["eoka", "script", "save", "flows/login.yaml"])
    else {
        panic!("not save");
    };
    let Request::ScriptSave(request) = save_request(&args) else {
        panic!("not a save request");
    };
    assert_eq!(request.name.as_deref(), Some("login"));
    assert_eq!(request.from_step, 1);
    assert!(!request.inline_values && !request.allow_unstable);
    let ScriptAction::Save(args) = script_action(&[
        "eoka",
        "script",
        "save",
        "x.yaml",
        "--name",
        "Checkout",
        "--from-step",
        "3",
        "--inline-values",
        "--allow-unstable",
    ]) else {
        panic!("not save");
    };
    let Request::ScriptSave(request) = save_request(&args) else {
        panic!("not a save request");
    };
    assert_eq!(request.name.as_deref(), Some("Checkout"));
    assert_eq!(request.from_step, 3);
    assert!(request.inline_values && request.allow_unstable);
    assert!(!request.keep);
}

#[test]
fn save_without_a_file_keeps_the_script_by_name() {
    let ScriptAction::Save(args) = script_action(&["eoka", "script", "save", "--name", "Log in"])
    else {
        panic!("not save");
    };
    let Request::ScriptSave(request) = save_request(&args) else {
        panic!("not a save request");
    };
    assert_eq!(request.name.as_deref(), Some("Log in"));
    assert!(request.keep);
}

#[test]
fn a_script_argument_is_a_file_when_it_looks_like_one() {
    assert!(is_file("flows/login"));
    assert!(is_file("login.yaml"));
    assert!(is_file("login.yml"));
    assert!(!is_file("log-in"));
    let directory = tempfile::tempdir().unwrap();
    let existing = directory.path().join("checkout");
    std::fs::write(&existing, "").unwrap();
    assert!(is_file(existing.to_str().unwrap()));
}

#[test]
fn a_failed_kept_run_says_to_keep_it_again_by_name() {
    let mut response = Response::err_detail(
        ErrorDetail::new("script_step_failed", "failed")
            .hint("when the task is done, `eoka --session work script save FILE` records it"),
    );
    response.data = Some(json!({"next": "`eoka --session work script save FILE` records it"}));
    let response = located(response, "log-in");
    assert!(response.data.unwrap()["next"]
        .as_str()
        .unwrap()
        .contains("script save --name log-in"));
}

#[test]
fn params_are_name_value_pairs() {
    let parsed = parse_params(&["email=a=b@c".into(), " password =pw".into()]).unwrap();
    assert_eq!(parsed["email"], "a=b@c");
    assert_eq!(parsed["password"], "pw");
    assert!(parse_params(&["novalue".into()]).is_err());
    assert!(parse_params(&["=x".into()]).is_err());
}

#[test]
fn a_run_is_checked_before_it_reaches_a_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("login.yaml");
    std::fs::write(
        &path,
        "name: login\nparams:\n  email: { required: true }\ntarget: { url: https://a.test }\nactions:\n  - perform: { action: { kind: fill, target: { query: { kind: label, text: Email } }, value: \"${email}\" } }\n",
    )
    .unwrap();
    let path = path.to_str().unwrap();
    let detail = run_request("work", path, &[], false).unwrap_err();
    assert_eq!(detail.code, "script_invalid");
    assert!(
        detail.message.contains("--param NAME=VALUE"),
        "{}",
        detail.message
    );
    let request = run_request("work", path, &["email=ada@example.com".into()], true).unwrap();
    assert!(request.fast);
    assert_eq!(request.params["email"], "ada@example.com");
    assert!(request.yaml.contains("${email}"));
    let missing = directory.path().join("none.yaml");
    let unreadable = run_request("work", missing.to_str().unwrap(), &[], false).unwrap_err();
    assert_eq!(unreadable.code, "script_invalid");
}

#[test]
fn a_failed_run_names_the_file_to_save_and_prints_where_to_continue() {
    let mut response = Response::err_detail(
        ErrorDetail::new("script_step_failed", "Step 2 of 2 (click) failed: gone")
            .hint("Step 1 replayed. Continue from step 2 by hand; when the task is done, `eoka --session work script save FILE` records the replayed and new steps together."),
    );
    response.data = Some(json!({
        "status": "not_dispatched",
        "name": "login",
        "total": 2,
        "completed": 1,
        "steps": [],
        "failed_step": {"index": 2, "action": "click", "locator": "role:button:Sign up",
                        "operation_id": "op", "status": "not_dispatched",
                        "error": {"code": "action_timeout", "message": "target not found"}, "result": null},
        "remaining": [],
        "observation_error": "tab closed",
        "next": "Step 1 replayed. Continue from step 2 by hand; when the task is done, `eoka --session work script save FILE` records the replayed and new steps together."
    }));
    let response = located(response, "/tmp/login.yaml");
    assert_eq!(response.exit_code(), 1);
    let data = response.data.as_ref().unwrap();
    assert_eq!(data["script"], "/tmp/login.yaml");
    assert!(data["next"]
        .as_str()
        .unwrap()
        .contains("script save /tmp/login.yaml"));
    assert!(response
        .error_detail
        .unwrap()
        .hint
        .unwrap()
        .contains("script save /tmp/login.yaml"));
    let text = failure_text(data);
    assert!(
        text.starts_with("Step 2 of 2 failed: click role:button:Sign up\n"),
        "{text}"
    );
    assert!(
        text.contains("Error [action_timeout]: target not found"),
        "{text}"
    );
    assert!(
        text.contains("Page observation failed: tab closed"),
        "{text}"
    );
}

#[test]
fn the_trace_prints_one_line_per_step() {
    let trace: ScriptTrace = serde_json::from_value(json!({
        "steps": [
            {"index": 1, "command": "open", "step": "goto", "url": "https://a.test/"},
            {"index": 3, "command": "step", "step": "perform",
             "action": {"kind": "click", "target": {"query": {"kind": "role", "role": "button", "name": "Delete"}}},
             "options": {}, "dialog": "accept"},
            {"index": 2, "command": "fill", "step": "perform",
             "action": {"kind": "fill", "target": {"query": {"kind": "label", "text": "Email"}}, "value": "<3 characters>"},
             "options": {}, "unstable": "frame id"}
        ],
        "dropped": 2
    }))
    .unwrap();
    let text = trace_text(&trace);
    assert!(text.contains("2 older steps were dropped"), "{text}");
    assert!(text.contains("  1. goto https://a.test/  [open]"), "{text}");
    assert!(
        text.contains("  3. click role:button:Delete, accept its dialog  [step]"),
        "{text}"
    );
    assert!(
        text.contains("  2. fill label:Email  [fill]\n     unstable: frame id"),
        "{text}"
    );
}
