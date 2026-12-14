use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retryable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<Box<crate::ErrorContext>>,
}

impl ErrorDetail {
    pub fn without_code<'a>(code: &str, message: &'a str) -> &'a str {
        message
            .strip_prefix(code)
            .and_then(|rest| rest.strip_prefix(": "))
            .unwrap_or(message)
    }

    pub fn labelled(&self) -> String {
        format!(
            "{}: {}",
            self.code,
            Self::without_code(&self.code, &self.message)
        )
    }

    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable: None,
            hint: None,
            context: None,
        }
    }

    pub fn coded(code: crate::DetailCode, message: impl Into<String>) -> Self {
        Self::new(code, message).explained()
    }

    pub fn explained(mut self) -> Self {
        let code = crate::DetailCode::parse(&self.code);
        self.retryable = self
            .retryable
            .or_else(|| code.and_then(crate::DetailCode::retryable));
        self.hint.get_or_insert_with(|| {
            code.map_or(crate::codes::UNLISTED_HINT, crate::DetailCode::hint)
                .to_owned()
        });
        self
    }

    pub fn retryable(mut self, retryable: bool) -> Self {
        self.retryable = Some(retryable);
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn context(mut self, context: crate::ErrorContext) -> Self {
        self.context = Some(Box::new(context));
        self
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ResponseMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socket: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
}

impl ResponseMeta {
    pub fn is_empty(&self) -> bool {
        self.session.is_none() && self.cmd.is_none() && self.socket.is_none() && self.log.is_none()
    }
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_detail: Option<ErrorDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ResponseMeta>,
}

#[derive(Debug, Clone)]
pub enum Reply {
    Data(serde_json::Value),
    Action(crate::OperationRecord),
    Agent(crate::AgentStepResult),
    Script(crate::ScriptRunResult, Option<ErrorDetail>),
}

pub type Answer = Result<Reply, crate::sidecar::ServerError>;

impl Reply {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Data(serde_json::Value::String(text.into()))
    }

    pub fn json(value: impl Serialize) -> Answer {
        Ok(Self::Data(serde_json::to_value(value)?))
    }

    pub fn into_value(self) -> Result<serde_json::Value, serde_json::Error> {
        match self {
            Self::Data(value) => Ok(value),
            Self::Action(record) => serde_json::to_value(crate::ActionResult::from(record)),
            Self::Agent(result) => serde_json::to_value(result),
            Self::Script(result, _) => serde_json::to_value(result),
        }
    }

    fn status(&self) -> (crate::OperationStatus, Option<ErrorDetail>) {
        match self {
            Self::Data(_) => (crate::OperationStatus::VerifiedComplete, None),
            Self::Action(record) => (
                record.status(),
                record.error.clone().or_else(|| {
                    record.error_code.as_ref().map(|code| {
                        ErrorDetail::new(code, "Historical operation detail unavailable")
                    })
                }),
            ),
            Self::Agent(result) => (result.status, result.operation_error.clone()),
            Self::Script(result, detail) => (result.status, detail.clone()),
        }
    }

    pub fn failure(&self) -> Option<ErrorDetail> {
        let (status, detail) = self.status();
        let code = match status {
            crate::OperationStatus::VerifiedComplete => return None,
            crate::OperationStatus::Running => "operation_pending",
            crate::OperationStatus::NotDispatched => "not_dispatched",
            crate::OperationStatus::OutcomeUnknown => "outcome_unknown",
        };
        let detail = detail.unwrap_or_else(|| {
            ErrorDetail::new(
                code,
                "Inspect the operation ID and dispatch evidence; do not repeat the action",
            )
            .retryable(false)
        });
        Some(detail.explained())
    }

    pub fn into_response(self) -> Response {
        let failure = self.failure();
        let detail = failure
            .clone()
            .or_else(|| self.status().1.map(ErrorDetail::explained));
        match self.into_value() {
            Ok(data) => Response {
                ok: failure.is_none(),
                data: Some(data),
                error: detail.as_ref().map(|detail| detail.message.clone()),
                error_detail: detail,
                meta: None,
            },
            Err(error) => Response::coded(crate::DetailCode::Serialization, error.to_string()),
        }
    }
}

impl Response {
    pub fn answered(answer: Answer) -> Self {
        answer.map_or_else(Self::server_error, Reply::into_response)
    }

    pub fn exit_code(&self) -> i32 {
        if let Some(status) = self
            .data
            .as_ref()
            .and_then(|data| data.get("status"))
            .and_then(|status| {
                serde_json::from_value::<crate::OperationStatus>(status.clone()).ok()
            })
        {
            return status.exit_code();
        }
        if self.ok {
            return 0;
        }
        self.error_detail
            .as_ref()
            .map_or(1, |detail| crate::codes::exit_code_for(&detail.code))
    }
    pub fn ok(data: impl Into<serde_json::Value>) -> Self {
        Self {
            ok: true,
            data: Some(data.into()),
            error: None,
            error_detail: None,
            meta: None,
        }
    }

    pub fn ok_text(msg: impl Into<String>) -> Self {
        Self::ok(serde_json::Value::String(msg.into()))
    }

    pub fn err(msg: impl Into<String>) -> Self {
        let msg = msg.into();
        Self {
            ok: false,
            data: None,
            error: Some(msg.clone()),
            error_detail: Some(unclassified(&msg).explained()),
            meta: None,
        }
    }

    pub fn server_error(error: crate::sidecar::ServerError) -> Self {
        let mut response = Self::err_detail(error.detail());
        response.data = error.data.as_deref().and_then(|data| {
            crate::sidecar::ErrorData::evidence(data).or_else(|| data.result.clone())
        });
        response.error = Some(error.message);
        response
    }

    pub fn coded(code: crate::DetailCode, message: impl Into<String>) -> Self {
        Self::err_detail(ErrorDetail::new(code, message))
    }

    pub fn err_detail(detail: ErrorDetail) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(detail.message.clone()),
            error_detail: Some(detail.explained()),
            meta: None,
        }
    }

    pub fn with_meta(mut self, meta: ResponseMeta) -> Self {
        if !meta.is_empty() {
            self.meta = Some(meta);
        }
        self
    }
}

fn unclassified(message: &str) -> ErrorDetail {
    use crate::DetailCode;
    let lower = message.to_ascii_lowercase();
    let code = if lower.contains("no browser open") {
        DetailCode::NoBrowserOpen
    } else if lower.contains("unknown") || lower.contains("invalid") {
        DetailCode::InvalidInput
    } else if lower.contains("daemon failed to start") || lower.contains("transport") {
        DetailCode::TransportError
    } else {
        DetailCode::EokaError
    };
    ErrorDetail::new(code, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_context_is_additive_and_round_trips_without_changing_legacy_data() {
        let old: Response = serde_json::from_value(serde_json::json!({
            "ok":false,"error":"missing", "error_detail":{"code":"missing","message":"missing"}
        }))
        .unwrap();
        assert!(old.error_detail.unwrap().context.is_none());
        let response = Response::err_detail(
            ErrorDetail::new("download_wait_timeout", "Still running").context(
                crate::ErrorContext {
                    download_id: Some("job".into()),
                    action_status: Some(crate::ActionStatus::MayHaveExecuted),
                    ..Default::default()
                },
            ),
        );
        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(value["error"], "Still running");
        assert_eq!(
            value["error_detail"]["context"]["action_status"],
            "may_have_executed"
        );
        let restored: Response = serde_json::from_value(value).unwrap();
        assert_eq!(
            restored
                .error_detail
                .unwrap()
                .context
                .unwrap()
                .download_id
                .as_deref(),
            Some("job")
        );
    }

    #[test]
    fn structured_error_keeps_legacy_error_string() {
        let response = Response::err("No browser open. Use 'open' first.");

        assert_eq!(
            response.error.as_deref(),
            Some("No browser open. Use 'open' first.")
        );
        let detail = response.error_detail.unwrap();
        assert_eq!(detail.code, "no_browser_open");
        assert_eq!(detail.retryable, Some(true));
        assert!(detail.hint.unwrap().contains("Open a URL first"));
    }

    #[test]
    fn empty_meta_is_not_serialized() {
        let value =
            serde_json::to_value(Response::ok("ok").with_meta(ResponseMeta::default())).unwrap();

        assert!(value.get("meta").is_none());
    }
}
