use rmcp::model::ErrorData;
use serde_json::Value;
use std::fmt;

pub(super) fn internal(e: impl fmt::Display) -> ErrorData {
    ErrorData::internal_error(e.to_string(), None::<Value>)
}

pub(super) fn invalid(msg: impl Into<String>) -> ErrorData {
    ErrorData::invalid_params(msg.into(), None::<Value>)
}
