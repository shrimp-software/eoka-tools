use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AgentObservation, ErrorDetail, FrameSummary, OperationStatus};

pub const SCRIPT_MAX_STEPS: usize = 500;
pub const SCRIPT_FRAME_MARKER: &str = "@frame";
pub const SCRIPT_RUN_MAX_TIMEOUT_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptSaveArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Script name written to the YAML. Defaults to \"Recorded flow\".")]
    pub name: Option<String>,
    #[serde(default = "first_step")]
    #[schemars(
        range(min = 1),
        description = "First recorded step to save, numbered as script_show lists them. Defaults to 1."
    )]
    pub from_step: usize,
    #[serde(default)]
    #[schemars(
        description = "Write filled and typed text literally, passwords included. Off by default: each typed value becomes a required ${param} and never appears in the YAML."
    )]
    pub inline_values: bool,
    #[serde(default)]
    #[schemars(
        description = "Save steps whose target has no replayable locator. Off by default: such steps are refused with the reason, so act on them again with a role:, label:, placeholder: or css: target first."
    )]
    pub allow_unstable: bool,
    #[serde(default)]
    #[schemars(
        description = "Also keep the script in this machine's script library under name, replacing a kept script of the same name. script_run then runs it by name, and opening a page on its site lists it. Needs name."
    )]
    pub keep: bool,
}

impl Default for ScriptSaveArgs {
    fn default() -> Self {
        Self {
            name: None,
            from_step: first_step(),
            inline_values: false,
            allow_unstable: false,
            keep: false,
        }
    }
}

fn first_step() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptRunArgs {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(
        description = "Script YAML text, as script_save returned it, or any eoka-runner YAML. Give yaml or name."
    )]
    pub yaml: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Name of a script kept with script_save keep, as script_list shows it. Give yaml or name."
    )]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Values for the script's ${name} params, for example {\"email\":\"ada@example.com\",\"password\":\"...\"}. Every required param needs a value."
    )]
    pub params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(
        description = "Machine-speed clicks and typing for the steps that name no pace, instead of a person's pace, with a 0.5 s pause after each typed field so the page can react. Stealth stays on, but bot-protected sites can refuse input this fast. Off by default."
    )]
    pub fast: bool,
    #[serde(default = "run_timeout")]
    #[schemars(
        range(min = 1, max = 3600000),
        description = "Deadline for the whole replay in milliseconds. Defaults to 300000. Each step also keeps its own recorded timeout."
    )]
    pub timeout_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Absolute directory that relative `include` paths in eoka-runner YAML resolve against. Defaults to the server's working directory."
    )]
    pub base_dir: Option<String>,
}

fn run_timeout() -> u64 {
    300_000
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptStep {
    #[schemars(
        description = "Command that performed the step, such as open, click, step or perform."
    )]
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Page URL before the step, when known.")]
    pub page_url: Option<String>,
    #[serde(flatten)]
    pub kind: ScriptStepKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Why the step has no replayable locator; script_save refuses it unless allow_unstable is set."
    )]
    pub unstable: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(
        description = "The step ran without an expectation. script_save checks the URL it led to, or saves it as exploratory (sent without verification) when the URL did not change."
    )]
    pub unverified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum ScriptStepKind {
    Goto {
        url: String,
    },
    Perform {
        action: serde_json::Value,
        #[serde(default)]
        options: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<ScriptFrame>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fallback: Vec<serde_json::Value>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(
            description = "Text of the row the target sits in; replay acts only in the row that holds every entry."
        )]
        row: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dialog: Option<ScriptDialog>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(from = "DialogAnswer", into = "DialogAnswer")]
#[schemars(
    with = "DialogAnswer",
    description = "How to answer the JavaScript dialog (alert, confirm, prompt, leave-page) the step opens: accept, dismiss, or {prompt: text} to type text into a prompt and accept it."
)]
pub enum ScriptDialog {
    Accept,
    Dismiss,
    Prompt(String),
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum DialogButton {
    Accept,
    Dismiss,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
enum DialogAnswer {
    Button(DialogButton),
    Prompt { prompt: String },
}

impl From<DialogAnswer> for ScriptDialog {
    fn from(answer: DialogAnswer) -> Self {
        match answer {
            DialogAnswer::Button(DialogButton::Accept) => Self::Accept,
            DialogAnswer::Button(DialogButton::Dismiss) => Self::Dismiss,
            DialogAnswer::Prompt { prompt } => Self::Prompt(prompt),
        }
    }
}

impl From<ScriptDialog> for DialogAnswer {
    fn from(dialog: ScriptDialog) -> Self {
        match dialog {
            ScriptDialog::Accept => Self::Button(DialogButton::Accept),
            ScriptDialog::Dismiss => Self::Button(DialogButton::Dismiss),
            ScriptDialog::Prompt(prompt) => Self::Prompt { prompt },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "Stable address of the iframe a step acts in. Locators in the step that name frame_id \"@frame\" run in the first frame, in page order, whose URL without query or fragment equals url and whose name equals name; index picks a later match."
)]
pub struct ScriptFrame {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Frame URL without query or fragment, matched exactly.")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "The iframe's name attribute, matched exactly.")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Zero-based position among the frames that match url and name.")]
    pub index: Option<usize>,
}

#[expect(
    clippy::string_slice,
    reason = "the index comes from find on an ASCII delimiter"
)]
pub fn frame_url(url: &str) -> Option<String> {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let stable = &url[..end];
    let scheme = stable
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("http" | "https" | "file") => Some(stable.to_owned()),
        Some("about") if stable != "about:blank" => Some(stable.to_owned()),
        _ => None,
    }
}

impl ScriptFrame {
    pub fn of(frame_id: &str, frames: &[FrameSummary]) -> Option<Self> {
        let children = frames.get(1..).unwrap_or_default();
        let frame = children.iter().find(|frame| frame.id == frame_id)?;
        let name = frame.name.clone().filter(|name| !name.is_empty());
        let mut address = Self {
            url: frame_url(&frame.url),
            name: None,
            index: None,
        };
        if address.url.is_none() {
            address.name = Some(name.clone()?);
        } else if address.matching(children).len() > 1 {
            let named = Self {
                name: name.clone(),
                ..address.clone()
            };
            if name.is_some() && named.matching(children).len() == 1 {
                address = named;
            }
        }
        let matching = address.matching(children);
        if matching.len() > 1 {
            address.index = matching.iter().position(|peer| peer.id == frame_id);
        }
        Some(address)
    }

    fn matches(&self, frame: &FrameSummary) -> bool {
        self.url
            .as_ref()
            .is_none_or(|url| frame_url(&frame.url).as_ref() == Some(url))
            && self
                .name
                .as_ref()
                .is_none_or(|name| frame.name.as_ref() == Some(name))
    }

    fn matching<'a>(&self, frames: &'a [FrameSummary]) -> Vec<&'a FrameSummary> {
        frames.iter().filter(|frame| self.matches(frame)).collect()
    }

    pub fn find<'a>(&self, frames: &'a [FrameSummary]) -> Option<&'a FrameSummary> {
        if self.url.is_none() && self.name.is_none() {
            return None;
        }
        self.matching(frames.get(1..).unwrap_or_default())
            .get(self.index.unwrap_or(0))
            .copied()
    }

    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(url) = &self.url {
            parts.push(format!("url {url}"));
        }
        if let Some(name) = &self.name {
            parts.push(format!("name {name:?}"));
        }
        if let Some(index) = self.index {
            parts.push(format!("match {}", index + 1));
        }
        format!("iframe ({})", parts.join(", "))
    }
}

pub fn script_frame_ids(value: &serde_json::Value, ids: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if map.contains_key("query") {
                if let Some(id) = map.get("frame_id").and_then(serde_json::Value::as_str) {
                    if !ids.iter().any(|seen| seen == id) {
                        ids.push(id.to_owned());
                    }
                }
            }
            for child in map.values() {
                script_frame_ids(child, ids);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                script_frame_ids(item, ids);
            }
        }
        _ => {}
    }
}

pub fn rebind_script_frame(value: &mut serde_json::Value, from: &str, to: Option<&str>) {
    match value {
        serde_json::Value::Object(map) => {
            if map.contains_key("query") {
                if let Some(frame) = map.get_mut("frame_id") {
                    if frame.as_str() == Some(from) {
                        *frame = to.map_or(serde_json::Value::Null, |to| {
                            serde_json::Value::String(to.to_owned())
                        });
                    }
                }
            }
            map.values_mut()
                .for_each(|child| rebind_script_frame(child, from, to));
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .for_each(|item| rebind_script_frame(item, from, to)),
        _ => {}
    }
}

pub fn check_script_frame(
    request: &crate::ActionPerformArgs,
    frame: Option<&ScriptFrame>,
) -> Result<(), String> {
    let mut ids = Vec::new();
    script_frame_ids(&serde_json::to_value(request).unwrap_or_default(), &mut ids);
    let marked = ids.iter().any(|id| id == SCRIPT_FRAME_MARKER);
    match frame {
        Some(frame) if frame.url.is_none() && frame.name.is_none() => {
            Err("frame needs a url or a name".into())
        }
        Some(_) if !marked => Err(format!(
            "frame is set, but no locator names frame_id: \"{SCRIPT_FRAME_MARKER}\"; add it to each target inside the iframe"
        )),
        None if marked => Err(format!(
            "a locator names frame_id: \"{SCRIPT_FRAME_MARKER}\", but the step has no frame address; add frame: {{ url: <iframe URL> }}"
        )),
        _ => Ok(()),
    }
}

pub fn bind_script_frame(
    request: crate::ActionPerformArgs,
    frame_id: &str,
) -> Result<crate::ActionPerformArgs, String> {
    let mut value = serde_json::to_value(&request).map_err(|error| error.to_string())?;
    rebind_script_frame(&mut value, SCRIPT_FRAME_MARKER, Some(frame_id));
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub fn retarget_script_step(
    request: &crate::ActionPerformArgs,
    target: &crate::LocatorSpec,
) -> Result<crate::ActionPerformArgs, String> {
    let mut value = serde_json::to_value(request).map_err(|error| error.to_string())?;
    let action = value
        .get_mut("action")
        .and_then(serde_json::Value::as_object_mut)
        .filter(|action| action.contains_key("target"))
        .ok_or("the step's action has no target to replace")?;
    action.insert(
        "target".into(),
        serde_json::to_value(target).map_err(|error| error.to_string())?,
    );
    serde_json::from_value(value).map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptTraceStep {
    #[schemars(description = "Step number, as script_save from_step counts it.")]
    pub index: usize,
    #[serde(flatten)]
    pub step: ScriptStep,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScriptTrace {
    #[schemars(
        description = "Recorded steps, oldest first. Filled and typed text is shown as a character count."
    )]
    pub steps: Vec<ScriptTraceStep>,
    #[schemars(description = "Older steps dropped because the session keeps at most 500.")]
    pub dropped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptClearResult {
    pub cleared: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptSaveResult {
    #[schemars(
        description = "eoka-runner YAML. Pass it to script_run, or store it; it holds no typed values unless inline_values was set."
    )]
    pub yaml: String,
    pub name: String,
    #[schemars(description = "URL the script starts at.")]
    pub url: String,
    #[schemars(description = "Steps in the script, the starting navigation included.")]
    pub steps: usize,
    #[schemars(description = "Required params script_run needs values for.")]
    pub params: Vec<String>,
    #[schemars(
        description = "Unstable steps saved because allow_unstable was set, steps recorded without an expectation whose saved expectation was inferred, steps that pick their target by position, and actions left out because they were sent but did not verify."
    )]
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Library name the script was kept under, when keep was set.")]
    pub kept: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScriptListArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Only scripts that start on this URL's site (same host, ignoring www. and the port)."
    )]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KeptScript {
    #[schemars(description = "Library name; pass it to script_run as name.")]
    pub name: String,
    #[schemars(description = "The name the script was saved with.")]
    pub title: String,
    #[schemars(description = "URL the script starts at.")]
    pub url: String,
    #[schemars(description = "Steps in the script, the starting navigation included.")]
    pub steps: usize,
    #[schemars(description = "Params script_run needs values for.")]
    pub params: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScriptList {
    #[schemars(description = "Kept scripts, by name.")]
    pub scripts: Vec<KeptScript>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptStepSummary {
    pub index: usize,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "The iframe the step acts in, as its saved address describes it.")]
    pub frame: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptFailedStep {
    #[serde(flatten)]
    pub step: ScriptStepSummary,
    pub operation_id: Option<String>,
    pub status: OperationStatus,
    pub error: Option<ErrorDetail>,
    #[schemars(description = "The step's own reply data, such as its operation record.")]
    pub result: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptRunResult {
    #[schemars(
        description = "verified_complete when every step was verified; otherwise the failed step's status."
    )]
    pub status: OperationStatus,
    pub name: String,
    pub total: usize,
    #[schemars(description = "Steps replayed and verified before the run stopped.")]
    pub completed: usize,
    pub steps: Vec<ScriptStepSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "The first step that was not verified. Do not repeat it blindly: read observation first."
    )]
    pub failed_step: Option<ScriptFailedStep>,
    #[schemars(description = "Steps after the failed one, not run.")]
    pub remaining: Vec<ScriptStepSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Fresh page observation where the run ended: after a failure, with targets to continue by hand; after a complete run on agent surfaces (MCP, CLI --agent)."
    )]
    pub observation: Option<AgentObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "What to do next after a failure.")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Steps whose recorded target matched nothing and that ran on one of their fallback targets instead. The page changed since recording: update the script."
    )]
    pub retargeted: Vec<ScriptRetarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptRetarget {
    #[schemars(description = "Step number, counting the starting navigation as 1.")]
    pub step: usize,
    #[schemars(description = "The step's recorded target, which matched nothing.")]
    pub recorded: String,
    #[schemars(description = "The fallback target the step ran on.")]
    pub used: String,
}
