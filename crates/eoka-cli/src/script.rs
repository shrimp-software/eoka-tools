#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use eoka_protocol::{
    ErrorDetail, LaunchSpec, Request, Response, ResponseMeta, ScriptRunArgs, ScriptSaveArgs,
    ScriptSaveResult, ScriptStepKind, ScriptTrace, SCRIPT_MAX_STEPS,
};
use eoka_server::engine::blockers::{Remedies, Surface};
use serde_json::{json, Value};

use crate::cli::ScriptAction;

fn failure(code: &str, message: impl Into<String>) -> Response {
    Response::err_detail(ErrorDetail::new(code, message).retryable(false))
}

async fn existing(
    session: &str,
    request: Request,
    spec: LaunchSpec,
) -> Result<Value, Box<Response>> {
    if !eoka_sdk::is_daemon_running(session) {
        return Err(Box::new(failure(
            "no_session",
            format!("No eoka daemon is running for session `{session}`, so nothing is recorded. Steps are recorded while a session runs."),
        )));
    }
    let response = eoka_sdk::send_command(session, request, spec)
        .await
        .unwrap_or_else(|error| failure("transport_error", error.to_string()));
    if response.ok {
        Ok(response.data.unwrap_or_default())
    } else {
        Err(Box::new(response))
    }
}

pub fn parse_params(raw: &[String]) -> Result<BTreeMap<String, String>, String> {
    raw.iter()
        .map(|pair| {
            pair.split_once('=')
                .map(|(key, value)| (key.trim().to_owned(), value.to_owned()))
                .filter(|(key, _)| !key.is_empty())
                .ok_or_else(|| format!("--param `{pair}` is not NAME=VALUE"))
        })
        .collect()
}

fn trace_text(trace: &ScriptTrace) -> String {
    let mut text = String::new();
    if trace.steps.is_empty() {
        text.push_str(
            "Nothing recorded yet. Every navigation and every action that succeeded is recorded.\n",
        );
    }
    if trace.dropped > 0 {
        let _ = writeln!(
            text,
            "{} older steps were dropped; at most {SCRIPT_MAX_STEPS} are kept.",
            trace.dropped,
        );
    }
    for entry in &trace.steps {
        let line = match &entry.step.kind {
            ScriptStepKind::Goto { url } => format!("goto {url}"),
            ScriptStepKind::Perform {
                action,
                frame,
                dialog,
                ..
            } => {
                let (kind, detail) = eoka_server::script::summary(action);
                let mut line = match detail {
                    Some(detail) => format!("{kind} {detail}"),
                    None => kind,
                };
                match dialog {
                    Some(eoka_protocol::ScriptDialog::Accept) => {
                        line.push_str(", accept its dialog");
                    }
                    Some(eoka_protocol::ScriptDialog::Dismiss) => {
                        line.push_str(", dismiss its dialog");
                    }
                    Some(eoka_protocol::ScriptDialog::Prompt(text)) => {
                        line.push_str(&format!(", answer its prompt with {text}"));
                    }
                    None => {}
                }
                match frame {
                    Some(frame) => format!("{line} in {}", frame.describe()),
                    None => line,
                }
            }
        };
        let _ = write!(text, "{:>3}. {line}  [{}]", entry.index, entry.step.command);
        if let Some(reason) = &entry.step.unstable {
            let _ = write!(text, "\n     unstable: {reason}");
        }
        text.push('\n');
    }
    text
}

fn observation_text(observation: &Value) -> String {
    let mut text = String::new();
    if let Some(page) = observation.get("page").filter(|page| !page.is_null()) {
        let _ = writeln!(
            text,
            "Page: {} ({})",
            page["url"].as_str().unwrap_or_default(),
            page["title"].as_str().unwrap_or_default()
        );
    }
    let controls = observation["controls"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !controls.is_empty() {
        text.push_str("Controls:\n");
    }
    for control in controls.iter().take(25) {
        let _ = writeln!(
            text,
            "  {} {} {:?}{}",
            control["target"].as_str().unwrap_or_default(),
            control["role"].as_str().unwrap_or_default(),
            control["name"].as_str().unwrap_or_default(),
            if control["disabled"] == true {
                " (disabled)"
            } else {
                ""
            }
        );
    }
    if controls.len() > 25 {
        let _ = writeln!(text, "  ... {} more; run `view`", controls.len() - 25);
    }
    text
}

fn failure_text(data: &Value) -> String {
    let mut text = String::new();
    let failed = &data["failed_step"];
    let target = failed["locator"]
        .as_str()
        .or(failed["url"].as_str())
        .or(failed["detail"].as_str())
        .map_or_else(Default::default, |target| format!(" {target}"));
    let _ = writeln!(
        text,
        "Step {} of {} failed: {}{target}{}",
        failed["index"],
        data["total"],
        failed["action"].as_str().unwrap_or_default(),
        failed["frame"]
            .as_str()
            .map_or_else(Default::default, |frame| format!(" in {frame}"))
    );
    if let Some(error) = failed["error"].as_object() {
        let _ = writeln!(
            text,
            "Error [{}]: {}",
            error
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
        );
    }
    if let Some(status) = failed["status"].as_str() {
        let _ = writeln!(text, "Status: {status}");
    }
    if let Some(id) = failed["operation_id"].as_str() {
        let _ = writeln!(text, "Operation: {id}");
    }
    let _ = writeln!(text, "Completed: {} steps", data["completed"]);
    let remaining = data["remaining"].as_array().cloned().unwrap_or_default();
    if !remaining.is_empty() {
        text.push_str("Not run:\n");
        for step in remaining {
            let _ = writeln!(
                text,
                "  {}. {}{}",
                step["index"],
                step["action"].as_str().unwrap_or_default(),
                step["locator"]
                    .as_str()
                    .or(step["url"].as_str())
                    .or(step["detail"].as_str())
                    .map_or_else(Default::default, |target| format!(" {target}"))
            );
        }
    }
    if data["observation"].is_object() {
        text.push_str(&observation_text(&data["observation"]));
    } else {
        let _ = writeln!(
            text,
            "Page observation failed: {}",
            data["observation_error"].as_str().unwrap_or("unknown")
        );
    }
    let _ = writeln!(text, "Next: {}", data["next"].as_str().unwrap_or_default());
    text
}

fn write_script(path: &Path, yaml: &str, private: bool) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(path)?;
    file.write_all(yaml.as_bytes())?;
    file.sync_all()
}

fn default_name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| eoka_server::script::DEFAULT_NAME.into())
}

fn absolute(path: &Path) -> String {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

pub fn save_request(args: &crate::cli::ScriptSave) -> Request {
    Request::ScriptSave(ScriptSaveArgs {
        name: args
            .name
            .clone()
            .or_else(|| args.path.as_deref().map(default_name)),
        from_step: args.from_step,
        inline_values: args.inline_values,
        allow_unstable: args.allow_unstable,
        keep: args.path.is_none(),
    })
}

async fn save(
    session: &str,
    spec: LaunchSpec,
    args: &crate::cli::ScriptSave,
) -> (Response, Option<String>) {
    if args.path.is_none()
        && args
            .name
            .as_deref()
            .is_none_or(|name| name.trim().is_empty())
    {
        return (
            failure(
                "invalid_input",
                "Name the script to keep (--name NAME), or give a FILE to write",
            ),
            None,
        );
    }
    let saved: ScriptSaveResult = match existing(session, save_request(args), spec).await {
        Ok(data) => match serde_json::from_value(data) {
            Ok(saved) => saved,
            Err(error) => return (failure("script_not_saved", error.to_string()), None),
        },
        Err(response) => return (*response, None),
    };
    let path = match (&args.path, &saved.kept) {
        (Some(file), _) => {
            if let Err(error) = write_script(file, &saved.yaml, args.inline_values) {
                return (
                    failure(
                        "script_not_saved",
                        format!("Could not write {}: {error}", file.display()),
                    ),
                    None,
                );
            }
            absolute(file)
        }
        (None, Some(kept)) => kept.clone(),
        (None, None) => {
            return (
                failure("script_not_saved", "The session did not keep the script"),
                None,
            )
        }
    };
    let params: String = saved
        .params
        .iter()
        .map(|param| format!(" --param {param}=..."))
        .collect();
    let run = format!(
        "eoka --session {} script run {}{params}",
        eoka_protocol::shell_word(session),
        eoka_protocol::shell_word(&path.to_string())
    );
    let mut text = if args.path.is_some() {
        format!(
            "Saved {} steps to {path}, starting at {}\n",
            saved.steps, saved.url
        )
    } else {
        format!(
            "Kept {} steps as `{path}`, starting at {}\n",
            saved.steps, saved.url
        )
    };
    if !saved.params.is_empty() {
        let _ = writeln!(text, "Params: {}", saved.params.join(", "));
    }
    for warning in &saved.warnings {
        let _ = writeln!(text, "Warning: {warning}");
    }
    let _ = writeln!(text, "Replay: {run}");
    (
        Response::ok(json!({
            "path": args.path.is_some().then(|| path.clone()),
            "kept": saved.kept,
            "name": saved.name,
            "url": saved.url,
            "steps": saved.steps,
            "params": saved.params,
            "warnings": saved.warnings,
            "replay": run,
        })),
        Some(text),
    )
}

fn invalid(message: impl Into<String>) -> ErrorDetail {
    ErrorDetail::new("script_invalid", message).retryable(false)
}

pub fn is_file(script: &str) -> bool {
    let path = Path::new(script);
    path.components().count() > 1
        || path
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml")
        || path.is_file()
}

pub fn run_request(
    session: &str,
    script: &str,
    params: &[String],
) -> Result<ScriptRunArgs, ErrorDetail> {
    let path = Path::new(script);
    let (yaml, base_dir) = if is_file(script) {
        let yaml = std::fs::read_to_string(path)
            .map_err(|error| invalid(format!("Could not read {}: {error}", path.display())))?;
        let base_dir = std::path::absolute(path)
            .ok()
            .and_then(|path| Some(path.parent()?.display().to_string()));
        (yaml, base_dir)
    } else {
        (
            eoka_server::script::library::load(script).map_err(invalid)?,
            None,
        )
    };
    let params = parse_params(params).map_err(invalid)?;
    let remedies = Remedies::for_surface(Surface::Cli, Some(session));
    match eoka_server::script::plan(&yaml, &params, remedies) {
        Ok(_) | Err(eoka_server::script::Refusal::RunnerOnly(_)) => {}
        Err(refusal) => return Err(invalid(refusal.to_string())),
    }
    Ok(ScriptRunArgs {
        yaml,
        name: None,
        params,
        timeout_ms: 300_000,
        base_dir,
    })
}

pub fn located(mut response: Response, script: &str) -> Response {
    let Some(data) = response.data.as_mut().filter(|data| data.is_object()) else {
        return response;
    };
    data["script"] = json!(script);
    let again = if is_file(script) {
        format!("script save {script}")
    } else {
        format!("script save --name {script}")
    };
    let with_file = |text: &str| text.replace("script save FILE", &again);
    if let Some(next) = data["next"].as_str().map(with_file) {
        data["next"] = json!(next);
    }
    if let Some(hint) = response
        .error_detail
        .as_mut()
        .and_then(|detail| detail.hint.as_mut())
    {
        *hint = with_file(hint);
    }
    response
}

fn retarget_text(data: &serde_json::Value) -> String {
    let Ok(retargeted) =
        serde_json::from_value::<Vec<eoka_protocol::ScriptRetarget>>(data["retargeted"].clone())
    else {
        return String::new();
    };
    let mut text: String = retargeted
        .iter()
        .map(|moved| {
            format!(
                "Step {} ran on its fallback {}: {} matched nothing.\n",
                moved.step, moved.used, moved.recorded
            )
        })
        .collect();
    if !text.is_empty() {
        text.push_str("The page changed since recording; update those targets in the script.\n");
    }
    text
}

async fn run_script(
    session: &str,
    spec: LaunchSpec,
    script: &str,
    params: &[String],
    agent_text: bool,
) -> (Response, i32, Option<String>) {
    let request = match run_request(session, script, params) {
        Ok(request) => request,
        Err(detail) => return (Response::err_detail(detail), 1, None),
    };
    let response = eoka_sdk::send_command(session, Request::ScriptRun(request), spec.clone())
        .await
        .unwrap_or_else(|error| failure("transport_error", error.to_string()));
    let response = located(response, script);
    let code = response.exit_code();
    let data = response.data.clone().unwrap_or_default();
    if response.ok {
        let mut text = format!(
            "Ran {} steps of {} ({}).\n{}",
            data["completed"],
            script,
            data["name"].as_str().unwrap_or_default(),
            retarget_text(&data)
        );
        if agent_text {
            text.push_str(&ended_on(session, spec).await);
        }
        return (response, 0, Some(text));
    }
    let text = data["failed_step"]
        .is_object()
        .then(|| format!("{}{}", retarget_text(&data), failure_text(&data)));
    (response, code.max(1), text)
}

async fn ended_on(session: &str, spec: LaunchSpec) -> String {
    let observed = eoka_sdk::send_command(
        session,
        Request::AgentObserve(eoka_protocol::AgentObserveArgs::default()),
        spec,
    )
    .await;
    match observed {
        Ok(observed) if observed.ok => observed
            .data
            .and_then(|data| serde_json::from_value(data).ok())
            .map_or_else(
                || "Page state unreadable; run `view`.\n".to_owned(),
                |observation| eoka_protocol::observation_text(&observation),
            ),
        Ok(observed) => format!(
            "Page observation failed: {}\n",
            observed.error.unwrap_or_default()
        ),
        Err(error) => format!("Page observation failed: {error}\n"),
    }
}

fn list_text(list: &eoka_protocol::ScriptList) -> String {
    if list.scripts.is_empty() {
        return "No kept scripts. Keep one with `script save --name NAME` after a task.\n".into();
    }
    list.scripts
        .iter()
        .map(|script| format!("{}\n", eoka_protocol::kept_script_line(script)))
        .collect()
}

pub async fn run(
    action: &ScriptAction,
    session: &str,
    spec: LaunchSpec,
    json_mode: bool,
    agent_text: bool,
    meta: ResponseMeta,
) -> i32 {
    let (response, code, text) = match action {
        ScriptAction::Show => match existing(session, Request::ScriptShow, spec).await {
            Ok(data) => {
                let trace: ScriptTrace = serde_json::from_value(data.clone()).unwrap_or_default();
                (Response::ok(data), 0, Some(trace_text(&trace)))
            }
            Err(response) => (*response, 1, None),
        },
        ScriptAction::Clear => match existing(session, Request::ScriptClear, spec).await {
            Ok(data) => {
                let text = format!("Cleared {} recorded steps.\n", data["cleared"]);
                (Response::ok(data), 0, Some(text))
            }
            Err(response) => (*response, 1, None),
        },
        ScriptAction::Save(args) => {
            let (response, text) = save(session, spec, args).await;
            let code = i32::from(!response.ok);
            (response, code, text)
        }
        ScriptAction::Run { script, params } => {
            run_script(session, spec, script, params, agent_text).await
        }
        ScriptAction::List { url } => {
            let list = eoka_server::script::library::list(url.as_deref());
            let text = list_text(&list);
            (Response::ok(json!(list)), 0, Some(text))
        }
    };
    let response = response.with_meta(meta);
    let text_mode = !json_mode || agent_text;
    match (text_mode, text) {
        (true, Some(text)) if response.ok => print!("{text}"),
        (true, Some(text)) if agent_text => print!("{text}"),
        (true, Some(text)) => eprint!("{text}"),
        _ => crate::output::print_response(&response, json_mode),
    }
    code
}
