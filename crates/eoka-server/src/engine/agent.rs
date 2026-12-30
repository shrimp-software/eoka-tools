use super::*;

pub(super) enum AgentCall {
    Observe(eoka_protocol::AgentObserveArgs),
    Step(eoka_protocol::AgentStepArgs),
}

impl Engine {
    pub(super) async fn handle_agent(&mut self, call: AgentCall) -> Answer {
        let state = self.require_state()?;
        let page = state
            .current_tab()
            .ok_or_else(|| agent_error("Open a tab first"))?
            .page
            .clone();
        let mut result = match call {
            AgentCall::Observe(args) => {
                let observed = self.agent.observe(state, &page, args).await;
                return Reply::json(observed.map_err(observe_error)?);
            }
            AgentCall::Step(args) => self
                .agent
                .step_selected(state, state, &page, &self.operations, args)
                .await
                .map_err(|error| agent_error(&format!("{error:#}")))?,
        };
        let destination = result
            .observation
            .as_ref()
            .map(|observation| observation.tab_id.clone());
        if let Some(id) = destination {
            if let Err(error) = self.select_destination(&id).await {
                result.observation_error = Some(format!("Destination selection failed: {error}"));
            }
        }
        Ok(Reply::Agent(result))
    }
}

impl Engine {
    pub(super) async fn select_destination(&mut self, id: &str) -> anyhow::Result<()> {
        let Some(state) = self.state.as_mut() else {
            return Ok(());
        };
        if state.current_tab_id.as_deref() == Some(id) {
            return Ok(());
        }
        state.attach_existing_tab(id).await?;
        if let Err(error) = self.sync_current_target_features().await {
            eprintln!("[eoka] could not carry interception to the new tab: {error}");
        }
        Ok(())
    }
}

fn observe_error(error: anyhow::Error) -> ServerError {
    let message = format!("{error:#}");
    match error.downcast::<eoka::Error>() {
        Ok(error)
            if matches!(
                error.code(),
                eoka::ErrorCode::Unresponsive | eoka::ErrorCode::TargetClosed
            ) =>
        {
            error.into()
        }
        _ => agent_error(&message),
    }
}

fn agent_error(message: &str) -> ServerError {
    eoka_protocol::ErrorDetail::new("agent_error", message)
        .retryable(false)
        .into()
}
