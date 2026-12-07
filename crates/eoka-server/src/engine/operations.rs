use super::*;
use crate::operations::{commands, OperationManager};

impl Engine {
    pub fn operation_manager(&self) -> OperationManager {
        self.operations.clone()
    }

    pub(super) async fn handle_action(&mut self, cmd: &str, args: &Value) -> Response {
        let args = &scope::with_operation_id(args);
        if let Err(error) = scope::nav_intercept(cmd, args) {
            return commands::failure(error, args["operation_id"].as_str().map(str::to_owned));
        }
        let script = self.reload_script(cmd, args).await;
        self.scope().perform(cmd, args, script).await
    }

    pub(super) async fn action_batch(&mut self, batch: eoka_protocol::ActionBatchArgs) -> Response {
        let mut records = Vec::new();
        for action in batch.actions {
            let args = match serde_json::to_value(action) {
                Ok(args) => args,
                Err(error) => {
                    return Response::coded(
                        eoka_protocol::DetailCode::Serialization,
                        error.to_string(),
                    )
                }
            };
            let response = Box::pin(self.handle_action("action_perform", &args)).await;
            let Some(record) = response
                .data
                .clone()
                .filter(|data| data.get("id").is_some())
            else {
                return response;
            };
            records.push(record);
            if !response.ok {
                break;
            }
        }
        Response::ok(Value::Array(records))
    }
}
