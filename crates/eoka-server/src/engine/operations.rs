use super::*;
use crate::operations::{commands, OperationManager};

impl Engine {
    pub fn operation_manager(&self) -> OperationManager {
        self.operations.clone()
    }

    pub(super) async fn handle_action(&mut self, cmd: &str, args: &Value) -> Answer {
        let args = &scope::with_operation_id(args);
        scope::nav_intercept(cmd, args).map_err(|error| {
            commands::failure(error, args["operation_id"].as_str().map(str::to_owned))
        })?;
        let script = self.reload_script(cmd, args).await;
        let answer = self.scope().perform(cmd, args, script).await;
        if let Ok(Reply::Action(record)) = &answer {
            let destination = record
                .receipt
                .as_ref()
                .filter(|_| record.status() == eoka_protocol::OperationStatus::VerifiedComplete)
                .and_then(|receipt| receipt.destination_target_id.as_ref())
                .map(|id| id.as_str().to_owned());
            if let Some(id) = destination {
                if let Err(error) = self.select_destination(&id).await {
                    eprintln!("[eoka] could not select the action's destination tab: {error}");
                }
            }
        }
        answer
    }

    pub(super) async fn action_batch(&mut self, batch: eoka_protocol::ActionBatchArgs) -> Answer {
        let mut records = Vec::new();
        for action in batch.actions {
            let args = serde_json::to_value(action)?;
            let answer = Box::pin(self.handle_action("action_perform", &args)).await;
            let verified = matches!(&answer, Ok(reply) if reply.failure().is_none());
            let record = match answer {
                Ok(reply) => reply.into_value()?,
                Err(error) => match error.data.as_ref().and_then(|data| data.result.clone()) {
                    Some(record) if record.get("id").is_some() => record,
                    _ => return Err(error),
                },
            };
            records.push(record);
            if !verified {
                break;
            }
        }
        Ok(Reply::Data(Value::Array(records)))
    }
}
