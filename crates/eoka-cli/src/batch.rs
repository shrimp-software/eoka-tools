use std::io::Read;

use serde_json::{json, Value};

use eoka_protocol::LaunchSpec;
use eoka_protocol::{Request, Response};

pub(crate) async fn run_batch(
    session_name: &str,
    spec: LaunchSpec,
    input: Option<&str>,
    file: Option<&std::path::Path>,
    bail: bool,
) -> Result<Response, String> {
    let requests =
        match read_batch_source(input, file).and_then(|source| parse_batch_requests(&source)) {
            Ok(requests) => requests,
            Err(message) => {
                return Ok(Response::err_detail(
                    eoka_protocol::ErrorDetail::new("invalid_input", message).explained(),
                ))
            }
        };
    let mut responses = Vec::with_capacity(requests.len());
    let mut first_error = None;
    let mut shutdown_daemon = false;

    for request in requests {
        let request_cmd = request.cmd().to_string();
        let response = eoka_sdk::send_command(session_name, request, spec.clone())
            .await
            .map_err(|e| e.to_string())?;
        if !response.ok && first_error.is_none() {
            first_error = response.error.clone();
        }
        let step = batch_step_effect(&request_cmd, &response, bail);
        shutdown_daemon |= step.shutdown_daemon;
        responses.push(response);
        if step.stop {
            break;
        }
    }

    if shutdown_daemon {
        let _ = eoka_sdk::kill_daemon(session_name);
    }

    let all_ok = first_error.is_none();
    let data = serde_json::to_value(responses).map_err(|e| e.to_string())?;
    Ok(Response {
        ok: all_ok,
        data: Some(data),
        error: first_error.clone(),
        error_detail: first_error
            .map(|message| eoka_protocol::ErrorDetail::new("batch_error", message)),
        meta: None,
    })
}

fn read_batch_source(
    input: Option<&str>,
    file: Option<&std::path::Path>,
) -> Result<String, String> {
    if let (Some(_), Some(_)) = (input, file) {
        return Err("Pass the batch inline or with --file, not both".into());
    }
    if let Some(path) = file {
        return std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read batch file '{}': {}", path.display(), e));
    }
    if let Some(input) = input {
        return Ok(input.to_string());
    }

    let mut source = String::new();
    std::io::stdin()
        .read_to_string(&mut source)
        .map_err(|e| format!("Failed to read batch JSON from stdin: {e}"))?;
    if source.trim().is_empty() {
        return Err("Batch JSON is empty. Pass JSON as an argument, via --file, or stdin.".into());
    }
    Ok(source)
}

pub(crate) fn parse_batch_requests(source: &str) -> Result<Vec<Request>, String> {
    let value: Value =
        serde_json::from_str(source).map_err(|e| format!("Invalid batch JSON: {e}"))?;
    let steps = match value {
        Value::Array(steps) => steps,
        other => vec![other],
    };

    steps
        .into_iter()
        .enumerate()
        .map(|(idx, step)| batch_step_to_request(idx, step))
        .collect()
}

fn step_error(idx: usize, problem: impl std::fmt::Display) -> String {
    format!("Batch step {} {problem}", idx + 1)
}

#[expect(clippy::expect_used, reason = "the length was checked")]
fn batch_step_to_request(idx: usize, step: Value) -> Result<Request, String> {
    let Value::Object(mut obj) = step else {
        return Err(step_error(idx, "must be an object"));
    };

    let (cmd, args) = if let Some(cmd) = obj.remove("cmd") {
        let cmd = cmd
            .as_str()
            .ok_or_else(|| step_error(idx, "field 'cmd' must be a string"))?
            .to_string();
        (cmd, obj.remove("args").unwrap_or(Value::Null))
    } else if obj.len() == 1 {
        obj.into_iter().next().expect("len checked")
    } else {
        return Err(step_error(
            idx,
            "must contain either {\"cmd\":...} or exactly one shorthand command",
        ));
    };
    let args = normalize_batch_args(idx, &cmd, args)?;
    eoka_protocol::request_from_cmd(&cmd, args)
        .map_err(|e| step_error(idx, format_args!("invalid command '{cmd}': {e}")))
}

fn normalize_batch_args(idx: usize, cmd: &str, value: Value) -> Result<Value, String> {
    if value.is_null() {
        return Ok(json!({}));
    }
    if value.is_object() {
        return Ok(value);
    }

    let key = match cmd {
        "wait" => return wait_arg(idx, value),
        "fill" => return pair_arg(idx, cmd, value, "target", "text"),
        "select" => return pair_arg(idx, cmd, value, "target", "value"),
        "open" | "fetch" | "tab_new" => "url",
        "eval" | "exec" => "code",
        "click" | "dblclick" | "hover" | "scroll" => "target",
        "key" => "key",
        "find" => "text",
        "captcha_inject" => "token",
        "spa_navigate" => "path",
        "tab_switch" | "tab_close" | "tab_attach" => "tab_id",
        _ => {
            return Err(step_error(
                idx,
                format_args!("command '{cmd}' requires object args"),
            ))
        }
    };
    value.as_str().map(|v| json!({ key: v })).ok_or_else(|| {
        step_error(
            idx,
            format_args!("command '{cmd}' requires string or object args"),
        )
    })
}

fn wait_arg(idx: usize, value: Value) -> Result<Value, String> {
    if let Some(ms) = value.as_u64() {
        return Ok(json!({ "ms": ms }));
    }
    if let Some(text) = value.as_str() {
        return Ok(json!({ "text": text }));
    }
    Err(step_error(
        idx,
        "command 'wait' requires milliseconds, text, or object args",
    ))
}

fn pair_arg(
    idx: usize,
    cmd: &str,
    value: Value,
    first_key: &str,
    second_key: &str,
) -> Result<Value, String> {
    let values = value.as_array().ok_or_else(|| {
        step_error(
            idx,
            format_args!(
                "command '{cmd}' requires [\"{first_key}\", \"{second_key}\"] or object args"
            ),
        )
    })?;
    let [first, second] = values.as_slice() else {
        return Err(step_error(
            idx,
            format_args!("command '{cmd}' requires exactly two array values"),
        ));
    };
    let string = |value: &Value, position: &str| {
        value.as_str().map(str::to_owned).ok_or_else(|| {
            step_error(
                idx,
                format_args!("command '{cmd}' {position} array value must be a string"),
            )
        })
    };
    Ok(json!({ first_key: string(first, "first")?, second_key: string(second, "second")? }))
}

struct BatchStepEffect {
    stop: bool,
    shutdown_daemon: bool,
}

fn batch_step_effect(cmd: &str, response: &Response, bail: bool) -> BatchStepEffect {
    let shutdown_daemon = cmd == "close" && response.ok;
    BatchStepEffect {
        stop: shutdown_daemon || (bail && !response.ok),
        shutdown_daemon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::test_support::parsed_command;
    use crate::cli::Command;

    #[tokio::test]
    async fn a_malformed_batch_is_invalid_input() {
        let spec = LaunchSpec::launch(true);
        for input in ["{}", "[1]", "nojson"] {
            let response = run_batch("unused", spec.clone(), Some(input), None, false)
                .await
                .unwrap();
            assert_eq!(
                response.error_detail.unwrap().code,
                "invalid_input",
                "{input}"
            );
        }
    }

    #[test]
    fn a_batch_comes_inline_or_from_a_file_not_both() {
        let error =
            read_batch_source(Some("[]"), Some(std::path::Path::new("steps.json"))).unwrap_err();
        assert!(error.contains("not both"), "{error}");
    }

    #[test]
    fn batch_cli_accepts_inline_json_argument() {
        let (_cli, command) = parsed_command(&["eoka", "batch", r#"[{"info":null}]"#]);

        match command {
            Command::Batch { input, file, bail } => {
                assert_eq!(input.as_deref(), Some(r#"[{"info":null}]"#));
                assert!(file.is_none());
                assert!(!bail);
            }
            _ => panic!("expected batch command"),
        }
    }

    #[test]
    fn batch_shorthand_matches_recreation_flow_shape() {
        let requests = parse_batch_requests(
            r#"[
                {"open":"https://www.recreation.gov/camping/campsites/71576?start_date=2026-08-02&end_date=2026-08-03"},
                {"wait":3000},
                {"eval":"\"patched\""},
                {"click":"Add to Cart"},
                {"wait":5000},
                {"info":null}
            ]"#,
        )
        .unwrap();

        assert_eq!(requests.len(), 6);
        assert_eq!(requests[0].cmd(), "open");
        assert_eq!(
            requests[0].args_json()["url"],
            "https://www.recreation.gov/camping/campsites/71576?start_date=2026-08-02&end_date=2026-08-03"
        );
        assert_eq!(requests[1].cmd(), "wait");
        assert_eq!(requests[1].args_json()["ms"], 3000);
        assert_eq!(requests[2].cmd(), "eval");
        assert_eq!(requests[2].args_json()["code"], "\"patched\"");
        assert_eq!(requests[3].cmd(), "click");
        assert_eq!(requests[3].args_json()["target"], "Add to Cart");
        assert_eq!(requests[5].cmd(), "info");
        assert_eq!(requests[5].args_json(), json!({}));
    }

    #[test]
    fn batch_accepts_canonical_cmd_args_steps() {
        let requests =
            parse_batch_requests(r#"[{"cmd":"eval","args":{"code":"window.location.href"}}]"#)
                .unwrap();

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].cmd(), "eval");
        assert_eq!(requests[0].args_json()["code"], "window.location.href");
    }

    #[test]
    fn batch_canonical_cmd_args_scalar_uses_protocol_command() {
        let requests = parse_batch_requests(r#"[{"cmd":"spa_navigate","args":"/cart"}]"#).unwrap();

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].cmd(), "spa_navigate");
        assert_eq!(requests[0].args_json()["path"], "/cart");
    }

    #[test]
    fn batch_accepts_captcha_inject_shorthand() {
        let requests = parse_batch_requests(r#"[{"captcha_inject":"token-123"}]"#).unwrap();

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].cmd(), "captcha_inject");
        assert_eq!(requests[0].args_json()["token"], "token-123");
    }

    #[test]
    fn batch_close_stops_and_marks_daemon_for_shutdown() {
        let effect = batch_step_effect("close", &Response::ok_text("Browser closed"), false);

        assert!(effect.stop);
        assert!(effect.shutdown_daemon);
    }

    #[test]
    fn batch_bail_still_stops_on_error_without_daemon_shutdown() {
        let effect = batch_step_effect("click", &Response::err("not found"), true);

        assert!(effect.stop);
        assert!(!effect.shutdown_daemon);
    }

    #[test]
    fn batch_accepts_zero_argument_commands_in_every_step_form() {
        let requests = parse_batch_requests(
            r#"[
                {"frames":null},
                {"content":{}},
                {"cmd":"frames","args":{}},
                {"cmd":"content"},
                {"back":null}
            ]"#,
        )
        .unwrap();

        let cmds: Vec<_> = requests.iter().map(eoka_protocol::Request::cmd).collect();
        assert_eq!(cmds, ["frames", "content", "frames", "content", "back"]);
    }

    #[test]
    fn batch_names_the_step_of_an_unknown_command() {
        let err = parse_batch_requests(r#"[{"info":null},{"nope":{}}]"#).unwrap_err();

        assert!(
            err.starts_with("Batch step 2 invalid command 'nope'"),
            "{err}"
        );
    }

    #[test]
    fn batch_rejects_ambiguous_shorthand_step() {
        let err = parse_batch_requests(r#"[{"click":"A","eval":"B"}]"#).unwrap_err();

        assert!(err.contains("exactly one shorthand command"));
    }

    #[test]
    fn batch_rejects_scalar_step() {
        let err = parse_batch_requests(r#"["click Add"]"#).unwrap_err();

        assert!(err.contains("must be an object"));
    }
}
