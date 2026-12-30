use super::*;
use crate::script::{Driver, Found, Replayable, Sent};
use eoka::LocatorSpec;
use std::time::Duration;

impl Driver for Engine {
    fn page(&self) -> Option<eoka::Page> {
        let tab = self.require_state().ok()?.current_tab()?;
        Some(tab.page.clone())
    }

    fn send(&mut self, request: Request) -> Sent<'_> {
        Box::pin(async move {
            Response::answered(self.handle_for(closed_tab::Asker::Replay, request).await)
        })
    }

    fn find_in_row<'a>(
        &'a mut self,
        operation_id: &'a str,
        target: LocatorSpec,
        row: &'a [String],
        wait: Duration,
    ) -> Found<'a> {
        Box::pin(async move {
            let page = self.page().ok_or("no page is open")?;
            let found = tokio::select! {
                biased;
                found = crate::row::find(&page, &target, row, wait) => found?,
                blocker = blockers::interrupted(&page, true) => {
                    return Err(format!("{}: {}", blocker.code(), blocker.describe()));
                }
            };
            self.operations.script().placed(
                operation_id,
                Replayable {
                    row: row.to_vec(),
                    ..Replayable::live(target)
                },
            );
            Ok(found)
        })
    }
}

struct Fast<'a>(&'a mut Engine);

impl Driver for Fast<'_> {
    fn page(&self) -> Option<eoka::Page> {
        self.0.page()
    }

    fn pauses_after(&self, action: &eoka::Action) -> bool {
        crate::script::types_fast(action)
    }

    fn send(&mut self, mut request: Request) -> Sent<'_> {
        let mut types = false;
        if let Request::ActionPerform(perform) = &mut request {
            if crate::script::hasten(&mut perform.action) {
                self.0.operations.script().hastened(&perform.operation_id);
            }
            types = crate::script::types_fast(&perform.action);
        }
        Box::pin(async move {
            let response = self.0.send(request).await;
            let typed = response
                .data
                .as_ref()
                .is_some_and(|record| record["dispatch_intent"] == true);
            if types && typed {
                tokio::time::sleep(crate::script::AFTER_TYPING).await;
            }
            response
        })
    }

    fn find_in_row<'a>(
        &'a mut self,
        operation_id: &'a str,
        target: LocatorSpec,
        row: &'a [String],
        wait: Duration,
    ) -> Found<'a> {
        self.0.find_in_row(operation_id, target, row, wait)
    }
}

impl Engine {
    pub(super) async fn script_run(&mut self, mut run: eoka_protocol::ScriptRunArgs) -> Answer {
        run.yaml = crate::script::source(&run)
            .map_err(|message| crate::script::refused("script_invalid", message))?;
        let remedies = blockers::Remedies::new(Some(&self.session_name));
        if !(1..=eoka_protocol::SCRIPT_RUN_MAX_TIMEOUT_MS).contains(&run.timeout_ms) {
            return Err(crate::script::refused(
                "invalid_input",
                format!(
                    "timeout_ms must be between 1 and {}",
                    eoka_protocol::SCRIPT_RUN_MAX_TIMEOUT_MS
                ),
            ));
        }
        let plan = match crate::script::plan(&run.yaml, &run.params, remedies) {
            Ok(plan) => plan,
            Err(crate::script::Refusal::RunnerOnly(message)) => {
                let Some(runner) = self.runner.clone() else {
                    return Err(crate::script::refused("script_invalid", message));
                };
                return self.run_config(&runner, run).await;
            }
            Err(refusal) => {
                return Err(crate::script::refused(
                    "script_invalid",
                    refusal.to_string(),
                ))
            }
        };
        self.operations.script().clear();
        let session = self.session_name.clone();
        let remedies = blockers::Remedies::new(Some(&session));
        let (result, detail) = if run.fast {
            Box::pin(crate::script::replay(
                &plan,
                &mut Fast(self),
                run.timeout_ms,
                remedies,
            ))
            .await
        } else {
            Box::pin(crate::script::replay(&plan, self, run.timeout_ms, remedies)).await
        };
        Ok(Reply::Script(result, detail))
    }

    async fn run_config(
        &mut self,
        runner: &crate::script::RunnerHook,
        run: eoka_protocol::ScriptRunArgs,
    ) -> Answer {
        self.ensure_browser().await?;
        let tab = match self.require_state()?.current_tab() {
            Some(tab) => tab,
            None => self.require_state_mut()?.ensure_blank_tab().await?,
        };
        self.operations.script().clear();
        let deadline = std::time::Duration::from_millis(run.timeout_ms);
        let timeout_ms = run.timeout_ms;
        let answer = tokio::time::timeout(deadline, runner(tab.page.clone(), run))
            .await
            .unwrap_or_else(|_| {
                Err(crate::script::refused(
                    "script_timeout",
                    format!("The script run deadline of {timeout_ms} ms passed; its last step may still finish"),
                ))
            })?;
        let Reply::Script(mut result, Some(detail)) = answer else {
            return Ok(answer);
        };
        match self
            .handle(Request::AgentObserve(
                eoka_protocol::AgentObserveArgs::default(),
            ))
            .await
        {
            Ok(observed) => {
                result.observation = observed
                    .into_value()
                    .ok()
                    .and_then(|data| serde_json::from_value(data).ok());
            }
            Err(error) => result.observation_error = Some(error.to_string()),
        }
        let remedies = blockers::Remedies::new(Some(&self.session_name));
        let ran = match result.completed {
            0 => "No step ran".to_owned(),
            1 => "Step 1 ran".to_owned(),
            completed => format!("Steps 1-{completed} ran"),
        };
        result.next = Some(format!(
            "{ran}. Continue by hand ({}, then {}).",
            remedies.view(),
            remedies.step(),
        ));
        Ok(Reply::Script(result, Some(detail)))
    }
}
