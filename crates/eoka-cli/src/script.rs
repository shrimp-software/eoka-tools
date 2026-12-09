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
            ScriptStepKind::Perform { action, frame, .. } => {
                let (kind, detail) = eoka_server::script::summary(action);
                let line = match detail {
                    Some(detail) => format!("{kind} {detail}"),
                    None => kind,
                };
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
        name: Some(
            args.name
                .clone()
                .unwrap_or_else(|| default_name(&args.path)),
        ),
        from_step: args.from_step,
        inline_values: args.inline_values,
        allow_unstable: args.allow_unstable,
    })
}

async fn save(
    session: &str,
    spec: LaunchSpec,
    args: &crate::cli::ScriptSave,
) -> (Response, Option<String>) {
    let saved: ScriptSaveResult = match existing(session, save_request(args), spec).await {
        Ok(data) => match serde_json::from_value(data) {
            Ok(saved) => saved,
            Err(error) => return (failure("script_not_saved", error.to_string()), None),
        },
        Err(response) => return (*response, None),
    };
    if let Err(error) = write_script(&args.path, &saved.yaml, args.inline_values) {
        return (
            failure(
                "script_not_saved",
                format!("Could not write {}: {error}", args.path.display()),
            ),
            None,
        );
    }
    let path = absolute(&args.path);
    let params: String = saved
        .params
        .iter()
        .map(|param| format!(" --param {param}=..."))
        .collect();
    let run = format!("eoka --session {session} script run {path}{params}");
    let mut text = format!(
        "Saved {} steps to {path}, starting at {}\n",
        saved.steps, saved.url
    );
    if !saved.params.is_empty() {
        let _ = writeln!(text, "Params: {}", saved.params.join(", "));
    }
    for warning in &saved.warnings {
        let _ = writeln!(text, "Warning: {warning}");
    }
    let _ = writeln!(text, "Replay: {run}");
    (
        Response::ok(json!({
            "path": path,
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

pub fn run_request(
    session: &str,
    path: &Path,
    params: &[String],
) -> Result<ScriptRunArgs, ErrorDetail> {
    let yaml = std::fs::read_to_string(path)
        .map_err(|error| invalid(format!("Could not read {}: {error}", path.display())))?;
    let params = parse_params(params).map_err(invalid)?;
    let remedies = Remedies::for_surface(Surface::Cli, Some(session));
    match eoka_server::script::plan(&yaml, &params, remedies) {
        Ok(_) | Err(eoka_server::script::Refusal::RunnerOnly(_)) => {}
        Err(refusal) => return Err(invalid(refusal.to_string())),
    }
    Ok(ScriptRunArgs {
        yaml,
        params,
        timeout_ms: 300_000,
        base_dir: std::path::absolute(path)
            .ok()
            .and_then(|path| Some(path.parent()?.display().to_string())),
    })
}

pub fn located(mut response: Response, script: &str) -> Response {
    let Some(data) = response.data.as_mut().filter(|data| data.is_object()) else {
        return response;
    };
    data["script"] = json!(script);
    let with_file = |text: &str| text.replace("script save FILE", &format!("script save {script}"));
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
    path: &Path,
    params: &[String],
) -> (Response, i32, Option<String>) {
    let request = match run_request(session, path, params) {
        Ok(request) => request,
        Err(detail) => return (Response::err_detail(detail), 1, None),
    };
    let script = path.display().to_string();
    let response = eoka_sdk::send_command(session, Request::ScriptRun(request), spec)
        .await
        .unwrap_or_else(|error| failure("transport_error", error.to_string()));
    let response = located(response, &script);
    let code = response.exit_code();
    let data = response.data.clone().unwrap_or_default();
    if response.ok {
        let text = format!(
            "Ran {} steps of {} ({}).\n{}",
            data["completed"],
            script,
            data["name"].as_str().unwrap_or_default(),
            retarget_text(&data)
        );
        return (response, 0, Some(text));
    }
    let text = data["failed_step"]
        .is_object()
        .then(|| format!("{}{}", retarget_text(&data), failure_text(&data)));
    (response, code.max(1), text)
}

pub async fn run(
    action: &ScriptAction,
    session: &str,
    spec: LaunchSpec,
    json_mode: bool,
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
        ScriptAction::Run { path, params } => run_script(session, spec, path, params).await,
    };
    let response = response.with_meta(meta);
    match (json_mode, text) {
        (false, Some(text)) if response.ok => print!("{text}"),
        (false, Some(text)) => eprint!("{text}"),
        _ => crate::output::print_response(&response, json_mode),
    }
    code
}
