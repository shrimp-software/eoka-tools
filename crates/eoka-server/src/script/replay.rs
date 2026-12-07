use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;

use eoka::{Action, ActionOptions};
use eoka_protocol::{
    ActionPerformArgs, ActionSettings, AgentObserveArgs, ErrorDetail, OpenArgs, OperationStatus,
    Request, Response, ScriptFailedStep, ScriptRunResult, ScriptStepSummary,
};
use serde_json::{json, Value};
use tokio::time::Instant;

use super::locator;
use crate::engine::blockers::Remedies;

const TOP_LEVEL: &[&str] = &["name", "params", "target", "actions"];

#[derive(Debug, Clone)]
pub enum Planned {
    Goto(OpenArgs),
    Perform(ActionPerformArgs),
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
        };
        match self {
            Planned::Goto(open) => {
                summary.action = "goto".into();
                summary.url = Some(open.url.clone());
            }
            Planned::Perform(request) => {
                let action = serde_json::to_value(&request.action).unwrap_or_default();
                let (kind, detail) = locator::summary(&action);
                summary.action = kind;
                if action.get("target").is_some() {
                    summary.locator = detail;
                } else {
                    summary.detail = detail;
                }
            }
        }
        summary
    }

    fn request(&self) -> (Request, String) {
        let fresh = uuid::Uuid::new_v4().to_string();
        let request = match self.clone() {
            Planned::Goto(mut open) => {
                open.operation.operation_id = Some(fresh.clone());
                Request::Open(open)
            }
            Planned::Perform(mut request) => {
                request.operation_id = fresh.clone();
                Request::ActionPerform(request)
            }
        };
        (request, fresh)
    }
}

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

fn unsupported(index: usize, kind: &str) -> String {
    format!(
        "actions[{index}] is `{kind}`; script run replays only `goto` and `perform` steps. Run this script with eoka-runner instead."
    )
}

fn step(index: usize, entry: &Value) -> Result<Planned, String> {
    let Some((kind, body)) = entry
        .as_object()
        .filter(|map| map.len() == 1)
        .and_then(|map| map.iter().next())
    else {
        return match entry.as_str() {
            Some(kind) => Err(unsupported(index, kind)),
            None => Err(format!("actions[{index}] must be a map with one key")),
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
            Ok(Planned::Perform(ActionPerformArgs {
                operation_id: String::new(),
                action,
                options,
            }))
        }
        other => Err(unsupported(index, other)),
    }
}

pub fn plan(
    yaml: &str,
    values: &BTreeMap<String, String>,
    remedies: Remedies,
) -> Result<Plan, String> {
    let mut document: Value =
        serde_yaml::from_str(yaml).map_err(|error| format!("Invalid script YAML: {error}"))?;
    let Some(map) = document.as_object() else {
        return Err("A script is a YAML map with name, target and actions".into());
    };
    if let Some(key) = map.keys().find(|key| !TOP_LEVEL.contains(&key.as_str())) {
        return Err(format!(
            "`{key}` is not supported by script run, which replays name, params, target and actions in the current session. Run this script with eoka-runner instead."
        ));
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
        ));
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
        ));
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
        let (request, operation_id) = planned.request();
        let response = tokio::time::timeout_at(deadline, driver.send(request))
            .await
            .unwrap_or_else(|_| timed_out(timeout_ms));
        let step_status = status(&response);
        if step_status == OperationStatus::VerifiedComplete && response.ok {
            result.completed = index + 1;
            continue;
        }
        let observed = driver
            .send(Request::AgentObserve(AgentObserveArgs::default()))
            .await;
        match observed.ok {
            true => {
                result.observation = observed
                    .data
                    .and_then(|data| serde_json::from_value(data).ok())
            }
            false => result.observation_error = observed.error,
        }
        let failed = ScriptFailedStep {
            step: planned.summary(index + 1),
            operation_id: Some(operation_id),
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
        let next = format!(
            "{replayed}. Continue from step {} by hand ({}, then {}); when the task is done, {} records the replayed and new steps together.",
            index + 1,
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
