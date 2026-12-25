pub use eoka::{
    Action, ActionOptions, ActionOutcome, ActionReceipt, Destination, DispatchState, Expectation,
    InputMode, LocatorQuery, LocatorSpec, TextMatch,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ActionPerformArgs {
    pub operation_id: String,
    pub action: Action,
    #[serde(default)]
    pub options: ActionOptions,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(
        description = "Dispatch without an expectation: success then means the input was sent (outcome_unknown), not that it worked. Scripts set it on steps that were recorded without one."
    )]
    pub exploratory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct OperationIdArgs {
    #[cfg_attr(feature = "clap", arg(help = crate::args::OPERATION_ID_HELP))]
    #[serde(alias = "operation_id")]
    #[schemars(description = "Operation ID: the id field of the action's result.")]
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct OperationWaitArgs {
    #[cfg_attr(feature = "clap", arg(help = crate::args::OPERATION_ID_HELP))]
    #[serde(alias = "operation_id")]
    #[schemars(description = "Operation ID: the id field of the action's result.")]
    pub id: String,
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            default_value_t = 30000,
            help = "How long to wait; the operation keeps running after it"
        )
    )]
    #[serde(default = "wait_timeout")]
    #[schemars(range(max = 86400000))]
    pub timeout_ms: u64,
}
fn wait_timeout() -> u64 {
    30_000
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
pub struct OperationListArgs {
    #[cfg_attr(feature = "clap", arg(skip))]
    #[serde(default)]
    pub before_ms: Option<u64>,
    #[cfg_attr(
        feature = "clap",
        arg(long, help = "Maximum records to return [default: 100]")
    )]
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationState {
    Running,
    Finished,
    Interrupted,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct OperationRecord {
    pub id: String,
    pub runtime_id: String,
    pub target_id: String,
    pub action: String,
    pub state: OperationState,
    pub outcome: ActionOutcome,
    pub dispatch_intent: bool,
    pub preparation_intent: bool,
    pub started_at_ms: u64,
    pub finished_at_ms: Option<u64>,
    pub receipt: Option<ActionReceipt>,
    pub error_code: Option<String>,
    #[serde(default)]
    pub error: Option<crate::ErrorDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ActionResult {
    #[serde(flatten)]
    pub record: OperationRecord,
    pub status: OperationStatus,
}

impl From<OperationRecord> for ActionResult {
    fn from(record: OperationRecord) -> Self {
        Self {
            status: record.status(),
            record,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Running,
    VerifiedComplete,
    NotDispatched,
    OutcomeUnknown,
}

impl OperationStatus {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::VerifiedComplete => 0,
            Self::NotDispatched => 1,
            Self::Running => 3,
            Self::OutcomeUnknown => 4,
        }
    }
}

impl OperationRecord {
    pub fn status(&self) -> OperationStatus {
        if matches!(self.state, OperationState::Running) {
            return OperationStatus::Running;
        }
        match self.outcome {
            ActionOutcome::VerifiedComplete if self.error_code.is_none() => {
                OperationStatus::VerifiedComplete
            }
            ActionOutcome::NotDispatched => OperationStatus::NotDispatched,
            _ => OperationStatus::OutcomeUnknown,
        }
    }

    pub fn error_detail(&self) -> Option<crate::ErrorDetail> {
        self.error.clone().or_else(|| {
            self.error_code.as_ref().map(|code| {
                crate::ErrorDetail::new(code, "Historical operation detail unavailable")
            })
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ActionSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Optional UUID. Generated when omitted and returned as id. Send your own to retry safely after a lost response."
    )]
    pub operation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "A condition that is false now and true after the action, for example {\"kind\":\"url\",\"value\":\"/submit\",\"contains\":true}. A wrong guess fails after the action has already run."
    )]
    pub expect: Option<Expectation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ActionCommandArgs {
    pub operation_id: String,
    pub command: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct ActionBatchArgs {
    pub actions: Vec<ActionPerformArgs>,
}
