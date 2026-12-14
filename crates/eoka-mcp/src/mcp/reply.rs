use eoka_protocol::{Answer, Response};
use rmcp::model::{CallToolResult, ContentBlock, ErrorData};
use serde_json::Value;

use super::blocked;
use super::error::internal;

const EXPECT_REQUIRED_HINT: &str = "Add expect with what the action should change, for example {\"kind\":\"url\",\"value\":\"/submit\",\"contains\":true}. If the result is unknown, use the click tool without expect.";
const EXPECT_SATISFIED_HINT: &str = "This expect was already true before the action, so it cannot prove the action worked. Use a condition that is false now, or omit expect if the result is unknown.";
const UNVERIFIED_NOTE: &str = "The action ran, but its result was not verified because no expect was given. Read the page with agent_observe to see what happened. Do not repeat the action unless the page shows it failed.";

pub(super) fn text_ok(text: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

pub(super) fn tool_error(text: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text)])
}

pub(super) fn unparsed(error: impl std::fmt::Display) -> CallToolResult {
    tool_error(format!("failed to deserialize parameters: {error}"))
}

pub(super) fn envelope(answer: Answer) -> Result<CallToolResult, ErrorData> {
    sent(Response::answered(answer))
}

pub(super) fn agent(cmd: &str, answer: Answer, explore: bool) -> Result<CallToolResult, ErrorData> {
    let response = Response::answered(answer);
    let explored = explore
        && response.data.as_ref().is_some_and(|data| {
            data["status"] == "outcome_unknown" && data["operation"]["dispatch_intent"] == true
        });
    match eoka_protocol::agent_text(cmd, &response) {
        Some(text) if response.ok || explored => text_ok(text),
        Some(text) => Ok(tool_error(text)),
        None => sent(response),
    }
}

pub(super) fn apis(answer: Answer) -> Result<CallToolResult, ErrorData> {
    let response = Response::answered(answer);
    let Some(data) = response.data.as_ref().filter(|_| response.ok) else {
        return sent(response);
    };
    let call = "call: the tool named <api>_<endpoint> with these params";
    if let Ok(compiled) = serde_json::from_value::<eoka_protocol::ApiCompileResult>(data.clone()) {
        let mut text = format!("kept API {}\n", compiled.kept);
        let warnings: String = compiled
            .warnings
            .iter()
            .map(|warning| format!("warning: {warning}\n"))
            .collect();
        text.push_str(&eoka_protocol::kept_apis_text(
            &eoka_protocol::ApiList {
                apis: vec![compiled.spec],
            },
            call,
        ));
        text.push_str(&warnings);
        return text_ok(text);
    }
    match serde_json::from_value::<eoka_protocol::ApiList>(data.clone()) {
        Ok(list) if list.apis.is_empty() => text_ok("no kept APIs"),
        Ok(list) => text_ok(eoka_protocol::kept_apis_text(&list, call)),
        Err(_) => sent(response),
    }
}

fn record_text(response: &Response) -> Option<String> {
    let data = response.data.as_ref()?;
    let record: eoka_protocol::OperationRecord = serde_json::from_value(data.clone()).ok()?;
    let mut text = eoka_protocol::action_text(record, response.error_detail.as_ref());
    if let Some(note) = data["note"].as_str() {
        text.push_str(note);
        text.push('\n');
    }
    Some(text)
}

fn error_text(response: &Response) -> Option<String> {
    if response.ok || response.data.is_some() {
        return None;
    }
    let Some(detail) = &response.error_detail else {
        return response.error.clone();
    };
    let mut text = detail.labelled();
    if let Some(hint) = &detail.hint {
        text.push_str("\nhint: ");
        text.push_str(hint);
    }
    if let Some(context) = &detail.context {
        if let Some(id) = &context.operation_id {
            text.push_str("\noperation ");
            text.push_str(id);
        }
        if let Some(id) = &context.download_id {
            text.push_str("\ndownload ");
            text.push_str(id);
        }
        match context.action_status {
            Some(eoka_protocol::ActionStatus::NotAttempted) => {
                text.push_str("\nthe action was not attempted");
            }
            Some(eoka_protocol::ActionStatus::MayHaveExecuted) => {
                text.push_str("\nthe action may have run");
            }
            None => {}
        }
        if let Some(page) = &context.page {
            text.push_str(&format!("\npage: {} | {}", page.title, page.url));
            for message in &page.messages {
                text.push_str("\n! ");
                text.push_str(message);
            }
        }
    }
    Some(text)
}

fn sent(response: Response) -> Result<CallToolResult, ErrorData> {
    let ok = response.ok;
    let text = match record_text(&response).or_else(|| error_text(&response)) {
        Some(text) => text,
        None => serde_json::to_string(&response).map_err(internal)?,
    };
    if ok {
        text_ok(text)
    } else {
        Ok(tool_error(text))
    }
}

fn data(response: Answer, page: Option<&eoka_server::eoka::Page>) -> Result<Value, CallToolResult> {
    let error = match eoka_server::state::catalog_result(response, page) {
        Ok(data) => return Ok(data),
        Err(error) => error,
    };
    if let Some(detail) = blocked::blocked_detail(&error) {
        return Err(blocked::refusal(detail));
    }
    let message = error.message.clone();
    Err(tool_error(
        error_text(&Response::answered(Err(error))).unwrap_or(message),
    ))
}

pub(super) fn unwrapped(
    response: Answer,
    page: Option<&eoka_server::eoka::Page>,
) -> Result<CallToolResult, ErrorData> {
    match data(response, page) {
        Ok(Value::String(text)) => text_ok(text),
        Ok(data) => text_ok(serde_json::to_string(&data).map_err(internal)?),
        Err(failed) => Ok(failed),
    }
}

pub(super) fn text(
    response: Answer,
    page: Option<&eoka_server::eoka::Page>,
) -> Result<CallToolResult, ErrorData> {
    match data(response, page) {
        Ok(data) => match data["text"].as_str() {
            Some(text) => text_ok(text),
            None => text_ok(serde_json::to_string(&data).map_err(internal)?),
        },
        Err(failed) => Ok(failed),
    }
}

pub(super) fn image(
    response: Answer,
    page: Option<&eoka_server::eoka::Page>,
) -> Result<CallToolResult, ErrorData> {
    let captured = match data(response, page) {
        Ok(captured) => captured,
        Err(failed) => return Ok(failed),
    };
    let png = captured["dataBase64"]
        .as_str()
        .ok_or_else(|| internal("the screenshot reply carries no image"))?;
    let elements = captured["elements"].as_str().unwrap_or_default();
    Ok(CallToolResult::success(vec![
        ContentBlock::image(png.to_owned(), "image/png"),
        ContentBlock::text(if elements.is_empty() {
            "No interactive elements found.".into()
        } else {
            elements.to_owned()
        }),
    ]))
}

pub(super) fn action(answer: Answer, unverified: bool) -> Result<CallToolResult, ErrorData> {
    let response = Response::answered(answer);
    sent(if unverified {
        as_unverified_success(response)
    } else {
        with_action_hint(response)
    })
}

pub(super) fn runs_unverified(cmd: &str, args: &Value) -> bool {
    matches!(cmd, "click" | "dblclick" | "key") && args["expect"].is_null()
}

fn as_unverified_success(mut response: Response) -> Response {
    let dispatched = response
        .data
        .as_ref()
        .is_some_and(|data| data["dispatch_intent"] == true && data["status"] == "outcome_unknown");
    if dispatched {
        response.ok = true;
        response.error = None;
        response.error_detail = None;
        if let Some(data) = response.data.as_mut() {
            data["note"] = Value::String(UNVERIFIED_NOTE.into());
        }
    }
    response
}

pub(super) fn new_operation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn action_hint(message: &str) -> Option<&'static str> {
    if message.contains("expectation_required") {
        Some(EXPECT_REQUIRED_HINT)
    } else if message.contains("expectation_already_satisfied") {
        Some(EXPECT_SATISFIED_HINT)
    } else {
        None
    }
}

fn with_action_hint(mut response: Response) -> Response {
    let Some(hint) = response.error.as_deref().and_then(action_hint) else {
        return response;
    };
    if let Some(error) = response.error.as_mut() {
        error.push(' ');
        error.push_str(hint);
    }
    if let Some(detail) = response.error_detail.as_mut() {
        detail.message.push(' ');
        detail.message.push_str(hint);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_operation_ids_are_uuids_the_server_accepts() {
        assert!(uuid::Uuid::parse_str(&new_operation_id()).is_ok());
        assert_ne!(new_operation_id(), new_operation_id());
    }

    #[test]
    fn expectation_errors_gain_a_usable_hint() {
        let mut response = eoka_protocol::Response::err("CDP error: expectation_required: x");
        response = with_action_hint(response);
        assert!(response.error.unwrap().contains("without expect"));
        let satisfied = with_action_hint(eoka_protocol::Response::err(
            "CDP error: expectation_already_satisfied: x",
        ));
        assert!(satisfied.error.unwrap().contains("already true"));
        let other = with_action_hint(eoka_protocol::Response::err("other"));
        assert_eq!(other.error.as_deref(), Some("other"));
    }

    #[test]
    fn only_clicks_and_keys_without_expect_run_unverified() {
        let bare = serde_json::json!({"target":"Join"});
        assert!(runs_unverified("click", &bare));
        assert!(runs_unverified("key", &bare));
        assert!(!runs_unverified("fill", &bare));
        let expected = serde_json::json!({"target":"Join","expect":{"kind":"document_ready"}});
        assert!(!runs_unverified("click", &expected));
    }

    #[test]
    fn only_a_dispatched_unknown_outcome_counts_as_unverified_success() {
        let response = |status: &str, dispatched: bool| {
            let mut response = eoka_protocol::Response::err("x");
            response.data = Some(serde_json::json!({"status":status,"dispatch_intent":dispatched}));
            as_unverified_success(response)
        };
        let unknown = response("outcome_unknown", true);
        assert!(unknown.ok);
        assert_eq!(unknown.data.unwrap()["status"], "outcome_unknown");
        assert!(!response("not_dispatched", false).ok);
        assert!(!response("outcome_unknown", false).ok);
    }

    #[expect(clippy::string_slice, reason = "indices come from find")]
    #[test]
    fn the_hint_example_is_a_valid_expectation() {
        let start = EXPECT_REQUIRED_HINT.find('{').unwrap();
        let end = EXPECT_REQUIRED_HINT.find('}').unwrap();
        let parsed: eoka_protocol::Expectation =
            serde_json::from_str(&EXPECT_REQUIRED_HINT[start..=end]).unwrap();
        assert!(matches!(
            parsed,
            eoka_protocol::Expectation::Url {
                matching: eoka_protocol::TextMatch::Contains,
                ..
            }
        ));
    }
}
