mod answers;
mod fallback;
mod fast;
pub mod library;
mod locator;
mod replay;
mod save;
#[cfg(test)]
mod tests;
mod trace;

use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{
    Answer, ErrorDetail, Reply, ScriptClearResult, ScriptListArgs, ScriptSaveArgs, ScriptSaveResult,
};
use serde_json::Value;

use crate::engine::blockers::Remedies;

pub(crate) use answers::follow_requests;
pub use answers::Answers;
pub use fallback::{collect as fallbacks, exact, known};
pub use fast::{hasten, types_fast, AFTER_TYPING};
pub use locator::{describe, describe_value, in_row, replayable, summary, Control, Replayable};
pub use replay::{pin_script_step, plan, replay, Driver, Found, Plan, Planned, Refusal, Sent};
pub use save::{build as save, DEFAULT_NAME};
pub use trace::{framed, is_absolute, redacted, typed_key, Origin, Recorder};

pub type RunnerHook = std::sync::Arc<
    dyn Fn(
            eoka::Page,
            eoka_protocol::ScriptRunArgs,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Answer> + Send>>
        + Send
        + Sync,
>;

pub fn refused(code: &str, message: impl Into<String>) -> ServerError {
    ErrorDetail::new(code, message).retryable(false).into()
}

pub fn answer(recorder: &std::sync::Mutex<Recorder>, cmd: &str, args: &Value) -> Option<Answer> {
    let mut recorder = crate::sync::lock(recorder);
    Some(match cmd {
        "script_show" => Reply::json(recorder.trace()),
        "script_clear" => Reply::json(ScriptClearResult {
            cleared: recorder.clear(),
        }),
        "script_save" => {
            let options: ScriptSaveArgs = match serde_json::from_value(args.clone()) {
                Ok(options) => options,
                Err(_) if args.is_null() => ScriptSaveArgs::default(),
                Err(error) => return Some(Err(refused("invalid_input", error.to_string()))),
            };
            let remedies = Remedies::new(None);
            let stranded = recorder.stranded(options.from_step);
            save(&recorder.steps(), &options, remedies)
                .and_then(|saved| {
                    if stranded.is_empty() || options.allow_unstable {
                        Ok(saved)
                    } else {
                        Err(stranded_steps(&stranded, remedies))
                    }
                })
                .map(|mut saved| {
                    saved.warnings.extend(stranded.clone());
                    saved.warnings.extend(recorder.left_out(options.from_step));
                    saved
                })
                .and_then(|saved| kept(saved, &options))
                .map_err(|message| refused("script_not_saved", message))
                .and_then(Reply::json)
        }
        "script_list" => {
            let options: ScriptListArgs = match serde_json::from_value(args.clone()) {
                Ok(options) => options,
                Err(_) if args.is_null() => ScriptListArgs::default(),
                Err(error) => return Some(Err(refused("invalid_input", error.to_string()))),
            };
            Reply::json(library::list(options.url.as_deref()))
        }
        _ => return None,
    })
}

fn stranded_steps(stranded: &[String], remedies: Remedies) -> String {
    format!(
        "Replay would run these steps in the wrong tab:\n  {}\nRepeat the click that opens the tab with an expectation that only the new tab meets, such as its URL, then the steps after it, and save again; or save from the first step in that tab with {}. {} saves them anyway.",
        stranded.join("\n  "),
        remedies.option("from_step"),
        remedies.option("allow_unstable"),
    )
}

pub fn source(run: &eoka_protocol::ScriptRunArgs) -> Result<String, String> {
    match (run.yaml.trim().is_empty(), run.name.as_deref()) {
        (true, Some(name)) => library::load(name),
        (false, None) => Ok(run.yaml.clone()),
        (false, Some(_)) => Err("Give yaml or name, not both".into()),
        (true, None) => Err("Give the script's yaml, or the name of a kept script".into()),
    }
}

fn kept(mut saved: ScriptSaveResult, options: &ScriptSaveArgs) -> Result<ScriptSaveResult, String> {
    if !options.keep {
        return Ok(saved);
    }
    let Some(name) = options
        .name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
    else {
        return Err("keep needs a name to keep the script under".into());
    };
    saved.kept = Some(library::keep(name, &saved.yaml)?);
    Ok(saved)
}
