use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use eoka_protocol::runner_config::{Action as ScriptAction, Config, ParamDef, Params};
use eoka_protocol::{
    bind_script_frame, retarget_script_step, ActionPerformArgs, ActionSettings, AgentObservation,
    AgentObserveArgs, ErrorDetail, FrameSummary, LocatorQuery, LocatorSpec, OpenArgs,
    OperationStatus, Request, Response, ScriptDialog, ScriptFailedStep, ScriptFrame,
    ScriptRetarget, ScriptRunResult, ScriptStepSummary,
};
use serde_json::json;
use std::time::Duration;
use tokio::time::Instant;

use super::{locator, Answers};
use crate::engine::blockers::Remedies;

const TOP_LEVEL: &[&str] = &["name", "params", "target", "actions"];
const FRAME_POLL: Duration = Duration::from_millis(100);
const FALLBACK_WAIT_MS: u64 = 500;

#[derive(Debug, Clone, Copy)]
enum Candidate<'a> {
    Only,
    Recorded,
    Fallback(&'a LocatorSpec),
}

#[derive(Debug, Clone)]
pub enum Planned {
    Goto(OpenArgs),
    Perform(
        ActionPerformArgs,
        Option<ScriptFrame>,
        Vec<LocatorSpec>,
        Vec<String>,
        Option<ScriptDialog>,
    ),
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
pub type Found<'a> = Pin<Box<dyn Future<Output = Result<LocatorSpec, String>> + Send + 'a>>;

pub trait Driver: Send {
    fn page(&self) -> Option<eoka::Page>;
    fn pauses_after(&self, _action: &eoka::Action) -> bool {
        false
    }
    fn send(&mut self, request: Request) -> Sent<'_>;
    fn find_in_row<'a>(
        &'a mut self,
        operation_id: &'a str,
        target: LocatorSpec,
        row: &'a [String],
        wait: Duration,
    ) -> Found<'a>;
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
            Planned::Perform(request, frame, ..) => {
                let action = serde_json::to_value(&request.action).unwrap_or_default();
                let (kind, detail) = locator::summary(&action);
                summary.action = kind;
                summary.frame = frame.as_ref().map(ScriptFrame::describe);
                if action.get("target").is_some() {
                    summary.locator = detail.map(|detail| locator::in_row(detail, self.row()));
                } else {
                    summary.detail = detail;
                }
            }
        }
        summary
    }

    fn sent(&self, response: &Response, status: OperationStatus) -> bool {
        let explored = matches!(self, Planned::Perform(request, ..) if request.exploratory);
        let record = response.data.as_ref();
        explored
            && status == OperationStatus::OutcomeUnknown
            && record.is_some_and(|record| {
                record["dispatch_intent"] == true && record["error_code"].is_null()
            })
    }

    fn dialog(&self) -> Option<&ScriptDialog> {
        match self {
            Planned::Perform(.., dialog) => dialog.as_ref(),
            Planned::Goto(_) => None,
        }
    }

    fn frame(&self) -> Option<&ScriptFrame> {
        match self {
            Planned::Perform(_, frame, ..) => frame.as_ref(),
            Planned::Goto(_) => None,
        }
    }

    fn deadline(&self, run: Instant) -> Instant {
        match self {
            Planned::Perform(request, ..) => {
                run.min(Instant::now() + Duration::from_millis(request.options.timeout_ms))
            }
            Planned::Goto(_) => run,
        }
    }

    fn fallback(&self) -> &[LocatorSpec] {
        match self {
            Planned::Perform(_, _, fallback, ..) => fallback,
            Planned::Goto(_) => &[],
        }
    }

    fn row(&self) -> &[String] {
        match self {
            Planned::Perform(_, _, _, row, _) => row,
            Planned::Goto(_) => &[],
        }
    }

    fn target(&self) -> Option<LocatorSpec> {
        let Planned::Perform(request, ..) = self else {
            return None;
        };
        let action = serde_json::to_value(&request.action).ok()?;
        serde_json::from_value(action.get("target")?.clone()).ok()
    }

    fn missing_target_ms(&self) -> u64 {
        match self {
            Planned::Perform(request, ..) => request.options.missing_target_ms,
            Planned::Goto(_) => 0,
        }
    }

    fn request(
        &self,
        frame_id: Option<&str>,
        candidate: Candidate<'_>,
    ) -> Result<(Request, String), String> {
        let fresh = uuid::Uuid::new_v4().to_string();
        let request = match self.clone() {
            Planned::Goto(mut open) => {
                open.operation.operation_id = Some(fresh.clone());
                Request::Open(open)
            }
            Planned::Perform(mut request, ..) => {
                if let Candidate::Fallback(target) = candidate {
                    request = retarget_script_step(&request, target)?;
                }
                if !matches!(candidate, Candidate::Only) {
                    request.options.missing_target_ms = FALLBACK_WAIT_MS;
                }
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
            ScriptAction::Perform(perform) => {
                let perform = *perform;
                Planned::Perform(
                    perform.request,
                    perform.frame,
                    perform.fallback,
                    perform.row,
                    perform.dialog,
                )
            }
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
    if response.ok {
        return OperationStatus::VerifiedComplete;
    }
    let listed = response
        .error_detail
        .as_ref()
        .and_then(|detail| eoka_protocol::DetailCode::parse(&detail.code));
    match listed.map(eoka_protocol::DetailCode::exit_code) {
        Some(3) => OperationStatus::Running,
        Some(1 | 2) => OperationStatus::NotDispatched,
        _ => OperationStatus::OutcomeUnknown,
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

fn target_missing(response: &Response) -> bool {
    status(response) == OperationStatus::NotDispatched
        && response
            .data
            .as_ref()
            .and_then(|data| data.get("error_code"))
            .and_then(serde_json::Value::as_str)
            == Some("target_unavailable")
}

fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

async fn attempt<D: Driver>(
    driver: &mut D,
    planned: &Planned,
    frame_id: Option<&str>,
    candidate: Candidate<'_>,
    deadline: Instant,
    timeout_ms: u64,
) -> (Response, Option<String>) {
    match planned.request(frame_id, candidate) {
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

async fn attempt_in_row<D: Driver>(
    driver: &mut D,
    planned: &Planned,
    frame_id: Option<&str>,
    deadline: Instant,
    timeout_ms: u64,
) -> (Response, Option<String>) {
    let refused = |code: &str, message: String| {
        let mut response = Response::err_detail(ErrorDetail::new(code, message).retryable(false));
        response.data = Some(json!({"status": OperationStatus::NotDispatched}));
        (response, None)
    };
    let (Ok((Request::ActionPerform(request), operation_id)), Some(target)) =
        (planned.request(frame_id, Candidate::Only), planned.target())
    else {
        return refused("script_invalid", "row needs a step with a target".into());
    };
    let target = framed_target(target, frame_id);
    let wait = Duration::from_millis(planned.missing_target_ms())
        .min(deadline.saturating_duration_since(Instant::now()));
    let found = driver
        .find_in_row(&operation_id, target.clone(), planned.row(), wait)
        .await
        .and_then(|found| pin_script_step(&request, &target, &found));
    match found {
        Ok(request) => (
            tokio::time::timeout_at(deadline, driver.send(Request::ActionPerform(request)))
                .await
                .unwrap_or_else(|_| timed_out(timeout_ms)),
            Some(operation_id),
        ),
        Err(message) => refused("target_unavailable", message),
    }
}

fn framed_target(mut target: LocatorSpec, frame_id: Option<&str>) -> LocatorSpec {
    if let Some(frame_id) = frame_id.filter(|_| target.frame_id.is_some()) {
        target.frame_id = Some(frame_id.into());
    }
    target
}

pub fn pin_script_step(
    request: &ActionPerformArgs,
    target: &LocatorSpec,
    found: &LocatorSpec,
) -> Result<ActionPerformArgs, String> {
    let value = |value: serde_json::Result<serde_json::Value>| value.map_err(|e| e.to_string());
    let mut pinned = value(serde_json::to_value(request))?;
    super::trace::retarget(
        &mut pinned,
        &value(serde_json::to_value(target))?,
        &value(serde_json::to_value(found))?,
    );
    serde_json::from_value(pinned).map_err(|error| error.to_string())
}

fn drift(planned: &Planned, observation: Option<&AgentObservation>) -> Option<String> {
    let target = planned.target()?;
    let tried: Vec<String> = std::iter::once(&target)
        .chain(planned.fallback())
        .map(locator::describe)
        .collect();
    let mut message = match tried.as_slice() {
        [only] => format!(
            "the page changed since recording: {only} matched nothing within {} ms",
            planned.missing_target_ms()
        ),
        _ => format!(
            "the page changed since recording: none of its recorded targets matched within {} ms ({})",
            planned.missing_target_ms(),
            tried.join(", ")
        ),
    };
    if let (Some(observation), LocatorQuery::Role { role, .. }) = (observation, &target.query) {
        let peers: Vec<String> = observation
            .controls
            .iter()
            .filter(|control| control.role == *role)
            .take(5)
            .map(|control| format!("{} {} \"{}\"", control.target, control.role, control.name))
            .collect();
        message.push_str(&match peers.as_slice() {
            [] => format!("; the page has no {role} now"),
            _ => format!("; {role} controls on the page now: {}", peers.join(", ")),
        });
    }
    Some(message)
}

async fn answer<D: Driver>(
    driver: &mut D,
    dialog: &ScriptDialog,
    operation_id: &str,
    deadline: Instant,
    timeout_ms: u64,
) -> Option<Response> {
    let request = match dialog {
        ScriptDialog::Accept => Request::DialogAccept(eoka_protocol::DialogAcceptArgs::default()),
        ScriptDialog::Prompt(text) => Request::DialogAccept(eoka_protocol::DialogAcceptArgs {
            prompt_text: Some(text.clone()),
        }),
        ScriptDialog::Dismiss => Request::DialogDismiss,
    };
    if !driver.send(request).await.ok {
        return None;
    }
    let wait = deadline
        .saturating_duration_since(Instant::now())
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
        .max(1);
    Some(
        tokio::time::timeout_at(
            deadline,
            driver.send(Request::OperationWait(eoka_protocol::OperationWaitArgs {
                id: operation_id.to_owned(),
                timeout_ms: wait,
            })),
        )
        .await
        .unwrap_or_else(|_| timed_out(timeout_ms)),
    )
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
        retargeted: Vec::new(),
    };
    let mut answers = Answers::default();
    for (index, planned) in plan.steps.iter().enumerate() {
        if let Planned::Perform(request, ..) = planned {
            answers.before(&request.action, left(deadline)).await;
        }
        let located = match planned.frame() {
            Some(frame) => Some(locate(driver, frame, planned.deadline(deadline)).await),
            None => None,
        };
        let mut drifted = false;
        let (response, operation_id) = match located {
            Some(Err(missing)) => (*missing, None),
            located => {
                let frame_id = located.and_then(Result::ok);
                let frame_id = frame_id.as_deref();
                answers.begin(driver.page().as_ref(), frame_id).await;
                if !planned.row().is_empty() {
                    attempt_in_row(driver, planned, frame_id, deadline, timeout_ms).await
                } else if planned.fallback().is_empty() {
                    let sent = attempt(
                        driver,
                        planned,
                        frame_id,
                        Candidate::Only,
                        deadline,
                        timeout_ms,
                    )
                    .await;
                    drifted = target_missing(&sent.0);
                    sent
                } else {
                    let budget = Duration::from_millis(planned.missing_target_ms());
                    let started = Instant::now();
                    let candidates: Vec<Candidate> = std::iter::once(Candidate::Recorded)
                        .chain(planned.fallback().iter().map(Candidate::Fallback))
                        .collect();
                    let mut round = candidates.iter().copied().cycle();
                    let mut untried = candidates.len();
                    let mut looked = false;
                    loop {
                        let candidate = round.next().unwrap_or(Candidate::Recorded);
                        let sent =
                            attempt(driver, planned, frame_id, candidate, deadline, timeout_ms)
                                .await;
                        drifted = target_missing(&sent.0);
                        if !drifted {
                            if let Candidate::Fallback(used) = candidate {
                                result.retargeted.push(ScriptRetarget {
                                    step: index + 1,
                                    recorded: planned
                                        .target()
                                        .as_ref()
                                        .map_or_else(String::new, locator::describe),
                                    used: locator::describe(used),
                                });
                            }
                            break sent;
                        }
                        untried = untried.saturating_sub(1);
                        let spent = started.elapsed();
                        if spent >= budget && untried == 0 {
                            break sent;
                        }
                        if !looked {
                            looked = true;
                            let limit = budget.saturating_sub(spent).min(left(deadline));
                            if answers.outstanding(limit).await {
                                untried = candidates.len();
                                round = candidates.iter().copied().cycle();
                            }
                        }
                    }
                }
            }
        };
        let response = match (planned.dialog(), operation_id.as_deref()) {
            (Some(dialog), Some(id)) if dialog_open(&response) => {
                answer(driver, dialog, id, planned.deadline(deadline), timeout_ms)
                    .await
                    .unwrap_or(response)
            }
            _ => response,
        };
        let step_status = status(&response);
        if (step_status == OperationStatus::VerifiedComplete && response.ok)
            || planned.sent(&response, step_status)
        {
            result.completed = index + 1;
            if let Some(tab_id) = destination(&response) {
                answers = Answers::default();
                driver
                    .send(Request::TabSwitch(eoka_protocol::TabIdArgs { tab_id }))
                    .await;
            } else if let Planned::Perform(request, ..) = planned {
                let paused = driver.pauses_after(&request.action);
                answers.sent(request, paused, left(deadline)).await;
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
        let drift = drifted
            .then(|| drift(planned, result.observation.as_ref()))
            .flatten();
        let failed = ScriptFailedStep {
            step: planned.summary(index + 1),
            operation_id,
            status: match step_status {
                OperationStatus::VerifiedComplete => OperationStatus::NotDispatched,
                other => other,
            },
            error: response.error_detail.clone().map(|mut detail| {
                if let Some(drift) = &drift {
                    detail.message.clone_from(drift);
                }
                detail
            }),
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
            drift.unwrap_or_else(|| response
                .error_detail
                .as_ref()
                .map(|detail| detail.message.clone())
                .or(response.error.clone())
                .unwrap_or_else(|| "the step was not verified".into()))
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

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn a_failure_without_a_status_is_unknown_unless_its_code_says_otherwise() {
        let failed = |code: &str| Response::err_detail(ErrorDetail::new(code, "failed"));
        assert_eq!(
            status(&failed("made_up_code")),
            OperationStatus::OutcomeUnknown
        );
        assert_eq!(
            status(&failed("invalid_action")),
            OperationStatus::NotDispatched
        );
        assert_eq!(
            status(&failed("operation_pending")),
            OperationStatus::Running
        );
        assert_eq!(
            status(&Response::ok(json!({}))),
            OperationStatus::VerifiedComplete
        );
    }
}
