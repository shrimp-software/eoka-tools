use crate::{
    Destination, ErrorDetail, Expectation, InputMode, OperationRecord, OperationStatus, PageContext,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
#[serde(deny_unknown_fields)]
pub struct AgentObserveArgs {
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Continue from a cursor returned by a previous view")
    )]
    #[serde(default)]
    pub cursor: Option<String>,
    #[cfg_attr(feature = "clap", arg(long, help = "Only controls with this role"))]
    #[serde(default)]
    pub role: Option<String>,
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Only controls whose accessible name contains this text")
    )]
    #[serde(default)]
    pub name: Option<String>,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 40,
            help = "Maximum controls to return, 1 through 200"
        )
    )]
    #[schemars(description = "Maximum labeled controls, 1 through 200. Increase if truncated.")]
    #[serde(default = "control_limit")]
    #[schemars(range(min = 1, max = 200))]
    pub max_controls: usize,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 15000,
            help = "Observation deadline, 50 through 60000 ms"
        )
    )]
    #[serde(default = "observe_timeout")]
    #[schemars(range(min = 50, max = 60000))]
    pub timeout_ms: u64,
}

fn control_limit() -> usize {
    40
}
fn observe_timeout() -> u64 {
    15000
}
fn step_timeout() -> u64 {
    10000
}

impl AgentStepArgs {
    pub fn new(action: AgentAction) -> Self {
        Self {
            destination: Destination::default(),
            operation_id: None,
            action,
            mode: AgentMode::default(),
            expect: None,
            timeout_ms: step_timeout(),
            action_timeout_ms: None,
            max_controls: control_limit(),
        }
    }

    #[must_use]
    pub fn expecting(mut self, expect: Expectation) -> Self {
        self.expect = Some(expect);
        self
    }
}

impl AgentObserveArgs {
    pub fn filtered(&self) -> bool {
        [&self.name, &self.role]
            .into_iter()
            .flatten()
            .any(|filter| !filter.is_empty())
    }
}

impl Default for AgentObserveArgs {
    fn default() -> Self {
        Self {
            cursor: None,
            role: None,
            name: None,
            max_controls: control_limit(),
            timeout_ms: observe_timeout(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    Explore,
    #[default]
    Verify,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AgentAction {
    Click {
        target: String,
        #[schemars(
            description = "Move and press like a person. Already the default in a stealth session; asks for it without stealth."
        )]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        human: bool,
    },
    Fill {
        target: String,
        #[serde(alias = "text")]
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_mode: Option<InputMode>,
    },
    Type {
        target: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_mode: Option<InputMode>,
    },
    Focus {
        target: String,
    },
    Select {
        target: String,
        value: String,
    },
    Hover {
        target: String,
        #[schemars(
            description = "Move like a person. Already the default in a stealth session; asks for it without stealth."
        )]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        human: bool,
    },
    ScrollIntoView {
        target: String,
    },
    PressKey {
        key: String,
    },
    Navigate {
        url: String,
    },
    Back,
    Forward,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentStepArgs {
    #[serde(default)]
    pub destination: Destination,
    #[schemars(
        description = "Optional canonical UUID. SDK/CLI allocate before sending; direct MCP callers should supply one when recovery from a lost response is required. Reuse only with identical action arguments."
    )]
    #[serde(default)]
    pub operation_id: Option<String>,
    pub action: AgentAction,
    #[schemars(
        description = "Explore permits input without a predicted result and reports unverified outcomes honestly. Verify requires explicit expectations for actions without intrinsic completion evidence."
    )]
    #[serde(default)]
    pub mode: AgentMode,
    #[serde(default)]
    pub expect: Option<Expectation>,
    #[serde(default = "step_timeout")]
    #[schemars(range(min = 50, max = 60000))]
    pub timeout_ms: u64,
    #[schemars(
        description = "Action deadline, 1 through 300000 milliseconds. Omitted, the action ends when the response is due, so a missing target fails with its reason instead of returning operation_pending. Set it longer than timeout_ms for slow work; a shorter response wait never cancels or repeats the action."
    )]
    #[serde(default)]
    #[schemars(range(min = 1, max = 300000))]
    pub action_timeout_ms: Option<u64>,
    #[serde(default = "control_limit")]
    #[schemars(range(min = 1, max = 200))]
    pub max_controls: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AgentControl {
    pub target: String,
    pub role: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focused: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub editable: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub readonly: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub invalid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validation_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[schemars(
        description = "Text of the row or card the control sits in, for controls without a name or with a name others share."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AgentTab {
    pub id: String,
    pub url: String,
    pub title: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AgentObservation {
    pub observation_id: String,
    pub tab_id: String,
    pub page: Option<PageContext>,
    pub tabs: Vec<AgentTab>,
    pub controls: Vec<AgentControl>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub total_controls: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(
    description = "What changed on the same document since the previous full observation of this tab. Absent when the document changed or no comparable observation exists; then read observation."
)]
pub struct AgentChanges {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<String>,
    #[schemars(
        description = "Page text that appeared or changed, without the unchanged text around it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<AgentControl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<AgentControl>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_controls: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<AgentTab>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AgentStepResult {
    pub status: OperationStatus,
    pub operation_id: String,
    pub operation: Option<OperationRecord>,
    pub operation_error: Option<ErrorDetail>,
    pub observation: Option<AgentObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Box<AgentChanges>>,
    pub observation_error: Option<String>,
}
