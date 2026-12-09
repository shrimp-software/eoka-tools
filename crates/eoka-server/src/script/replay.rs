use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use eoka_protocol::runner_config::{Action as ScriptAction, Config, ParamDef, Params};
use eoka_protocol::{
    bind_script_frame, ActionPerformArgs, ActionSettings, AgentObserveArgs, ErrorDetail,
    FrameSummary, OpenArgs, OperationStatus, Request, Response, ScriptFailedStep, ScriptFrame,
    ScriptRunResult, ScriptStepSummary,
};
use serde_json::json;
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

fn unsupported(index: usize, kind: &str) -> Refusal {
    Refusal::RunnerOnly(format!(
        "actions[{index}] is `{kind}`; script run replays only `goto` and `perform` steps. Run this script with eoka-runner instead."
    ))
}

fn names<'a>(names: impl IntoIterator<Item = &'a String>, quote: &str) -> String {
    names
        .into_iter()
        .map(|name| format!("{quote}{name}{quote}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn plan(
    yaml: &str,
    values: &BTreeMap<String, String>,
    remedies: Remedies,
) -> Result<Plan, Refusal> {
    let document: serde_yaml::Mapping =
        serde_yaml::from_str(yaml).map_err(|error| format!("Invalid script YAML: {error}"))?;
    if let Some(key) = document
        .keys()
        .filter_map(serde_yaml::Value::as_str)
        .find(|key| !TOP_LEVEL.contains(key))
    {
        return Err(Refusal::RunnerOnly(format!(
            "`{key}` is not supported by script run, which replays name, params, target and actions in the current session. Run this script with eoka-runner instead."
        )));
    }
    for (key, missing) in [
        ("name", "The script needs a name"),
        ("target", "The script needs target.url"),
    ] {
        if !document.contains_key(key) {
            return Err(missing.into());
        }
    }
    let defs: BTreeMap<String, ParamDef> = document
        .get("params")
        .map(|params| serde_yaml::from_value(params.clone()))
        .transpose()
        .map_err(|error| format!("Invalid script params: {error}"))?
        .unwrap_or_default();
    let unknown: Vec<&String> = values
        .keys()
        .filter(|name| !defs.contains_key(*name))
        .collect();
    if !unknown.is_empty() {
        return Err(format!("The script declares no param named {}", names(unknown, "`")).into());
    }
    let missing: Vec<&String> = defs
        .iter()
        .filter(|(name, def)| def.required && def.default.is_none() && !values.contains_key(*name))
        .map(|(name, _)| name)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Missing required params: {}. Pass each with {}.",
            names(missing, ""),
            remedies.param()
        )
        .into());
    }
    let params = values.iter().fold(Params::new(), |params, (name, value)| {
        params.set(name, value)
    });
    let config = Config::parse_with_params(yaml, &params).map_err(|error| error.to_string())?;
    let goto = |url: String, operation: ActionSettings| {
        Planned::Goto(OpenArgs {
            url,
            operation: ActionSettings {
                operation_id: None,
                ..operation
            },
            ..OpenArgs::default()
        })
    };
    let mut steps = vec![goto(config.target.url, ActionSettings::default())];
    for (index, action) in config.actions.into_iter().enumerate() {
        steps.push(match action {
            ScriptAction::Goto(action) => goto(action.url, action.operation),
            ScriptAction::Perform(perform) => Planned::Perform(perform.request, perform.frame),
            other => return Err(unsupported(index, other.name())),
        });
    }
    Ok(Plan {
        name: config.name,
        steps,
    })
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
