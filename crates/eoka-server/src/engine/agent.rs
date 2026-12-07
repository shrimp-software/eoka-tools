use super::*;

pub(super) enum AgentCall {
    Observe(eoka_protocol::AgentObserveArgs),
    Step(eoka_protocol::AgentStepArgs),
}

impl Engine {
    pub(super) async fn handle_agent(&mut self, call: AgentCall) -> Answer {
        let state = self
            .state
            .as_ref()
            .ok_or_else(|| agent_error("Open a browser page first"))?;
        let page = state
            .current_tab()
            .ok_or_else(|| agent_error("Open a tab first"))?
            .page
            .clone();
        let mut result = match call {
            AgentCall::Observe(args) => {
                let observed = self.agent.observe(&state.browser, &page, args).await;
                return Reply::json(observed.map_err(|error| agent_error(&format!("{error:#}")))?);
            }
            AgentCall::Step(args) => self
                .agent
                .step_selected(&state.browser, state, &page, &self.operations, args)
                .await
                .map_err(|error| agent_error(&format!("{error:#}")))?,
        };
        let destination = result
            .observation
            .as_ref()
            .map(|observation| observation.tab_id.clone());
        if let (Some(id), Some(state)) = (destination, self.state.as_mut()) {
            if state.current_tab_id.as_deref() != Some(id.as_str()) {
                match state.attach_existing_tab(&id).await {
                    Ok(()) => {
                        if let Err(error) = self.sync_current_target_features().await {
                            eprintln!(
                                "[eoka] could not carry interception to the new tab: {error}"
                            );
                        }
                    }
                    Err(error) => {
                        result.observation_error =
                            Some(format!("Destination selection failed: {error}"));
                    }
                }
            }
        }
        Ok(Reply::Agent(result))
    }
}

fn agent_error(message: &str) -> ServerError {
    eoka_protocol::ErrorDetail::new("agent_error", message)
        .retryable(false)
        .into()
}
