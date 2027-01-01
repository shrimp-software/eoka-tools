use crate::operations::store::OperationIdConflict;
use crate::target::{LivePattern, Target};
use anyhow::{anyhow, Result};
use eoka::{Action, ActionOptions, LocatorQuery, LocatorSpec};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Answer, DetailCode, ErrorDetail, Reply};
use futures_util::future::BoxFuture;
use serde_json::Value;

#[derive(Debug)]
struct OutcomeUnknown(anyhow::Error);

impl std::fmt::Display for OutcomeUnknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#}", self.0)
    }
}

impl std::error::Error for OutcomeUnknown {}

pub fn uncertain(error: anyhow::Error) -> anyhow::Error {
    if error.is::<OperationIdConflict>() {
        return error;
    }
    OutcomeUnknown(error).into()
}

pub fn failure(error: anyhow::Error, id: Option<String>) -> ServerError {
    if error.is::<OperationIdConflict>() {
        return ServerError::from(
            ErrorDetail::new(DetailCode::OperationIdConflict.as_str(), error.to_string())
                .retryable(false)
                .context(eoka_protocol::ErrorContext {
                    operation_id: id.clone(),
                    phase: Some("admission".into()),
                    ..Default::default()
                }),
        )
        .with_result(serde_json::json!({
            "operation_id": id,
            "status": eoka_protocol::OperationStatus::NotDispatched,
        }));
    }
    let unknown = error.downcast_ref::<OutcomeUnknown>().is_some();
    let missing = error
        .downcast_ref::<ServerError>()
        .map(|error| error.detail().code)
        .filter(|code| {
            [DetailCode::NoActiveTab, DetailCode::NoBrowserOpen]
                .iter()
                .any(|missing| code == missing.as_str())
        });
    let status = if unknown {
        eoka_protocol::OperationStatus::OutcomeUnknown
    } else {
        eoka_protocol::OperationStatus::NotDispatched
    };
    ServerError::from(
        ErrorDetail::new(
            match missing {
                _ if unknown => "outcome_unknown".to_owned(),
                Some(code) => code,
                None => "invalid_action".to_owned(),
            },
            format!("{error:#}"),
        )
        .retryable(false)
        .context(eoka_protocol::ErrorContext {
            operation_id: id.clone(),
            phase: Some(
                if unknown {
                    "admission_or_execution"
                } else {
                    "validation"
                }
                .into(),
            ),
            ..Default::default()
        }),
    )
    .with_result(serde_json::json!({"operation_id":id,"status":status}))
}

pub const BLANK_TARGET: &str =
    "target is blank; pass a reference from view or a locator such as text:Submit";

pub fn live_locator(target: &str) -> Result<LocatorSpec> {
    let parsed = Target::parse(target);
    if matches!(&parsed, Target::Live(pattern) if pattern.is_blank()) {
        return Err(anyhow!(BLANK_TARGET));
    }
    let query = match parsed {
        Target::Live(LivePattern::Css(selector)) => LocatorQuery::Css { selector },
        Target::Live(LivePattern::Id(id)) => LocatorQuery::Css {
            selector: format!("[id={}]", serde_json::to_string(&id)?),
        },
        Target::Live(LivePattern::Text(text)) => LocatorQuery::Text {
            text,
            matching: eoka::TextMatch::Contains,
        },
        Target::Live(LivePattern::Placeholder(text)) => LocatorQuery::Placeholder { text },
        Target::Live(LivePattern::Label(text)) => LocatorQuery::Label {
            text,
            matching: eoka::TextMatch::Contains,
        },
        Target::Live(LivePattern::Role { role, name }) => LocatorQuery::Role {
            role,
            name,
            matching: eoka::TextMatch::Contains,
        },
        _ => {
            return Err(anyhow!(
                "Snapshot references and indices require the originating observation"
            ))
        }
    };
    Ok(LocatorSpec::new(query))
}

pub fn is_action(cmd: &str) -> bool {
    matches!(
        cmd,
        "click"
            | "dblclick"
            | "fill"
            | "select"
            | "hover"
            | "key"
            | "back"
            | "forward"
            | "reload"
            | "history_go"
    )
}

pub fn action(cmd: &str, args: &Value, target: Option<LocatorSpec>) -> Result<Action> {
    let required = || target.clone().ok_or_else(|| anyhow!("Target is required"));
    let string = |key: &str| {
        args[key]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| anyhow!("Missing {key}"))
    };
    Ok(match cmd {
        "click" | "dblclick" => Action::Click {
            target: required()?,
            pace: crate::agent::pace(args["human"].as_bool().unwrap_or(false)),
            count: if cmd == "dblclick" {
                eoka::ClickCount::Double
            } else {
                eoka::ClickCount::Single
            },
        },
        "fill" => Action::Fill {
            target: required()?,
            value: string("value").or_else(|_| string("text"))?,
            input_mode: serde_json::from_value(
                args.get("input_mode").cloned().unwrap_or_default(),
            )?,
        },
        "select" => Action::Select {
            target: required()?,
            values: vec![string("value")?],
            by: eoka::OptionMatch::ValueOrLabel,
        },
        "hover" => Action::Hover {
            target: required()?,
            pace: crate::agent::pace(args["human"].as_bool().unwrap_or(false)),
        },
        "key" => Action::PressKey {
            key: string("key")?,
        },
        "back" => Action::back(),
        "forward" => Action::forward(),
        "reload" => Action::reload(),
        "history_go" => Action::History {
            delta: args["delta"]
                .as_i64()
                .and_then(|delta| i32::try_from(delta).ok())
                .ok_or_else(|| anyhow!("Missing delta"))?,
        },
        _ => return Err(anyhow!("Unsupported action")),
    })
}

pub fn options(args: &Value) -> Result<ActionOptions> {
    let mut options: ActionOptions = serde_json::from_value(
        args.get("options")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({})),
    )?;
    if let Some(expect) = args.get("expect").filter(|v| !v.is_null()) {
        options.expect = Some(serde_json::from_value(expect.clone())?);
    }
    if let Some(timeout) = args["timeout_ms"].as_u64() {
        options.timeout_ms = timeout;
        options.missing_target_ms = options.missing_target_ms.max(timeout);
    }
    Ok(options)
}

fn operation_error(error: impl std::fmt::Display) -> ServerError {
    ErrorDetail::new("operation_error", error.to_string())
        .retryable(false)
        .into()
}

pub fn response(result: Result<impl serde::Serialize>) -> Answer {
    Reply::json(result.map_err(operation_error)?)
}

impl super::OperationManager {
    pub fn query<'a>(&'a self, cmd: &'a str, args: &'a Value) -> BoxFuture<'a, Option<Answer>> {
        Box::pin(async move {
            let id = args["id"].as_str().unwrap_or_default();
            Some(match cmd {
                "operation_get" => response(self.get(id).await),
                "operation_cancel" => response(self.cancel(id).await),
                "operation_wait" => match self
                    .wait(id, args["timeout_ms"].as_u64().unwrap_or(30_000))
                    .await
                {
                    Ok(record) => Ok(Reply::Action(record)),
                    Err(error) => Err(operation_error(error)),
                },
                "operation_list" => match serde_json::from_value(args.clone()) {
                    Ok(args) => response(self.list(args).await),
                    Err(error) => Err(ServerError::coded(
                        eoka_protocol::DetailCode::InvalidInput,
                        error.to_string(),
                    )),
                },
                _ => return self.script_query(cmd, args),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_timeout_also_waits_that_long_for_a_missing_target() {
        let defaults = options(&serde_json::json!({})).unwrap();
        assert_eq!(defaults.missing_target_ms, 5_000);
        let longer = options(&serde_json::json!({"timeout_ms": 60_000})).unwrap();
        assert_eq!(longer.missing_target_ms, 60_000);
        let shorter = options(&serde_json::json!({"timeout_ms": 2_000})).unwrap();
        assert_eq!(shorter.missing_target_ms, 5_000);
        let explicit =
            options(&serde_json::json!({"options": {"missing_target_ms": 9_000}})).unwrap();
        assert_eq!(explicit.missing_target_ms, 9_000);
    }

    #[test]
    fn history_go_is_a_history_action_by_delta() {
        let history = action("history_go", &serde_json::json!({"delta": -2}), None).unwrap();
        assert!(matches!(history, Action::History { delta: -2 }));
        assert!(action("history_go", &serde_json::json!({}), None).is_err());
    }

    #[test]
    fn failed_admission_preserves_recovery_id_and_uncertainty() {
        let id = uuid::Uuid::new_v4().to_string();
        let response = eoka_protocol::Response::server_error(failure(
            uncertain(anyhow!("storage acknowledgement lost")),
            Some(id.clone()),
        ));
        assert_eq!(response.exit_code(), 4);
        assert_eq!(response.data.as_ref().unwrap()["operation_id"], id);
        assert_eq!(
            response.error_detail.unwrap().context.unwrap().operation_id,
            Some(id)
        );
        let rejected =
            eoka_protocol::Response::server_error(failure(anyhow!("Target is required"), None));
        assert_eq!(rejected.exit_code(), 1);
        assert_eq!(rejected.data.unwrap()["status"], "not_dispatched");
    }
}
