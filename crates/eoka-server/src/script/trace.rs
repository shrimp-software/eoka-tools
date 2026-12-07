use std::collections::VecDeque;

use eoka::{Action, ActionOptions};
use eoka_protocol::{ScriptStep, ScriptStepKind, ScriptTrace, ScriptTraceStep, SCRIPT_MAX_STEPS};
use serde_json::{json, Value};

use super::locator::{self, Replayable};

#[derive(Debug, Clone)]
pub struct Origin {
    pub command: String,
    pub target: Option<Replayable>,
}

impl Origin {
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            target: None,
        }
    }

    pub fn with_target(mut self, target: Option<Replayable>) -> Self {
        self.target = target;
        self
    }
}

#[derive(Default)]
pub struct Recorder {
    steps: VecDeque<ScriptStep>,
    dropped: usize,
    url: Option<String>,
}

pub fn is_absolute(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn options_value(options: &ActionOptions) -> Value {
    let mut value = serde_json::to_value(options).unwrap_or_default();
    let defaults = serde_json::to_value(ActionOptions::default()).unwrap_or_default();
    if let Value::Object(map) = &mut value {
        map.retain(|key, field| !field.is_null() && defaults.get(key) != Some(field));
    }
    value
}

pub fn typed_key(action: &Value) -> Option<&'static str> {
    match action["kind"].as_str()? {
        "fill" => Some("value"),
        "type" | "insert_text" => Some("text"),
        _ => None,
    }
}

pub fn redacted(step: &ScriptStep) -> ScriptStep {
    let mut step = step.clone();
    if let ScriptStepKind::Perform { action, .. } = &mut step.kind {
        if let Some(key) = typed_key(action) {
            if let Some(text) = action[key].as_str() {
                action[key] = json!(format!("<{} characters>", text.chars().count()));
            }
        }
    }
    step
}

fn flag_unstable(value: &Value, reasons: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            match map
                .get("query")
                .and_then(|query| query.get("kind"))
                .and_then(Value::as_str)
            {
                Some("backend_node") => reasons.push(format!(
                    "backend node {} has no replayable locator; act on it through a view target or a role:, label:, placeholder: or css: locator",
                    map["query"]["id"]
                )),
                Some("node") => reasons.push("a DOM node id cannot be replayed".into()),
                Some(_) => {
                    if map.get("frame_id").is_some_and(|frame| !frame.is_null()) {
                        reasons.push(format!(
                            "{} names a frame id, which changes between page loads",
                            locator::describe_value(value)
                        ));
                    }
                }
                None => map
                    .values()
                    .for_each(|child| flag_unstable(child, reasons)),
            }
        }
        Value::Array(items) => items.iter().for_each(|item| flag_unstable(item, reasons)),
        _ => {}
    }
}

pub fn recordable(action: &Action) -> bool {
    !matches!(action, Action::NavigateWithHeaders { .. })
}

impl Recorder {
    pub fn trace(&self) -> ScriptTrace {
        ScriptTrace {
            steps: self
                .steps
                .iter()
                .enumerate()
                .map(|(index, step)| ScriptTraceStep {
                    index: index + 1,
                    step: redacted(step),
                })
                .collect(),
            dropped: self.dropped,
        }
    }

    pub fn steps(&self) -> Vec<ScriptStep> {
        self.steps.iter().cloned().collect()
    }

    pub fn clear(&mut self) -> usize {
        let cleared = self.steps.len();
        self.steps.clear();
        self.dropped = 0;
        cleared
    }

    pub fn record(&mut self, origin: Option<&Origin>, action: &Action, options: &ActionOptions) {
        if !recordable(action) {
            return;
        }
        let command =
            origin.map_or_else(|| action.kind().to_owned(), |origin| origin.command.clone());
        let kind = match action {
            Action::Navigate {
                url,
                referrer: None,
            } if options.expect.is_none() => ScriptStepKind::Goto { url: url.clone() },
            _ => {
                let mut reasons = Vec::new();
                let mut action = serde_json::to_value(action).unwrap_or_default();
                if let Some(target) = origin.and_then(|origin| origin.target.as_ref()) {
                    action["target"] = serde_json::to_value(&target.locator).unwrap_or_default();
                    reasons.extend(target.unstable.clone());
                }
                let options = options_value(options);
                flag_unstable(&action, &mut reasons);
                flag_unstable(&options, &mut reasons);
                return self.push(ScriptStep {
                    command,
                    page_url: self.url.clone(),
                    kind: ScriptStepKind::Perform { action, options },
                    unstable: (!reasons.is_empty()).then(|| reasons.join("; ")),
                });
            }
        };
        self.push(ScriptStep {
            command,
            page_url: self.url.clone(),
            kind,
            unstable: None,
        });
    }

    fn push(&mut self, step: ScriptStep) {
        if self.steps.len() >= SCRIPT_MAX_STEPS {
            self.steps.pop_front();
            self.dropped += 1;
        }
        self.steps.push_back(step);
    }

    pub fn landed(&mut self, url: String) {
        if let Some(ScriptStep {
            kind: ScriptStepKind::Goto { url: requested },
            ..
        }) = self.steps.back_mut()
        {
            if !is_absolute(requested) {
                *requested = url.clone();
            }
        }
        self.url = Some(url);
    }

    pub fn visited(&mut self, url: String) {
        self.url = Some(url);
    }
}
