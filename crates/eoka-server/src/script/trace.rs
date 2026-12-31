use std::collections::VecDeque;

use eoka::{Action, ActionOptions, Destination, Expectation};
use eoka_protocol::{
    rebind_script_frame, script_frame_ids, FrameSummary, ScriptDialog, ScriptFrame, ScriptStep,
    ScriptStepKind, ScriptTrace, ScriptTraceStep, SCRIPT_FRAME_MARKER, SCRIPT_MAX_STEPS,
};
use serde_json::{json, Value};

use super::locator::Replayable;
use crate::agent::LATE_OPTION_WAIT;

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
    awaiting: Option<String>,
    answers: std::collections::HashMap<String, ScriptDialog>,
    hastened: std::collections::HashSet<String>,
    placed: std::collections::HashMap<String, Origin>,
    unverified: VecDeque<LeftOut>,
    tab: Option<String>,
    tabs_before: Vec<String>,
    moving_to: Option<String>,
    stranded: VecDeque<usize>,
}

struct LeftOut {
    earlier_steps: usize,
    action: String,
    code: String,
}

fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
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

fn forget_ref_wait(options: &mut Value) {
    if options["missing_target_ms"] == json!(LATE_OPTION_WAIT.as_millis() as u64) {
        if let Some(options) = options.as_object_mut() {
            options.remove("missing_target_ms");
        }
    }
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
    if let ScriptStepKind::Perform { action, dialog, .. } = &mut step.kind {
        if let Some(key) = typed_key(action) {
            if let Some(text) = action[key].as_str() {
                action[key] = json!(format!("<{} characters>", text.chars().count()));
            }
        }
        if let Some(ScriptDialog::Prompt(text)) = dialog {
            *text = format!("<{} characters>", text.chars().count());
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
                Some(_) => {}
                None => map
                    .values()
                    .for_each(|child| flag_unstable(child, reasons)),
            }
        }
        Value::Array(items) => items.iter().for_each(|item| flag_unstable(item, reasons)),
        _ => {}
    }
}

pub(super) fn retarget(value: &mut Value, from: &Value, to: &Value) {
    if from.is_null() {
        return;
    }
    if value == from {
        *value = to.clone();
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|child| retarget(child, from, to)),
        Value::Array(items) => items.iter_mut().for_each(|item| retarget(item, from, to)),
        _ => {}
    }
}

pub fn framed(action: &Action, options: &ActionOptions, origin: Option<&Origin>) -> bool {
    let mut ids = Vec::new();
    script_frame_ids(&serde_json::to_value(action).unwrap_or_default(), &mut ids);
    script_frame_ids(&options_value(options), &mut ids);
    if let Some(target) = origin.and_then(|origin| origin.target.as_ref()) {
        ids.extend(target.locator.frame_id.as_ref().map(ToString::to_string));
    }
    !ids.is_empty()
}

fn address(
    action: &mut Value,
    options: &mut Value,
    fallback: &mut Value,
    frames: &[FrameSummary],
    reasons: &mut Vec<String>,
) -> Option<ScriptFrame> {
    let mut ids = Vec::new();
    script_frame_ids(action, &mut ids);
    script_frame_ids(options, &mut ids);
    if let Some(top) = frames.first() {
        rebind_script_frame(fallback, &top.id, None);
        if ids.contains(&top.id) {
            rebind_script_frame(action, &top.id, None);
            rebind_script_frame(options, &top.id, None);
            ids.retain(|id| *id != top.id);
        }
    }
    let id = match ids.as_slice() {
        [] => return None,
        [id] => id,
        many => {
            reasons.push(format!(
                "the step acts in {} different iframes, and a saved step addresses one",
                many.len()
            ));
            return None;
        }
    };
    let Some(frame) = ScriptFrame::of(id, frames) else {
        reasons.push(match frames.iter().find(|frame| frame.id == *id) {
            Some(frame) => format!(
                "its iframe ({}) has neither a stable URL nor a name to find it by",
                frame.url.chars().take(100).collect::<String>()
            ),
            None => format!("frame {id} was not on the page when the step ran"),
        });
        return None;
    };
    rebind_script_frame(action, id, Some(SCRIPT_FRAME_MARKER));
    rebind_script_frame(options, id, Some(SCRIPT_FRAME_MARKER));
    rebind_script_frame(fallback, id, Some(SCRIPT_FRAME_MARKER));
    Some(frame)
}

pub fn recordable(action: &Action) -> bool {
    !matches!(action, Action::Navigate { headers, .. } if !headers.is_empty())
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
        self.awaiting = None;
        self.answers.clear();
        self.hastened.clear();
        self.placed.clear();
        self.unverified.clear();
        self.tab = None;
        self.moving_to = None;
        self.stranded.clear();
        cleared
    }

    pub fn answered(
        &mut self,
        operation_ids: impl IntoIterator<Item = String>,
        dialog: &ScriptDialog,
    ) {
        for id in operation_ids {
            self.answers.insert(id, dialog.clone());
        }
    }

    pub fn hastened(&mut self, operation_id: &str) {
        self.hastened.insert(operation_id.to_owned());
    }

    pub fn placed(&mut self, operation_id: &str, target: Replayable) {
        self.placed.insert(
            operation_id.to_owned(),
            Origin::new("action").with_target(Some(target)),
        );
    }

    fn as_asked(&self, operation_id: &str, action: &Action) -> Action {
        if self.hastened.contains(operation_id) {
            super::fast::unpaced(action)
        } else {
            action.clone()
        }
    }

    pub fn forget(&mut self, operation_id: &str) {
        self.answers.remove(operation_id);
        self.hastened.remove(operation_id);
        self.placed.remove(operation_id);
    }

    pub fn record(
        &mut self,
        operation_id: &str,
        origin: Option<&Origin>,
        action: &Action,
        options: &ActionOptions,
        frames: &[FrameSummary],
    ) -> bool {
        self.awaiting = None;
        let dialog = self.answers.remove(operation_id);
        let action = self.as_asked(operation_id, action);
        let placed = self.placed.remove(operation_id);
        let origin = placed.as_ref().or(origin);
        self.store(origin, &action, options, frames, false, dialog)
    }

    pub fn record_unverified(
        &mut self,
        operation_id: &str,
        target_id: &str,
        origin: Option<&Origin>,
        action: &Action,
        options: &ActionOptions,
        frames: &[FrameSummary],
    ) -> bool {
        self.awaiting = None;
        let dialog = self.answers.remove(operation_id);
        let action = self.as_asked(operation_id, action);
        let placed = self.placed.remove(operation_id);
        let origin = placed.as_ref().or(origin);
        let stored = self.store(origin, &action, options, frames, true, dialog);
        if stored {
            self.awaiting = Some(target_id.to_owned());
        }
        stored
    }

    pub fn ran_in(&mut self, tab: &str, destination: Option<&str>, tabs_before: Vec<String>) {
        let loads = match self.steps.back().map(|step| &step.kind) {
            Some(ScriptStepKind::Perform { action, .. }) => action["kind"] == "navigate",
            Some(ScriptStepKind::Goto { .. }) | None => true,
        };
        if !loads && self.tab.as_deref().is_some_and(|current| current != tab) {
            self.stranded.push_back(self.dropped + self.steps.len());
        }
        self.tab = Some(destination.unwrap_or(tab).to_owned());
        self.tabs_before = tabs_before;
        self.moving_to = None;
    }

    pub fn switched(&mut self, tab: &str, opened: &[String]) {
        let unverified = self.steps.back().is_some_and(|step| step.unverified);
        let opened_by_last = |id: &String| id == tab && !self.tabs_before.contains(id);
        let moved = unverified && opened.iter().any(opened_by_last);
        self.moving_to = moved.then(|| tab.to_owned());
        self.awaiting.clone_from(&self.moving_to);
    }

    pub fn tab(&self) -> Option<&str> {
        self.tab.as_deref()
    }

    pub fn stranded(&self, from_step: usize) -> Vec<String> {
        self.stranded
            .iter()
            .filter_map(|step| step.checked_sub(self.dropped))
            .filter(|step| *step > from_step.max(1))
            .map(|step| {
                format!("step {step} ran in another tab than the step before it, and no step leads there")
            })
            .collect()
    }

    pub fn leave_out(&mut self, origin: Option<&Origin>, action: &Action, code: &str) {
        if !recordable(action) {
            return;
        }
        let mut action = serde_json::to_value(action).unwrap_or_default();
        if let Some(target) = origin.and_then(|origin| origin.target.as_ref()) {
            action["target"] = serde_json::to_value(&target.locator).unwrap_or_default();
        }
        let (kind, detail) = super::locator::summary(&action);
        if self.unverified.len() >= SCRIPT_MAX_STEPS {
            self.unverified.pop_front();
        }
        self.unverified.push_back(LeftOut {
            earlier_steps: self.dropped + self.steps.len(),
            action: detail.map_or(kind.clone(), |detail| format!("{kind} {detail}")),
            code: code.to_owned(),
        });
    }

    pub fn left_out(&self, from_step: usize) -> Vec<String> {
        self.unverified
            .iter()
            .map(|left_out| (left_out.earlier_steps.saturating_sub(self.dropped), left_out))
            .filter(|(step, _)| from_step <= 1 || *step >= from_step)
            .map(|(step, LeftOut { action, code, .. })| {
                format!(
                    "{action} (after step {step}) was sent but ended in {code}, so it is not in the script. If the task needs it, repeat it in a way that verifies and save again, or add it to the YAML."
                )
            })
            .collect()
    }

    pub fn awaits_url(&self, target_id: &str) -> bool {
        self.awaiting.as_deref() == Some(target_id)
    }

    pub fn arrived(&mut self, url: String) {
        self.infer(&url);
        self.awaiting = None;
        self.url = Some(url);
    }

    fn infer(&mut self, url: &str) {
        if self.awaiting.is_none() || !url.starts_with("http") {
            return;
        }
        let new_tab = self.moving_to.take();
        let Some(ScriptStep {
            page_url: Some(before),
            kind: ScriptStepKind::Perform { options, .. },
            unverified: true,
            ..
        }) = self.steps.back_mut()
        else {
            return;
        };
        let reached = without_query(url);
        if new_tab.is_none() && reached == without_query(before) {
            return;
        }
        options["expect"] = serde_json::to_value(Expectation::Url {
            value: reached.to_owned(),
            matching: eoka::TextMatch::Contains,
        })
        .unwrap_or_default();
        if new_tab.is_some() {
            options["destination"] = json!(Destination::NewTab);
            self.tab = new_tab;
        }
        self.awaiting = None;
    }

    fn store(
        &mut self,
        origin: Option<&Origin>,
        action: &Action,
        options: &ActionOptions,
        frames: &[FrameSummary],
        unverified: bool,
        dialog: Option<ScriptDialog>,
    ) -> bool {
        if !recordable(action) {
            return false;
        }
        let command = origin.map_or_else(
            || action.kind().as_str().to_owned(),
            |origin| origin.command.clone(),
        );
        let kind = match action {
            Action::Navigate {
                url,
                referrer: None,
                ..
            } if options.expect.is_none() => ScriptStepKind::Goto { url: url.clone() },
            _ => {
                let mut reasons = Vec::new();
                let mut action = serde_json::to_value(action).unwrap_or_default();
                let mut fallback = Value::Array(Vec::new());
                let mut row = Vec::new();
                let mut options = options_value(options);
                if let Some(target) = origin.and_then(|origin| origin.target.as_ref()) {
                    let replayable = serde_json::to_value(&target.locator).unwrap_or_default();
                    retarget(&mut options, &action["target"], &replayable);
                    if action["kind"] == "select" {
                        forget_ref_wait(&mut options);
                    }
                    action["target"] = replayable;
                    reasons.extend(target.unstable.clone());
                    row.clone_from(&target.row);
                    fallback = serde_json::to_value(&target.fallback).unwrap_or(fallback);
                }
                let frame = address(
                    &mut action,
                    &mut options,
                    &mut fallback,
                    frames,
                    &mut reasons,
                );
                let fallback = match fallback {
                    Value::Array(fallback) if reasons.is_empty() => fallback,
                    _ => Vec::new(),
                };
                flag_unstable(&action, &mut reasons);
                flag_unstable(&options, &mut reasons);
                self.push(ScriptStep {
                    command,
                    page_url: self.url.clone(),
                    kind: ScriptStepKind::Perform {
                        action,
                        options,
                        frame,
                        fallback,
                        row,
                        dialog,
                    },
                    unstable: (!reasons.is_empty()).then(|| reasons.join("; ")),
                    unverified,
                });
                return true;
            }
        };
        self.push(ScriptStep {
            command,
            page_url: self.url.clone(),
            kind,
            unstable: None,
            unverified: false,
        });
        true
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
        self.infer(&url);
        self.url = Some(url);
    }

    pub fn visited(&mut self, url: String) {
        self.url = Some(url);
    }
}
