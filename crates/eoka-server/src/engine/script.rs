use super::*;
use crate::script::{Driver, Sent};

impl Driver for Engine {
    fn send(&mut self, request: Request) -> Sent<'_> {
        Box::pin(self.handle(request))
    }
}

impl Engine {
    pub(super) async fn script_run(&mut self, run: eoka_protocol::ScriptRunArgs) -> Response {
        let remedies = blockers::Remedies::new(Some(&self.session_name));
        if !(1..=eoka_protocol::SCRIPT_RUN_MAX_TIMEOUT_MS).contains(&run.timeout_ms) {
            return crate::script::refused(
                "invalid_input",
                format!(
                    "timeout_ms must be between 1 and {}",
                    eoka_protocol::SCRIPT_RUN_MAX_TIMEOUT_MS
                ),
            );
        }
        let plan = match crate::script::plan(&run.yaml, &run.params, remedies) {
            Ok(plan) => plan,
            Err(message) => return crate::script::refused("script_invalid", message),
        };
        self.operations.script().clear();
        let session = self.session_name.clone();
        let remedies = blockers::Remedies::new(Some(&session));
        let (result, detail) =
            Box::pin(crate::script::replay(&plan, self, run.timeout_ms, remedies)).await;
        Response::script_result(result, detail)
    }
}
