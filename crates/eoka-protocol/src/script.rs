use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AgentObservation, ErrorDetail, OperationStatus};

pub const SCRIPT_MAX_STEPS: usize = 500;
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
}

impl Default for ScriptSaveArgs {
    fn default() -> Self {
        Self {
            name: None,
            from_step: first_step(),
            inline_values: false,
            allow_unstable: false,
        }
    }
}

fn first_step() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScriptRunArgs {
    #[schemars(description = "Script YAML text, as script_save returned it.")]
    pub yaml: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Values for the script's ${name} params, for example {\"email\":\"ada@example.com\",\"password\":\"...\"}. Every required param needs a value."
    )]
    pub params: BTreeMap<String, String>,
    #[serde(default = "run_timeout")]
    #[schemars(
        range(min = 1, max = 3600000),
        description = "Deadline for the whole replay in milliseconds. Defaults to 300000. Each step also keeps its own recorded timeout."
    )]
    pub timeout_ms: u64,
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
    },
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
    #[schemars(description = "Unstable steps saved because allow_unstable was set.")]
    pub warnings: Vec<String>,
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
        description = "Fresh page observation taken after the failure, with targets to continue by hand."
    )]
    pub observation: Option<AgentObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "What to do next after a failure.")]
    pub next: Option<String>,
}
