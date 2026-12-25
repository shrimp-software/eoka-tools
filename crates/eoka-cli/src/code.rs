use serde_json::Value;
use std::path::Path;
use tack_core::{ExecutionEngine, RuntimeLimits};
use tack_runtime_quickjs::QuickJsRuntime;

use eoka_sdk::EokaClient;
use eoka_tack::{EokaToolFilter, EokaToolSet};

use eoka_protocol::LaunchSpec;
use eoka_protocol::Response;

pub async fn run_code_command(
    session_name: &str,
    spec: LaunchSpec,
    inline_code: Option<&str>,
    file: Option<&Path>,
    timeout_ms: Option<u64>,
    raw_json: bool,
    filter: EokaToolFilter,
) -> Result<Response, String> {
    let source = crate::batch::read_source("code", inline_code, file)?;
    let mut limits = RuntimeLimits::default();
    if let Some(timeout_ms) = timeout_ms {
        limits.timeout_ms = timeout_ms;
    }
    let client = EokaClient::new(session_name, spec);
    let catalog = EokaToolSet::new(client)
        .with_filter(filter)
        .catalog("eoka")
        .map_err(|error| error.to_string())?;
    let engine = ExecutionEngine::from_catalog(catalog, QuickJsRuntime).with_limits(limits);
    let result = engine.execute(source).await;
    if raw_json {
        return serde_json::to_value(result)
            .map(Response::ok)
            .map_err(|e| e.to_string());
    }
    if result.ok {
        Ok(Response::ok(result.result.unwrap_or(Value::Null)))
    } else {
        Err(result.error.map_or_else(
            || "Code execution failed".to_string(),
            |error| error.message,
        ))
    }
}
