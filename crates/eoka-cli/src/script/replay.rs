use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;

use eoka::{Action, ActionOptions};
use eoka_protocol::{
    ActionPerformArgs, ActionSettings, AgentObserveArgs, OpenArgs, Request, Response,
};
use serde_json::{json, Value};

use super::locator;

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

#[derive(Debug)]
pub struct Report {
    pub ok: bool,
    pub exit_code: i32,
    pub data: Value,
    pub error: Option<eoka_protocol::ErrorDetail>,
}

impl Planned {
    pub fn summary(&self) -> Value {
        match self {
            Planned::Goto(open) => json!({"action": "goto", "url": open.url}),
            Planned::Perform(request) => {
                let action = serde_json::to_value(&request.action).unwrap_or_default();
                let (kind, detail) = locator::summary(&action);
                let mut summary = json!({"action": kind});
                if let Some(detail) = detail {
                    let key = if action.get("target").is_some() {
                        "locator"
                    } else {
                        "detail"
                    };
                    summary[key] = Value::String(detail);
                }
                summary
            }
        }
    }

    fn request(&self) -> Request {
        let fresh = uuid::Uuid::new_v4().to_string();
        match self.clone() {
            Planned::Goto(mut open) => {
                open.operation.operation_id = Some(fresh);
                Request::Open(open)
            }
            Planned::Perform(mut request) => {
                request.operation_id = fresh;
                Request::ActionPerform(request)
            }
        }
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
        "actions[{index}] is `{kind}`; `eoka script run` replays only `goto` and `perform` steps. Run this script with eoka-runner instead."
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

pub fn plan(yaml: &str, raw_params: &[String]) -> Result<Plan, String> {
    let mut document: Value =
        serde_yaml::from_str(yaml).map_err(|error| format!("Invalid script YAML: {error}"))?;
    let Some(map) = document.as_object() else {
        return Err("A script is a YAML map with name, target and actions".into());
    };
    if let Some(key) = map.keys().find(|key| !TOP_LEVEL.contains(&key.as_str())) {
        return Err(format!(
            "`{key}` is not supported by `eoka script run`, which replays name, params, target and actions in the current session. Run this script with eoka-runner instead."
        ));
    }
    let values = parse_params(raw_params)?;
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
            "Missing required params: {}. Pass each with --param NAME=VALUE.",
            missing
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(map) = document.as_object_mut() {
        map.remove("params");
    }
    substitute_all(&mut document, &values, &defaults);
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

fn verified(response: &Response) -> bool {
    response.exit_code() == 0
        && response
            .data
            .as_ref()
            .and_then(|data| data.get("status"))
            .and_then(Value::as_str)
            == Some("verified_complete")
}

fn numbered(steps: &[Planned], from: usize) -> Vec<Value> {
    steps
        .iter()
        .enumerate()
        .skip(from)
        .map(|(index, step)| {
            let mut summary = step.summary();
            summary["index"] = json!(index + 1);
            summary
        })
        .collect()
}

pub async fn replay<F, Fut>(plan: &Plan, script: &str, session: &str, mut send: F) -> Report
where
    F: FnMut(Request) -> Fut,
    Fut: Future<Output = Response>,
{
    let total = plan.steps.len();
    for (index, step) in plan.steps.iter().enumerate() {
        let request = step.request();
        let operation_id = match &request {
            Request::Open(open) => open.operation.operation_id.clone(),
            Request::ActionPerform(perform) => Some(perform.operation_id.clone()),
            _ => None,
        };
        let response = send(request).await;
        if verified(&response) {
            continue;
        }
        let observed = send(Request::AgentObserve(AgentObserveArgs::default())).await;
        let (observation, observation_error) = match observed.ok {
            true => (observed.data, None),
            false => (None, observed.error),
        };
        let mut failed = step.summary();
        failed["index"] = json!(index + 1);
        failed["operation_id"] = json!(operation_id);
        failed["status"] = response
            .data
            .as_ref()
            .and_then(|data| data.get("status"))
            .cloned()
            .unwrap_or(Value::Null);
        failed["error"] = json!(response.error_detail);
        failed["result"] = response.data.clone().unwrap_or(Value::Null);
        let replayed = match index {
            0 => "No step was replayed".to_owned(),
            1 => "Step 1 replayed".to_owned(),
            _ => format!("Steps 1-{index} replayed"),
        };
        let next = format!(
            "{replayed}. Continue from step {} by hand (`view`, then `step`); when the task is done, `eoka --session {session} script save {script}` records the replayed and new steps together.",
            index + 1
        );
        let message = format!(
            "Step {} of {total} ({}) failed: {}",
            index + 1,
            failed["action"].as_str().unwrap_or("action"),
            response
                .error_detail
                .as_ref()
                .map(|detail| detail.message.clone())
                .or(response.error.clone())
                .unwrap_or_else(|| "the step was not verified".into())
        );
        return Report {
            ok: false,
            exit_code: match response.exit_code() {
                0 => 1,
                code => code,
            },
            data: json!({
                "script": script,
                "name": plan.name,
                "total": total,
                "completed": index,
                "failed_step": failed,
                "remaining": numbered(&plan.steps, index + 1),
                "observation": observation,
                "observation_error": observation_error,
                "next": next,
            }),
            error: Some(
                eoka_protocol::ErrorDetail::new("script_step_failed", message)
                    .retryable(false)
                    .hint(next),
            ),
        };
    }
    Report {
        ok: true,
        exit_code: 0,
        data: json!({
            "script": script,
            "name": plan.name,
            "total": total,
            "completed": total,
            "steps": numbered(&plan.steps, 0),
        }),
        error: None,
    }
}
