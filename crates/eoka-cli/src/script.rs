mod locator;
mod replay;
mod save;
#[cfg(test)]
mod tests;
pub mod trace;

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use eoka_protocol::{wire, ErrorDetail, LaunchSpec, Response, ResponseMeta};
use serde_json::{json, Value};

use crate::cli::ScriptAction;
use trace::{Recorder, StepKind, Trace};

pub const METHOD: &str = "cli.script";

pub fn answer(recorder: &mut Recorder, params: &Value) -> Response {
    match params["op"].as_str() {
        Some("trace") => Response::ok(serde_json::to_value(recorder.trace()).unwrap_or_default()),
        Some("clear") => Response::ok(json!({ "cleared": recorder.clear() })),
        _ => Response::err("Unknown script operation"),
    }
}

fn failure(code: &str, message: impl Into<String>) -> Response {
    Response::err_detail(ErrorDetail::new(code, message).retryable(false))
}

async fn daemon(session: &str, op: &str) -> Result<Value, Response> {
    let path = eoka_sdk::session::socket_path(session);
    let stream = tokio::net::UnixStream::connect(&path).await.map_err(|_| {
        failure(
            "no_session",
            format!("No eoka daemon is running for session `{session}`, so nothing is recorded. Steps are recorded while a session runs."),
        )
    })?;
    let (reader, mut writer) = stream.into_split();
    let mut reader = tokio::io::BufReader::new(reader);
    let frame = json!({"id": 2, "method": METHOD, "params": {"op": op}});
    let response = tokio::time::timeout(
        Duration::from_secs(5),
        wire::call(&mut reader, &mut writer, Some(&frame)),
    )
    .await
    .map_err(|_| {
        failure(
            "daemon_unresponsive",
            "The daemon did not answer within 5 s",
        )
    })?
    .map_err(|error| failure("transport_error", error.to_string()))?;
    if !response.ok {
        let mut response = response;
        if let Some(detail) = response.error_detail.as_mut() {
            if detail.code == "unknown_method" || detail.message.contains(METHOD) {
                detail.hint = Some(format!("This session's daemon predates `eoka script`; it records nothing. `eoka --session {session} kill` restarts it (closing its browser)."));
            }
        }
        return Err(response);
    }
    Ok(response.data.unwrap_or_default())
}

fn redacted(trace: &Trace) -> Value {
    let steps: Vec<Value> = trace
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let mut value = serde_json::to_value(step).unwrap_or_default();
            value["index"] = json!(index + 1);
            for key in ["value", "text"] {
                if let Some(text) = value["action"][key].as_str() {
                    if matches!(value["action"]["kind"].as_str(), Some("fill" | "type")) {
                        value["action"][key] =
                            json!(format!("<{} characters>", text.chars().count()));
                    }
                }
            }
            value
        })
        .collect();
    json!({ "steps": steps, "dropped": trace.dropped })
}

fn trace_text(trace: &Trace) -> String {
    let mut text = String::new();
    if trace.steps.is_empty() {
        text.push_str("Nothing recorded yet. Verified `open` navigations and verified actions are recorded.\n");
    }
    if trace.dropped > 0 {
        let _ = writeln!(
            text,
            "{} older steps were dropped; at most {} are kept.",
            trace.dropped,
            trace::MAX_STEPS
        );
    }
    for (index, step) in trace.steps.iter().enumerate() {
        let line = match &step.kind {
            StepKind::Goto { url } => format!("goto {url}"),
            StepKind::Perform { action, .. } => {
                let (kind, detail) = locator::summary(action);
                match detail {
                    Some(detail) => format!("{kind} {detail}"),
                    None => kind,
                }
            }
        };
        let _ = write!(text, "{:>3}. {line}  [{}]", index + 1, step.command);
        if let Some(reason) = &step.unstable {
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
        .unwrap_or_default();
    let _ = writeln!(
        text,
        "Step {} of {} failed: {} {target}",
        failed["index"],
        data["total"],
        failed["action"].as_str().unwrap_or_default()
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
                "  {}. {} {}",
                step["index"],
                step["action"].as_str().unwrap_or_default(),
                step["locator"]
                    .as_str()
                    .or(step["url"].as_str())
                    .or(step["detail"].as_str())
                    .unwrap_or_default()
            );
        }
    }
    match data["observation"].is_object() {
        true => text.push_str(&observation_text(&data["observation"])),
        false => {
            let _ = writeln!(
                text,
                "Page observation failed: {}",
                data["observation_error"].as_str().unwrap_or("unknown")
            );
        }
    }
    let _ = writeln!(text, "Next: {}", data["next"].as_str().unwrap_or_default());
    text
}

fn write_script(path: &Path, yaml: &str, private: bool) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    if private {
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(yaml.as_bytes())?;
    file.sync_all()
}

fn default_name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "Recorded flow".into())
}

async fn save(session: &str, args: &crate::cli::ScriptSave) -> (Response, Option<String>) {
    let trace: Trace = match daemon(session, "trace").await {
        Ok(data) => serde_json::from_value(data).unwrap_or_default(),
        Err(response) => return (response, None),
    };
    let options = save::SaveOptions {
        name: args
            .name
            .clone()
            .unwrap_or_else(|| default_name(&args.path)),
        inline_values: args.inline_values,
        from_step: args.from_step,
        allow_unstable: args.allow_unstable,
    };
    let saved = match save::build(&trace.steps, &options) {
        Ok(saved) => saved,
        Err(message) => return (failure("script_not_saved", message), None),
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
    let path = std::path::absolute(&args.path)
        .unwrap_or_else(|_| args.path.clone())
        .to_string_lossy()
        .into_owned();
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
        let _ = writeln!(text, "Warning: unstable {warning}");
    }
    let _ = writeln!(text, "Replay: {run}");
    (
        Response::ok(json!({
            "path": path,
            "name": options.name,
            "url": saved.url,
            "steps": saved.steps,
            "params": saved.params,
            "warnings": saved.warnings,
            "replay": run,
        })),
        Some(text),
    )
}

async fn run_script(
    session: &str,
    spec: LaunchSpec,
    path: &Path,
    params: &[String],
) -> (Response, i32, Option<String>) {
    let yaml = match std::fs::read_to_string(path) {
        Ok(yaml) => yaml,
        Err(error) => {
            return (
                failure(
                    "script_invalid",
                    format!("Could not read {}: {error}", path.display()),
                ),
                1,
                None,
            )
        }
    };
    let plan = match replay::plan(&yaml, params) {
        Ok(plan) => plan,
        Err(message) => return (failure("script_invalid", message), 1, None),
    };
    if eoka_sdk::is_daemon_running(session) {
        if let Err(response) = daemon(session, "clear").await {
            return (response, 1, None);
        }
    }
    let script = path.display().to_string();
    let report = replay::replay(&plan, &script, session, |request| {
        let spec = spec.clone();
        async move {
            eoka_sdk::send_command(session, request, spec)
                .await
                .unwrap_or_else(|error| Response::err(error.to_string()))
        }
    })
    .await;
    if report.ok {
        let text = format!(
            "Replayed {} steps of {} ({}).\n",
            report.data["completed"], script, plan.name
        );
        return (Response::ok(report.data), 0, Some(text));
    }
    let text = failure_text(&report.data);
    let mut response = Response::err_detail(
        report
            .error
            .unwrap_or_else(|| ErrorDetail::new("script_step_failed", "A step was not verified")),
    );
    response.data = Some(report.data);
    (response, report.exit_code, Some(text))
}

pub async fn run(
    action: &ScriptAction,
    session: &str,
    spec: LaunchSpec,
    json_mode: bool,
    meta: ResponseMeta,
) -> i32 {
    let (response, code, text) = match action {
        ScriptAction::Show => match daemon(session, "trace").await {
            Ok(data) => {
                let trace: Trace = serde_json::from_value(data).unwrap_or_default();
                (Response::ok(redacted(&trace)), 0, Some(trace_text(&trace)))
            }
            Err(response) => (response, 1, None),
        },
        ScriptAction::Clear => match daemon(session, "clear").await {
            Ok(data) => {
                let text = format!("Cleared {} recorded steps.\n", data["cleared"]);
                (Response::ok(data), 0, Some(text))
            }
            Err(response) => (response, 1, None),
        },
        ScriptAction::Save(args) => {
            let (response, text) = save(session, args).await;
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
