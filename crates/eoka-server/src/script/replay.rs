use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;

use eoka::{Action, ActionOptions};
use eoka_protocol::{
    bind_script_frame, check_script_frame, ActionPerformArgs, ActionSettings, AgentObserveArgs,
    ErrorDetail, FrameSummary, OpenArgs, OperationStatus, Request, Response, ScriptFailedStep,
    ScriptFrame, ScriptRunResult, ScriptStepSummary,
};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::time::Instant;

use super::locator;
use crate::engine::blockers::Remedies;

const TOP_LEVEL: &[&str] = &["name", "params", "target", "actions"];
const FRAME_POLL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone)]
pub enum Planned {
    Goto(OpenArgs),
    Perform(ActionPerformArgs, Option<ScriptFrame>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Invalid(String),
    RunnerOnly(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Invalid(message) | Refusal::RunnerOnly(message) => f.write_str(message),
        }
    }
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Refusal::Invalid(message)
    }
}

impl From<&str> for Refusal {
    fn from(message: &str) -> Self {
        Refusal::Invalid(message.to_owned())
    }
}

#[derive(Debug)]
pub struct Plan {
    pub name: String,
    pub steps: Vec<Planned>,
}

pub type Sent<'a> = Pin<Box<dyn Future<Output = Response> + Send + 'a>>;

pub trait Driver: Send {
    fn send(&mut self, request: Request) -> Sent<'_>;
}

impl Planned {
    pub fn summary(&self, index: usize) -> ScriptStepSummary {
        let mut summary = ScriptStepSummary {
            index,
            action: String::new(),
            locator: None,
            url: None,
            detail: None,
            frame: None,
        };
        match self {
            Planned::Goto(open) => {
                summary.action = "goto".into();
                summary.url = Some(open.url.clone());
            }
            Planned::Perform(request, frame) => {
                let action = serde_json::to_value(&request.action).unwrap_or_default();
                let (kind, detail) = locator::summary(&action);
                summary.action = kind;
                summary.frame = frame.as_ref().map(ScriptFrame::describe);
                if action.get("target").is_some() {
                    summary.locator = detail;
                } else {
                    summary.detail = detail;
                }
            }
        }
        summary
    }

    fn sent(&self, response: &Response, status: OperationStatus) -> bool {
        let explored = matches!(self, Planned::Perform(request, _) if request.exploratory);
        let record = response.data.as_ref();
        explored
            && status == OperationStatus::OutcomeUnknown
            && record.is_some_and(|record| {
                record["dispatch_intent"] == true && record["error_code"].is_null()
            })
    }

    fn frame(&self) -> Option<&ScriptFrame> {
        match self {
            Planned::Perform(_, frame) => frame.as_ref(),
            Planned::Goto(_) => None,
        }
    }

    fn deadline(&self, run: Instant) -> Instant {
        match self {
            Planned::Perform(request, _) => {
                run.min(Instant::now() + Duration::from_millis(request.options.timeout_ms))
            }
            Planned::Goto(_) => run,
        }
    }

    fn request(&self, frame_id: Option<&str>) -> Result<(Request, String), String> {
        let fresh = uuid::Uuid::new_v4().to_string();
        let request = match self.clone() {
            Planned::Goto(mut open) => {
                open.operation.operation_id = Some(fresh.clone());
                Request::Open(open)
            }
            Planned::Perform(mut request, _) => {
                if let Some(frame_id) = frame_id {
                    request = bind_script_frame(request, frame_id)?;
                }
                request.operation_id = fresh.clone();
                Request::ActionPerform(request)
            }
        };
        Ok((request, fresh))
    }
}

fn frames_of(response: Response) -> Result<Vec<FrameSummary>, String> {
    if !response.ok {
        return Err(response
            .error_detail
            .map(|detail| detail.message)
            .or(response.error)
            .unwrap_or_else(|| "frames unavailable".into()));
    }
    serde_json::from_value(response.data.unwrap_or_default()).map_err(|error| error.to_string())
}

fn frame_missing(
    frame: &ScriptFrame,
    waited: Duration,
    last: Result<Vec<FrameSummary>, String>,
) -> Response {
    let seen = match last {
        Ok(frames) if frames.len() > 1 => format!(
            "iframes on the page: {}",
            frames[1..]
                .iter()
                .take(8)
                .map(|frame| frame.url.chars().take(120).collect::<String>())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Ok(_) => "the page has no iframes".into(),
        Err(error) => format!("frames could not be read: {error}"),
    };
    let mut response = Response::err_detail(
        ErrorDetail::new(
            "frame_not_found",
            format!(
                "No {} appeared within {} ms; {seen}",
                frame.describe(),
                waited.as_millis()
            ),
        )
        .retryable(false),
    );
    response.data = Some(json!({"status": OperationStatus::NotDispatched}));
    response
}

async fn locate<D: Driver>(
    driver: &mut D,
    frame: &ScriptFrame,
    deadline: Instant,
) -> Result<String, Box<Response>> {
    let started = Instant::now();
    loop {
        let listed = frames_of(driver.send(Request::Frames).await);
        if let Ok(frames) = &listed {
            if let Some(found) = frame.find(frames) {
                return Ok(found.id.clone());
            }
        }
        if Instant::now() + FRAME_POLL > deadline {
            return Err(Box::new(frame_missing(frame, started.elapsed(), listed)));
        }
        tokio::time::sleep(FRAME_POLL).await;
    }
}

#[expect(
    clippy::string_slice,
    reason = "indices come from find on ASCII delimiters"
)]
fn substitute(
    text: &str,
    values: &BTreeMap<String, String>,
    defaults: &BTreeMap<String, Option<String>>,
) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 2..start + length];
        let value = values.get(name).cloned().or_else(|| {
            defaults
                .get(name)
                .map(|default| default.clone().unwrap_or_default())
        });
        result.push_str(&rest[..start]);
        match value {
            Some(value) => result.push_str(&value),
            None => result.push_str(&rest[start..=start + length]),
        }
        rest = &rest[start + length + 1..];
    }
    result.push_str(rest);
    result
}

fn substitute_all(
    value: &mut Value,
    values: &BTreeMap<String, String>,
    defaults: &BTreeMap<String, Option<String>>,
) {
    match value {
        Value::String(text) => *text = substitute(text, values, defaults),
        Value::Object(map) => map
            .values_mut()
            .for_each(|child| substitute_all(child, values, defaults)),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|child| substitute_all(child, values, defaults)),
        _ => {}
    }
}

fn unsupported(index: usize, kind: &str) -> Refusal {
    Refusal::RunnerOnly(format!(
        "actions[{index}] is `{kind}`; script run replays only `goto` and `perform` steps. Run this script with eoka-runner instead."
    ))
}

fn step(index: usize, entry: &Value) -> Result<Planned, Refusal> {
    let Some((kind, body)) = entry
        .as_object()
        .filter(|map| map.len() == 1)
        .and_then(|map| map.iter().next())
    else {
        return match entry.as_str() {
            Some(kind) => Err(unsupported(index, kind)),
            None => Err(format!("actions[{index}] must be a map with one key").into()),
        };
    };
    let invalid = |error: serde_json::Error| format!("actions[{index}].{kind}: {error}");
    match kind.as_str() {
        "goto" => {
            let url = body["url"]
                .as_str()
                .ok_or_else(|| format!("actions[{index}].goto needs a url"))?;
            let mut settings: ActionSettings =
                serde_json::from_value(body.clone()).map_err(invalid)?;
            settings.operation_id = None;
            let mut open: OpenArgs =
                serde_json::from_value(json!({ "url": url })).map_err(invalid)?;
            open.operation = settings;
            Ok(Planned::Goto(open))
        }
        "perform" => {
            let action: Action = serde_json::from_value(body["action"].clone()).map_err(invalid)?;
            let options: ActionOptions = match body.get("options") {
                Some(options) if !options.is_null() => {
                    serde_json::from_value(options.clone()).map_err(invalid)?
                }
                _ => ActionOptions::default(),
            };
            let frame: Option<ScriptFrame> = match body.get("frame") {
                Some(frame) if !frame.is_null() => {
                    Some(serde_json::from_value(frame.clone()).map_err(invalid)?)
                }
                _ => None,
            };
            let request = ActionPerformArgs {
                operation_id: String::new(),
                action,
                options,
                exploratory: body["exploratory"].as_bool().unwrap_or(false),
            };
            check_script_frame(&request, frame.as_ref()).map_err(|problem| {
                Refusal::Invalid(format!("actions[{index}].perform: {problem}"))
            })?;
            Ok(Planned::Perform(request, frame))
        }
        other => Err(unsupported(index, other)),
    }
}

pub fn plan(
    yaml: &str,
    values: &BTreeMap<String, String>,
    remedies: Remedies,
) -> Result<Plan, Refusal> {
    let mut document: Value =
        serde_yaml::from_str(yaml).map_err(|error| format!("Invalid script YAML: {error}"))?;
    let Some(map) = document.as_object() else {
        return Err("A script is a YAML map with name, target and actions".into());
    };
    if let Some(key) = map.keys().find(|key| !TOP_LEVEL.contains(&key.as_str())) {
        return Err(Refusal::RunnerOnly(format!(
            "`{key}` is not supported by script run, which replays name, params, target and actions in the current session. Run this script with eoka-runner instead."
        )));
    }
    let mut defaults = BTreeMap::new();
    let mut required = BTreeSet::new();
    if let Some(params) = map.get("params").and_then(Value::as_object) {
        for (name, definition) in params {
            let default = definition["default"].as_str().map(str::to_owned);
            if definition["required"].as_bool() == Some(true) && default.is_none() {
                required.insert(name.clone());
            }
            defaults.insert(name.clone(), default);
        }
    }
    let unknown: Vec<&String> = values
        .keys()
        .filter(|name| !defaults.contains_key(*name))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "The script declares no param named {}",
            unknown
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into());
    }
    let missing: Vec<&String> = required
        .iter()
        .filter(|name| !values.contains_key(*name))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Missing required params: {}. Pass each with {}.",
            missing
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            remedies.param()
        )
        .into());
    }
    if let Some(map) = document.as_object_mut() {
        map.remove("params");
    }
    substitute_all(&mut document, values, &defaults);
    let name = document["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or("The script needs a name")?
        .to_owned();
    let url = document["target"]["url"]
        .as_str()
        .filter(|url| !url.is_empty())
        .ok_or("The script needs target.url")?;
    let mut steps = vec![step(0, &json!({ "goto": { "url": url } }))?];
    if let Some(actions) = document.get("actions").filter(|actions| !actions.is_null()) {
        let actions = actions.as_array().ok_or("actions must be a list")?;
        for (index, entry) in actions.iter().enumerate() {
            steps.push(step(index, entry)?);
        }
    }
    Ok(Plan { name, steps })
}

fn destination(response: &Response) -> Option<String> {
    let data = response.data.as_ref()?;
    let receipt = data.get("receipt")?;
    let destination = receipt.get("destination_target_id")?.as_str()?;
    let source = data.get("target_id").and_then(serde_json::Value::as_str);
    (Some(destination) != source).then(|| destination.to_owned())
}

fn dialog_open(response: &Response) -> bool {
    let code =
        |detail: Option<&ErrorDetail>| detail.is_some_and(|detail| detail.code == "dialog_open");
    code(response.error_detail.as_ref())
        || response
            .data
            .as_ref()
            .and_then(|data| data.get("error"))
            .and_then(|error| serde_json::from_value::<ErrorDetail>(error.clone()).ok())
            .is_some_and(|detail| detail.code == "dialog_open")
}

fn status(response: &Response) -> OperationStatus {
    if let Some(status) = response
        .data
        .as_ref()
        .and_then(|data| data.get("status"))
        .and_then(|status| serde_json::from_value::<OperationStatus>(status.clone()).ok())
    {
        return status;
    }
    match response.exit_code() {
        0 => OperationStatus::VerifiedComplete,
        3 => OperationStatus::Running,
        4 => OperationStatus::OutcomeUnknown,
        _ => OperationStatus::NotDispatched,
    }
}

fn numbered(steps: &[Planned], from: usize) -> Vec<ScriptStepSummary> {
    steps
        .iter()
        .enumerate()
        .skip(from)
        .map(|(index, step)| step.summary(index + 1))
        .collect()
}

fn timed_out(deadline_ms: u64) -> Response {
    let mut response = Response::err_detail(
        ErrorDetail::new(
            "script_timeout",
            format!("The script run deadline of {deadline_ms} ms passed during this step; it may still finish"),
        )
        .retryable(false),
    );
    response.data = Some(json!({"status": OperationStatus::OutcomeUnknown}));
    response
}

pub async fn replay<D: Driver>(
    plan: &Plan,
    driver: &mut D,
    timeout_ms: u64,
    remedies: Remedies<'_>,
) -> (ScriptRunResult, Option<ErrorDetail>) {
    let total = plan.steps.len();
    let deadline = Instant::now() + std::time::Duration::from_millis(timeout_ms);
    let mut result = ScriptRunResult {
        status: OperationStatus::VerifiedComplete,
        name: plan.name.clone(),
        total,
        completed: 0,
        steps: numbered(&plan.steps, 0),
        failed_step: None,
        remaining: Vec::new(),
        observation: None,
        observation_error: None,
        next: None,
    };
    for (index, planned) in plan.steps.iter().enumerate() {
        let located = match planned.frame() {
            Some(frame) => Some(locate(driver, frame, planned.deadline(deadline)).await),
            None => None,
        };
        let (response, operation_id) = match located {
            Some(Err(missing)) => (*missing, None),
            located => {
                let frame_id = located.and_then(Result::ok);
                match planned.request(frame_id.as_deref()) {
                    Ok((request, operation_id)) => (
                        tokio::time::timeout_at(deadline, driver.send(request))
                            .await
                            .unwrap_or_else(|_| timed_out(timeout_ms)),
                        Some(operation_id),
                    ),
                    Err(error) => (
                        Response::server_error(crate::script::refused("script_invalid", error)),
                        None,
                    ),
                }
            }
        };
        let step_status = status(&response);
        if (step_status == OperationStatus::VerifiedComplete && response.ok)
            || planned.sent(&response, step_status)
        {
            result.completed = index + 1;
            if let Some(tab_id) = destination(&response) {
                driver
                    .send(Request::TabSwitch(eoka_protocol::TabIdArgs { tab_id }))
                    .await;
            }
            continue;
        }
        let observed = driver
            .send(Request::AgentObserve(AgentObserveArgs::default()))
            .await;
        if observed.ok {
            result.observation = observed
                .data
                .and_then(|data| serde_json::from_value(data).ok());
        } else {
            result.observation_error = observed.error;
        }
        let failed = ScriptFailedStep {
            step: planned.summary(index + 1),
            operation_id,
            status: match step_status {
                OperationStatus::VerifiedComplete => OperationStatus::NotDispatched,
                other => other,
            },
            error: response.error_detail.clone(),
            result: response.data.clone(),
        };
        let replayed = match index {
            0 => "No step was replayed".to_owned(),
            1 => "Step 1 replayed".to_owned(),
            _ => format!("Steps 1-{index} replayed"),
        };
        let resume = if dialog_open(&response) {
            format!(
            "Step {} was sent and a dialog is open: answer the dialog, do not repeat step {}, then continue from step {} by hand",
            index + 1,
            index + 1,
            index + 2,
        )
        } else {
            format!("Continue from step {} by hand", index + 1)
        };
        let next = format!(
            "{replayed}. {resume} ({}, then {}); when the task is done, {} records the replayed and new steps together.",
            remedies.view(),
            remedies.step(),
            remedies.script_save(),
        );
        let message = format!(
            "Step {} of {total} ({}) failed: {}",
            index + 1,
            failed.step.action,
            response
                .error_detail
                .as_ref()
                .map(|detail| detail.message.clone())
                .or(response.error.clone())
                .unwrap_or_else(|| "the step was not verified".into())
        );
        result.status = failed.status;
        result.failed_step = Some(failed);
        result.remaining = numbered(&plan.steps, index + 1);
        result.next = Some(next.clone());
        let detail = ErrorDetail::new("script_step_failed", message)
            .retryable(false)
            .hint(next);
        return (result, Some(detail));
    }
    (result, None)
}
