use eoka::Page;
use eoka_protocol::{
    Answer, ErrorDetail, OperationStatus, Reply, ScriptFailedStep, ScriptRunArgs, ScriptRunResult,
    ScriptStepSummary,
};
use eoka_server::script::{refused, RunnerHook};

use crate::{Config, Params, Runner};

pub fn in_session() -> RunnerHook {
    std::sync::Arc::new(|page, run| Box::pin(run_on(page, run)))
}

fn summary(index: usize, action: &str, url: Option<String>) -> ScriptStepSummary {
    ScriptStepSummary {
        index,
        action: action.to_owned(),
        locator: None,
        url,
        detail: None,
        frame: None,
    }
}

async fn run_on(page: Page, run: ScriptRunArgs) -> Answer {
    let params = run
        .params
        .iter()
        .fold(Params::new(), |params, (key, value)| params.set(key, value));
    let config = Config::parse_with_params(&run.yaml, &params)
        .map_err(|error| refused("script_invalid", error.to_string()))?;
    if config
        .actions
        .iter()
        .any(|action| matches!(action, crate::config::Action::WaitForEmail(_)))
    {
        crate::runner::policy::ensure_mail_allowed()
            .map_err(|error| refused("script_invalid", error.to_string()))?;
    }
    let mut steps = vec![summary(1, "goto", Some(config.target.url.clone()))];
    steps.extend(
        config
            .actions
            .iter()
            .enumerate()
            .map(|(index, action)| summary(index + 2, action.name(), None)),
    );
    let total = steps.len();
    let base = run.base_dir.as_deref().unwrap_or(".");
    let outcome = Runner::on_page(page)
        .run_with_base_path(&config, base)
        .await
        .map_err(|error| refused("script_invalid", error.to_string()))?;
    let mut result = ScriptRunResult {
        status: OperationStatus::VerifiedComplete,
        name: config.name.clone(),
        total,
        completed: outcome.actions_executed + usize::from(outcome.failed_step != Some(1)),
        steps,
        failed_step: None,
        remaining: Vec::new(),
        observation: None,
        observation_error: None,
        next: None,
        retargeted: Vec::new(),
    };
    if outcome.success {
        return Ok(Reply::Script(result, None));
    }
    let message = outcome
        .error
        .unwrap_or_else(|| "the script did not run".into());
    let Some(failed) = outcome.failed_step else {
        result.status = OperationStatus::OutcomeUnknown;
        let detail = ErrorDetail::new(
            "script_success_unmet",
            "Every step ran, but the script's success conditions were not met",
        );
        return Ok(Reply::Script(result, Some(detail.retryable(false))));
    };
    let status = outcome
        .operation
        .as_ref()
        .map_or(OperationStatus::OutcomeUnknown, |record| record.status());
    let error = outcome
        .operation
        .as_ref()
        .and_then(|record| record.error.clone())
        .unwrap_or_else(|| ErrorDetail::new("action_failed", message.clone()).retryable(false));
    let step = result
        .steps
        .get(failed.saturating_sub(1))
        .cloned()
        .unwrap_or_else(|| summary(failed, "step", None));
    let text = format!(
        "Step {failed} of {total} ({}) failed: {}",
        step.action, error.message
    );
    result.status = status;
    result.remaining = result.steps.iter().skip(failed).cloned().collect();
    result.failed_step = Some(ScriptFailedStep {
        step,
        operation_id: outcome.operation.as_ref().map(|record| record.id.clone()),
        status,
        error: Some(error),
        result: outcome
            .operation
            .and_then(|record| serde_json::to_value(record).ok()),
    });
    Ok(Reply::Script(
        result,
        Some(ErrorDetail::new("script_step_failed", text).retryable(false)),
    ))
}
