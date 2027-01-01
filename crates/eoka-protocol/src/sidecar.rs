use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub use crate::{OperationIdArgs, OperationListArgs, OperationWaitArgs};

pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub const MAX_MESSAGE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_IN_FLIGHT: usize = 128;
pub const PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion { major: 4, minor: 0 };
pub const MAX_SCREENSHOT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RECORDING_FPS: u32 = 120;
pub const CAPABILITIES: &[&str] = &[
    "durableActions",
    "operationCancellation",
    "requestCancellation",
    "gracefulShutdown",
    "explicitExecutablePath",
    "browserAttachment",
    "runtimeIsolation",
    "sandboxControl",
    "viewportEmulation",
    "boundedFetch",
    "screenshotOptions",
    "screenshotFile",
    "nativeRecording",
    "cloudflareAutoSolve",
    "operationCatalog",
    "pageBlockers",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProtocolVersion {
    pub major: u32,
    pub minor: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HelloParams {
    pub protocol: ProtocolVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransportLimits {
    pub max_message_bytes: usize,
    pub max_in_flight: usize,
}

impl Default for TransportLimits {
    fn default() -> Self {
        Self {
            max_message_bytes: MAX_MESSAGE_BYTES,
            max_in_flight: MAX_IN_FLIGHT,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HelloResult {
    pub protocol: ProtocolVersion,
    pub server_version: String,
    pub core_version: String,
    pub methods: Vec<String>,
    pub capabilities: Vec<String>,
    pub limits: TransportLimits,
}

pub fn valid_request_id(id: &Value) -> bool {
    id.as_u64()
        .is_some_and(|id| id > 0 && id <= MAX_SAFE_INTEGER)
}

fn deserialize_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Value, D::Error> {
    let id = Value::deserialize(deserializer)?;
    if valid_request_id(&id) {
        Ok(id)
    } else {
        Err(serde::de::Error::custom(
            "id must be a positive integer no greater than 9007199254740991",
        ))
    }
}

#[expect(clippy::unwrap_used, reason = "json! on literal schemas")]
fn request_id_schema(_: &mut SchemaGenerator) -> Schema {
    json!({"type":"integer", "minimum":1, "maximum":MAX_SAFE_INTEGER})
        .try_into()
        .unwrap()
}

#[expect(clippy::unwrap_used, reason = "json! on literal schemas")]
fn response_id_schema(_: &mut SchemaGenerator) -> Schema {
    json!({"anyOf":[{"type":"integer","minimum":1,"maximum":MAX_SAFE_INTEGER},{"type":"null"}]})
        .try_into()
        .unwrap()
}

fn deserialize_response_id<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Value, D::Error> {
    let id = Value::deserialize(deserializer)?;
    if id.is_null() || valid_request_id(&id) {
        Ok(id)
    } else {
        Err(serde::de::Error::custom(
            "response id must be null or a safe positive integer",
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Request {
    #[serde(deserialize_with = "deserialize_id")]
    #[schemars(schema_with = "request_id_schema")]
    pub id: Value,
    pub method: String,
    #[serde(default = "empty_params")]
    pub params: Value,
}

fn empty_params() -> Value {
    json!({})
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Response {
    Success {
        #[schemars(schema_with = "response_id_schema")]
        #[serde(deserialize_with = "deserialize_response_id")]
        id: Value,
        result: Value,
    },
    Failure {
        #[schemars(schema_with = "response_id_schema")]
        #[serde(deserialize_with = "deserialize_response_id")]
        id: Value,
        error: ServerError,
    },
}

impl Response {
    pub fn ok(id: impl Into<Value>, result: Value) -> Self {
        Self::Success {
            id: response_id(id.into()),
            result,
        }
    }

    pub fn err(id: impl Into<Value>, error: ServerError) -> Self {
        Self::Failure {
            id: response_id(id.into()),
            error: error.explained(),
        }
    }
}

fn response_id(id: Value) -> Value {
    if valid_request_id(&id) {
        id
    } else {
        Value::Null
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ErrorCode {
    ElementNotFound,
    ElementNotVisible,
    Timeout,
    RetryExhausted,
    Cdp,
    InvalidPage,
    InvalidParams,
    UnknownMethod,
    Internal,
    ProtocolMismatch,
    MessageTooLarge,
    ServerBusy,
    ShuttingDown,
    Cancelled,
    Action,
    Operation,
    ScreenshotTooLarge,
    FileOutput,
    RecordingUnsupported,
    RecordingNotFound,
    RecordingConflict,
    RecordingAlreadyActive,
    RecordingInvalidState,
    RecordingFailed,
    DialogOpen,
    NavigationPending,
    PageUnresponsive,
}

impl ErrorCode {
    pub fn blocker_detail_code(self) -> Option<&'static str> {
        BLOCKER_ERROR_CODES
            .contains(&self)
            .then(|| self.detail_code().as_str())
    }

    pub fn for_blocker_detail(detail_code: &str) -> Option<Self> {
        own_code(BLOCKER_ERROR_CODES, detail_code)
    }
}

fn own_code(codes: &[ErrorCode], detail_code: &str) -> Option<ErrorCode> {
    codes
        .iter()
        .copied()
        .find(|code| code.detail_code().as_str() == detail_code)
}

const BLOCKER_ERROR_CODES: &[ErrorCode] = &[
    ErrorCode::DialogOpen,
    ErrorCode::NavigationPending,
    ErrorCode::PageUnresponsive,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageBlocker {
    #[serde(rename_all = "camelCase")]
    Dialog {
        dialog_type: String,
        message: String,
        url: String,
        elapsed_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    Navigation {
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        elapsed_ms: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CdpErrorDetail {
    pub method: Option<String>,
    pub code: Option<i64>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ErrorData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<crate::ActionReceipt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<crate::ErrorDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cdp: Option<CdpErrorDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Box<ServerError>>,
    #[serde(rename = "recordingId", skip_serializing_if = "Option::is_none")]
    pub recording_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recording: Option<RecordingRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(rename = "partialPath", skip_serializing_if = "Option::is_none")]
    pub partial_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<PageBlocker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
}

const EVIDENCE_KEYS: &[&str] = &[
    "operation_id",
    "receipt",
    "cdp",
    "source",
    "recordingId",
    "recording",
    "path",
    "partialPath",
    "blocker",
];

impl ErrorData {
    pub fn evidence(&self) -> Option<Value> {
        let mut value = serde_json::to_value(self).ok()?;
        let fields = value.as_object_mut()?;
        fields.retain(|key, _| EVIDENCE_KEYS.contains(&key.as_str()));
        fields
            .keys()
            .any(|key| key != "operation_id")
            .then_some(value)
    }

    pub fn from_evidence(value: &Value) -> Option<Self> {
        let fields = value.as_object()?;
        let evidence = fields
            .keys()
            .all(|key| EVIDENCE_KEYS.contains(&key.as_str()))
            && fields.keys().any(|key| key != "operation_id");
        evidence
            .then(|| serde_json::from_value(value.clone()).ok())
            .flatten()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ServerError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Box<ErrorData>>,
}

impl ServerError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }
    pub fn with_data(mut self, data: ErrorData) -> Self {
        self.data = Some(Box::new(data));
        self
    }
    pub fn from_detail(detail: crate::ErrorDetail) -> Self {
        Self::new(ErrorCode::for_detail(&detail.code), detail.message.clone()).with_data(
            ErrorData {
                detail: Some(detail),
                ..Default::default()
            },
        )
    }
    pub fn coded(code: crate::DetailCode, message: impl Into<String>) -> Self {
        Self::from_detail(crate::ErrorDetail::coded(code, message))
    }
    pub fn with_result(mut self, result: Value) -> Self {
        self.data.get_or_insert_with(Default::default).result = Some(result);
        self
    }
    pub fn detail(&self) -> crate::ErrorDetail {
        self.data
            .as_ref()
            .and_then(|data| data.detail.clone())
            .unwrap_or_else(|| {
                crate::ErrorDetail::new(self.code.detail_code(), self.message.clone())
            })
            .explained()
    }
    pub fn explained(mut self) -> Self {
        let detail = self.detail();
        self.data.get_or_insert_with(Default::default).detail = Some(detail);
        self
    }
    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidParams, message)
    }
    pub fn invalid_page(page_id: &str) -> Self {
        Self::new(
            ErrorCode::InvalidPage,
            format!("unknown pageId \"{page_id}\""),
        )
    }
    pub fn unknown_method(method: &str) -> Self {
        Self::new(
            ErrorCode::UnknownMethod,
            format!("unknown method \"{method}\""),
        )
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }

    pub fn blocked(detail: crate::ErrorDetail, blocker: Option<PageBlocker>) -> Self {
        let code = ErrorCode::for_blocker_detail(&detail.code).unwrap_or(ErrorCode::Operation);
        Self::new(code, detail.message.clone()).with_data(ErrorData {
            detail: Some(detail),
            blocker,
            ..Default::default()
        })
    }
}

impl std::fmt::Display for ServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ServerError {}

const CORE_ERROR_CODES: &[ErrorCode] = &[
    ErrorCode::ElementNotFound,
    ErrorCode::ElementNotVisible,
    ErrorCode::Timeout,
    ErrorCode::RetryExhausted,
    ErrorCode::Cdp,
    ErrorCode::MessageTooLarge,
];

pub fn core_error_detail_code(code: ErrorCode) -> Option<&'static str> {
    CORE_ERROR_CODES
        .contains(&code)
        .then(|| code.detail_code().as_str())
}

pub fn core_error_code(detail_code: &str) -> Option<ErrorCode> {
    own_code(CORE_ERROR_CODES, detail_code)
}

const TOO_LARGE_TO_ENCODE: &str = "Unable to encode screenshot";
pub const PICTURE_SIZE_HINT: &str = "The same request fails again. The picture is probably larger than its format allows: a side of a WebP has at most 16,383 pixels, of a JPEG 65,535. Take it as PNG, or only a part of the page with `clip`.";
pub const ROOT_SANDBOX_HINT: &str = "Chrome will not run its sandbox as root. Run as another user, or launch with the sandbox off: set `EOKA_NO_SANDBOX=1` (every tool and SDK reads it), or pass `sandbox: false` to an SDK launch or `--no-sandbox` to the CLI.";

impl From<eoka::Error> for ServerError {
    fn from(error: eoka::Error) -> Self {
        let message = error.to_string();
        let message = message
            .strip_prefix(&format!("{}: ", error.code()))
            .map_or_else(|| message.clone(), str::to_owned);
        if let eoka::Detail::Action { receipt, cause, .. } = error.detail() {
            return Self::new(ErrorCode::Action, message).with_data(ErrorData {
                detail: Some(crate::ErrorDetail::new(error.code(), cause.to_string()).explained()),
                receipt: Some(eoka::ActionReceipt::clone(receipt)),
                source: Some(Box::new(Self::from(eoka::Error::clone(cause)))),
                ..Default::default()
            });
        }
        let mut detail = crate::ErrorDetail::new(error.code(), message.clone());
        if error.code() == eoka::ErrorCode::LaunchFailed && message.contains("--no-sandbox") {
            detail = detail.retryable(false).hint(ROOT_SANDBOX_HINT);
        }
        if message.contains(TOO_LARGE_TO_ENCODE) {
            detail = detail.retryable(false).hint(PICTURE_SIZE_HINT);
        }
        let detail = detail.explained();
        let cdp = |method: Option<&str>, code: Option<i64>| CdpErrorDetail {
            method: method.map(str::to_owned),
            code,
            message: error.message().to_owned(),
        };
        let (code, cdp) = match (
            error.cdp_context(),
            crate::DetailCode::parse(error.code().as_str()),
        ) {
            (Some((method, code)), _) => (ErrorCode::Cdp, Some(cdp(method, code))),
            (None, Some(known)) => (known.wire(), None),
            (None, None) => (
                ErrorCode::Cdp,
                Some(CdpErrorDetail {
                    method: None,
                    code: None,
                    message: message.clone(),
                }),
            ),
        };
        Self::new(code, message).with_data(ErrorData {
            detail: Some(detail),
            cdp,
            ..Default::default()
        })
    }
}

impl From<crate::ErrorDetail> for ServerError {
    fn from(detail: crate::ErrorDetail) -> Self {
        Self::from_detail(detail.explained())
    }
}

impl From<serde_json::Error> for ServerError {
    fn from(error: serde_json::Error) -> Self {
        Self::coded(crate::DetailCode::Serialization, error.to_string())
    }
}

impl From<std::io::Error> for ServerError {
    fn from(error: std::io::Error) -> Self {
        Self::coded(crate::DetailCode::Io, error.to_string())
    }
}

impl From<anyhow::Error> for ServerError {
    fn from(error: anyhow::Error) -> Self {
        let error = match error.downcast::<eoka::Error>() {
            Ok(error) => return error.into(),
            Err(error) => error,
        };
        match error.downcast::<Self>() {
            Ok(error) => error,
            Err(error) => Self::coded(crate::DetailCode::EokaError, format!("{error:#}")),
        }
    }
}

macro_rules! dto {
    ($name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $($(#[$attr])* pub $field: $ty),* }
    };
}

mod capture;
mod methods;
mod params;

pub use capture::*;
pub use methods::*;
pub use params::*;

#[cfg(test)]
mod tests;
