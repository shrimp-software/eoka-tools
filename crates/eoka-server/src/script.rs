mod locator;
mod replay;
mod save;
#[cfg(test)]
mod tests;
mod trace;

use eoka_protocol::{ErrorDetail, Response, ScriptClearResult, ScriptSaveArgs};
use serde_json::Value;

use crate::engine::blockers::Remedies;

pub use locator::{describe, describe_value, replayable, summary, Control, Replayable};
pub use replay::{plan, replay, Driver, Plan, Planned, Sent};
pub use save::{build as save, DEFAULT_NAME};
pub use trace::{framed, is_absolute, redacted, Origin, Recorder};

pub fn refused(code: &str, message: impl Into<String>) -> Response {
    Response::err_detail(ErrorDetail::new(code, message).retryable(false))
}

fn encoded(value: impl serde::Serialize) -> Response {
    match serde_json::to_value(value) {
        Ok(value) => Response::ok(value),
        Err(error) => Response::err(error.to_string()),
    }
}

pub fn answer(recorder: &std::sync::Mutex<Recorder>, cmd: &str, args: &Value) -> Option<Response> {
    let mut recorder = recorder
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Some(match cmd {
        "script_show" => encoded(recorder.trace()),
        "script_clear" => encoded(ScriptClearResult {
            cleared: recorder.clear(),
        }),
        "script_save" => {
            let options: ScriptSaveArgs = match serde_json::from_value(if args.is_null() {
                serde_json::json!({})
            } else {
                args.clone()
            }) {
                Ok(options) => options,
                Err(error) => return Some(refused("invalid_input", error.to_string())),
            };
            match save(&recorder.steps(), &options, Remedies::new(None)) {
                Ok(saved) => encoded(saved),
                Err(message) => refused("script_not_saved", message),
            }
        }
        _ => return None,
    })
}
