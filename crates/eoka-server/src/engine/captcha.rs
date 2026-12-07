#[cfg(feature = "datadome")]
use std::time::{Duration, Instant};

use eoka_protocol::{CaptchaDatadomeArgs, Response};
#[cfg(feature = "datadome")]
use eoka_protocol::{CaptchaDatadomeResult, DataDomeOutcome, ErrorDetail};
#[cfg(feature = "datadome")]
use eoka_solvers::datadome::{DataDomeSolver, SolveError, SolveOutcome};
#[cfg(feature = "datadome")]
use serde_json::Value;

use super::Engine;

#[cfg(feature = "datadome")]
fn failure(code: &str, message: &str) -> Response {
    Response::err_detail(ErrorDetail::new(code, message).retryable(false))
}

#[cfg(feature = "datadome")]
fn outcome_response(outcome: SolveOutcome, tab_id: String, elapsed_ms: u64) -> Response {
    let (outcome, mut response) = match outcome {
        SolveOutcome::ChallengeCleared => {
            (DataDomeOutcome::ChallengeCleared, Response::ok(Value::Null))
        }
        SolveOutcome::NotPresent => (DataDomeOutcome::NotPresent, Response::ok(Value::Null)),
        SolveOutcome::Blocked => (
            DataDomeOutcome::Blocked,
            failure(
                "datadome_blocked",
                "DataDome reports a block; no fallback or application retry was performed.",
            ),
        ),
        SolveOutcome::IpBanned => (
            DataDomeOutcome::IpBanned,
            failure(
                "datadome_ip_banned",
                "DataDome reports an IP ban; no proxy change was performed.",
            ),
        ),
        SolveOutcome::Failed => (
            DataDomeOutcome::Failed,
            failure(
                "datadome_failed",
                "DataDome clearance was not verified; inspect the page before retrying.",
            ),
        ),
    };
    let Ok(data) = serde_json::to_value(CaptchaDatadomeResult {
        outcome,
        tab_id,
        elapsed_ms,
    }) else {
        return failure(
            "datadome_failed",
            "DataDome result serialization failed; inspect the page before retrying.",
        );
    };
    response.data = Some(data);
    response
}

impl Engine {
    #[cfg(not(feature = "datadome"))]
    pub(super) async fn cmd_captcha_datadome(&mut self, _args: CaptchaDatadomeArgs) -> Response {
        crate::features::unavailable("datadome")
    }

    #[cfg(feature = "datadome")]
    pub(super) async fn cmd_captcha_datadome(&mut self, args: CaptchaDatadomeArgs) -> Response {
        match self.prepare_datadome(args) {
            Ok(run) => run.run().await,
            Err(refusal) => *refusal,
        }
    }

    #[cfg(feature = "datadome")]
    pub(super) fn prepare_datadome(
        &self,
        args: CaptchaDatadomeArgs,
    ) -> Result<DatadomeRun, Box<Response>> {
        let started = Instant::now();
        let prior_failures = self
            .fetch_dropped
            .load(std::sync::atomic::Ordering::Relaxed);
        let Ok(tab) = self.require_tab() else {
            return Err(Box::new(failure(
                "no_active_tab",
                "No active browser tab; open the intended page first. No browser was launched.",
            )));
        };
        if !self.fetch_interception_healthy() {
            return Err(Box::new(failure(
                "datadome_interception_unavailable",
                "Request interception is not healthy; repair its configuration before solving.",
            )));
        }
        Ok(DatadomeRun {
            args,
            started,
            prior_failures,
            failures: self.fetch_dropped.clone(),
            settler: self.fetch_settler(),
            tab,
        })
    }
}

#[cfg(feature = "datadome")]
pub(super) struct DatadomeRun {
    args: CaptchaDatadomeArgs,
    started: Instant,
    prior_failures: u64,
    failures: std::sync::Arc<std::sync::atomic::AtomicU64>,
    settler: super::FetchSettler,
    tab: std::sync::Arc<crate::tabs::Tab>,
}

#[cfg(feature = "datadome")]
impl DatadomeRun {
    pub(super) async fn run(self) -> Response {
        let Self {
            args,
            started,
            prior_failures,
            failures,
            settler,
            tab,
        } = self;
        let page = tab.page.clone();
        let tab_id = page.target_id().to_string();
        let solver = DataDomeSolver {
            max_attempts: args.max_attempts,
            ..Default::default()
        };
        let normal = page.human();
        let horizontal = page.human().with_speed(eoka::HumanSpeed::Slow);
        let remaining = Duration::from_millis(args.timeout_ms).saturating_sub(started.elapsed());
        let result = tokio::time::timeout(remaining, async {
            let _: Value = page
                .session()
                .send("Page.bringToFront", &serde_json::json!({}))
                .await
                .map_err(SolveError::Browser)?;
            solver
                .solve_with_drag(&page, |drag| {
                    let (horizontal, normal) = (&horizontal, &normal);
                    async move {
                        if drag.horizontal_only {
                            horizontal.drag_horizontal_by(drag.x, drag.y, drag.dx).await
                        } else {
                            normal.drag_by(drag.x, drag.y, drag.dx).await
                        }
                    }
                })
                .await
        })
        .await;
        let (drained, normal_cleanup, horizontal_cleanup) = tokio::join!(
            settler.settle(),
            normal.finish_drag_cleanup(),
            horizontal.finish_drag_cleanup(),
        );
        if !matches!(result, Ok(Ok(SolveOutcome::NotPresent))) {
            tab.invalidate();
        }
        let interception_intact =
            failures.load(std::sync::atomic::Ordering::Relaxed) == prior_failures;
        if !drained
            || normal_cleanup.is_err()
            || horizontal_cleanup.is_err()
            || !interception_intact
        {
            eprintln!("[eoka] DataDome cleanup unconfirmed: drain={drained}, normal_release={}, horizontal_release={}, interception={interception_intact}", normal_cleanup.is_ok(), horizontal_cleanup.is_ok());
            return failure("datadome_cleanup_failed", "DataDome cleanup could not be confirmed; inspect the session before further interaction.");
        }
        match result {
            Ok(Ok(outcome)) => outcome_response(outcome, tab_id, started.elapsed().as_millis() as u64),
            Ok(Err(SolveError::Browser(_))) => failure("datadome_browser_error", "DataDome browser operation failed; no replacement browser, reload or replay was attempted."),
            Ok(Err(SolveError::Puzzle(_))) => failure("datadome_puzzle_error", "DataDome puzzle could not be safely matched; no fallback was attempted."),
            Err(_) => failure("datadome_timeout", "DataDome solve budget expired; input cleanup completed. Inspect the page before retrying."),
        }
    }
}

#[cfg(all(test, feature = "datadome"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn invalid_arguments_and_absent_browser_never_launch() {
        let mut handler = Engine::new(
            "datadome-no-browser",
            eoka_protocol::launch_spec::LaunchSpec::Connect {
                ws_url: "ws://127.0.0.1:1".into(),
            },
        );
        assert!(eoka_protocol::request_from_cmd(
            "captcha_datadome",
            serde_json::json!({"max_attempts":0})
        )
        .is_err());
        let missing = handler
            .cmd_captcha_datadome(serde_json::from_value(serde_json::json!({})).unwrap())
            .await;
        assert_eq!(missing.error_detail.unwrap().code, "no_active_tab");
        assert!(handler.state.is_none());
    }

    #[test]
    fn outcomes_preserve_machine_data_without_false_success() {
        for (outcome, expected, ok) in [
            (SolveOutcome::ChallengeCleared, "challenge_cleared", true),
            (SolveOutcome::NotPresent, "not_present", true),
            (SolveOutcome::Blocked, "blocked", false),
            (SolveOutcome::IpBanned, "ip_banned", false),
            (SolveOutcome::Failed, "failed", false),
        ] {
            let response = outcome_response(outcome, "fixture-tab".into(), 20);
            assert_eq!(response.ok, ok);
            let data = response.data.unwrap();
            assert_eq!(data["outcome"], expected);
            assert_eq!(data["tab_id"], "fixture-tab");
            assert_eq!(data["elapsed_ms"], 20);
            assert_eq!(data.as_object().unwrap().len(), 3);
            if !ok {
                assert_eq!(response.error_detail.unwrap().retryable, Some(false));
            }
        }
    }
}
