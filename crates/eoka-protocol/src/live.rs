use serde::{Deserialize, Serialize};

pub const HANDOFF_WAIT_DEFAULT_MS: u64 = 30_000;
pub const HANDOFF_WAIT_MAX_MS: u64 = 600_000;
pub const HANDOFF_REASON_MAX_CHARS: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
#[serde(default, deny_unknown_fields)]
pub struct LiveStartArgs {
    #[cfg_attr(
        feature = "clap",
        arg(
            long,
            num_args = 0..=1,
            default_missing_value = "true",
            help = "Let viewers use the mouse and keyboard (--control=false: watch only); omitted keeps a running view's setting"
        )
    )]
    #[schemars(
        description = "Let viewers control the page with mouse and keyboard (true) or only watch (false). Omit it to keep a running view's setting; a new view starts watch only. A handoff gives control until the person hands back."
    )]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
#[serde(deny_unknown_fields)]
pub struct HandoffArgs {
    #[cfg_attr(
        feature = "clap",
        arg(help = "What the person should do, shown in the live view")
    )]
    #[schemars(
        description = "What the person should do, shown at the top of the live view, such as \"Enter the SMS code\". At most 500 characters.",
        length(min = 1, max = 500)
    )]
    pub reason: String,
}

impl HandoffArgs {
    pub fn validate(&self) -> Result<(), String> {
        let chars = self.reason.trim().chars().count();
        if chars == 0 {
            return Err("reason must not be empty".to_owned());
        }
        if chars > HANDOFF_REASON_MAX_CHARS {
            return Err(format!(
                "reason must be at most {HANDOFF_REASON_MAX_CHARS} characters"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[cfg_attr(feature = "clap", derive(clap::Args))]
#[serde(default, deny_unknown_fields)]
pub struct HandoffWaitArgs {
    #[cfg_attr(feature = "clap", arg(long, default_value_t = HANDOFF_WAIT_DEFAULT_MS, value_parser = clap::value_parser!(u64).range(1..=HANDOFF_WAIT_MAX_MS), help = "How long to wait, at most 600000 ms"))]
    #[schemars(
        description = "How long to wait for the person to hand back, 1 to 600000 ms. A timeout is not an error: the handoff stays open and its state stays with_human.",
        range(min = 1, max = 600_000)
    )]
    pub timeout_ms: u64,
}

impl Default for HandoffWaitArgs {
    fn default() -> Self {
        Self {
            timeout_ms: HANDOFF_WAIT_DEFAULT_MS,
        }
    }
}

impl HandoffWaitArgs {
    pub fn validate(&self) -> Result<(), String> {
        if (1..=HANDOFF_WAIT_MAX_MS).contains(&self.timeout_ms) {
            Ok(())
        } else {
            Err(format!(
                "timeout_ms must be between 1 and {HANDOFF_WAIT_MAX_MS}"
            ))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandoffState {
    WithHuman,
    Returned,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Handoff {
    pub reason: String,
    pub state: HandoffState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "What the person typed when handing back. Untrusted text.")]
    pub note: Option<String>,
    pub requested_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct LiveView {
    #[schemars(
        description = "Local URL of the live view. It carries a secret token after #: give it only to the person who should see and control this browser."
    )]
    pub url: String,
    #[schemars(description = "Whether viewers can use the mouse and keyboard right now.")]
    pub control: bool,
    pub viewers: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<Handoff>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct LiveStopped {
    pub stopped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<Handoff>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_reason_is_required_and_bounded() {
        assert!(HandoffArgs {
            reason: "  ".into()
        }
        .validate()
        .is_err());
        assert!(HandoffArgs {
            reason: "x".repeat(501)
        }
        .validate()
        .is_err());
        assert!(HandoffArgs {
            reason: "Enter the SMS code".into()
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn handoff_wait_defaults_and_is_bounded() {
        let args: HandoffWaitArgs = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(args.timeout_ms, HANDOFF_WAIT_DEFAULT_MS);
        for timeout_ms in [0, HANDOFF_WAIT_MAX_MS + 1] {
            assert!(HandoffWaitArgs { timeout_ms }.validate().is_err());
        }
    }
}
