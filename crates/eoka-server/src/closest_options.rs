use std::time::Duration;

use eoka::{
    cdp::Session, Action, DispatchState, ErrorCode, LocatorQuery, LocatorSpec, OptionMatch, Page,
};
use eoka_protocol::ErrorDetail;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::time::Instant;

const SCRIPT: &str = include_str!("js/closest_options.js");
const BUDGET: Duration = Duration::from_millis(500);
const LISTED_BY_EOKA: usize = 20;
const LIMIT: usize = 10;

#[derive(Debug, Deserialize)]
pub(crate) struct Closest {
    missed: String,
    total: usize,
    similar: bool,
    options: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    label: String,
    value: Option<String>,
}

pub(crate) async fn find(
    page: &Page,
    action: &Action,
    error: &eoka::Error,
    deadline: Instant,
) -> Option<Closest> {
    let eoka::Detail::Action { receipt, .. } = error.detail() else {
        return None;
    };
    let refused = matches!(
        error.code(),
        ErrorCode::TargetUnavailable | ErrorCode::ActionTimeout
    );
    if !refused || receipt.dispatch != DispatchState::NotSent {
        return None;
    }
    tokio::time::timeout_at(deadline.min(Instant::now() + BUDGET), read(page, action))
        .await
        .ok()
        .flatten()
}

async fn read(page: &Page, action: &Action) -> Option<Closest> {
    let Action::Select { target, values, by } = action else {
        return None;
    };
    let frame = match &target.frame_id {
        Some(id) => Some(
            page.frames()
                .await
                .ok()?
                .into_iter()
                .find(|frame| frame.info.id == *id)?,
        ),
        None => None,
    };
    let (session, frame_id) = frame.as_ref().map_or_else(
        || (page.session(), page.target_id().as_str()),
        |frame| (frame.session(), frame.info.id.as_str()),
    );
    let (node, context) = tokio::join!(backend_node(page, target), world(session, frame_id));
    let (node, context) = (node?, context?);
    let select: Value = session
        .send(
            "DOM.resolveNode",
            &json!({ "backendNodeId": node, "executionContextId": context }),
        )
        .await
        .ok()?;
    let settings = json!({
        "wanted": values,
        "byValue": *by != OptionMatch::Label,
        "byLabel": *by != OptionMatch::Value || values.len() == 1,
        "longerThan": LISTED_BY_EOKA,
        "limit": LIMIT,
    });
    let mut reply: Value = session
        .send(
            "Runtime.callFunctionOn",
            &json!({
                "functionDeclaration": SCRIPT,
                "executionContextId": context,
                "arguments": [
                    { "value": settings },
                    { "objectId": select["object"]["objectId"] },
                ],
                "returnByValue": true,
            }),
        )
        .await
        .ok()?;
    serde_json::from_value(reply["result"]["value"].take()).ok()
}

async fn backend_node(page: &Page, target: &LocatorSpec) -> Option<i64> {
    if let LocatorQuery::BackendNode { id } = target.query {
        return Some(id.into());
    }
    let element = page.locator(target.clone()).element().await.ok()?;
    match element.locator("css:option").specification().within?.query {
        LocatorQuery::BackendNode { id } => Some(id.into()),
        _ => None,
    }
}

async fn world(session: &Session, frame_id: &str) -> Option<Value> {
    let mut world: Value = session
        .send(
            "Page.createIsolatedWorld",
            &json!({ "frameId": frame_id, "worldName": "eoka-options" }),
        )
        .await
        .ok()?;
    Some(world["executionContextId"].take())
}

pub(crate) fn name(mut detail: ErrorDetail, closest: Option<Closest>) -> ErrorDetail {
    let Some(closest) = closest else {
        return detail;
    };
    let reason = detail
        .message
        .rsplit_once("; options: ")
        .map_or(detail.message.as_str(), |(reason, _)| reason);
    let options: Vec<String> = closest
        .options
        .iter()
        .map(|choice| match &choice.value {
            Some(value) => format!("{:?} (value {value:?})", choice.label),
            None => format!("{:?}", choice.label),
        })
        .collect();
    let missed = format!("{:?}", closest.missed);
    let subject = if reason.contains(&missed) {
        String::new()
    } else {
        format!(": {missed}")
    };
    let listed = if closest.similar {
        format!("closest of {}", closest.total)
    } else {
        format!(
            "none is similar; first {} of {}",
            options.len(),
            closest.total
        )
    };
    detail.message = format!(
        "{reason}{subject}; {listed} options: {}",
        options.join(", ")
    );
    detail.hint = Some(
        "Retry with one of these options, or view the page filtered by the control's name or role to read them all."
            .to_owned(),
    );
    detail
}
