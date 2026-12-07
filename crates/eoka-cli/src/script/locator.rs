use eoka::{LocatorQuery, LocatorSpec};
use serde_json::Value;

pub fn describe(locator: &LocatorSpec) -> String {
    let query = match &locator.query {
        LocatorQuery::Role {
            role,
            name: Some(name),
            ..
        } => format!("role:{role}:{name}"),
        LocatorQuery::Role { role, .. } => format!("role:{role}"),
        LocatorQuery::Label { text, .. } => format!("label:{text}"),
        LocatorQuery::Placeholder { text } => format!("placeholder:{text}"),
        LocatorQuery::Text { text, .. } => format!("text:{text}"),
        LocatorQuery::Css { selector } => format!("css:{selector}"),
        LocatorQuery::BackendNode { id } => format!("backend node {id}"),
        LocatorQuery::Node { id } => format!("DOM node {id}"),
    };
    match locator.index {
        Some(index) => format!("{query} [match {}]", index + 1),
        None => query,
    }
}

pub fn describe_value(value: &Value) -> String {
    serde_json::from_value::<LocatorSpec>(value.clone())
        .map(|locator| describe(&locator))
        .unwrap_or_else(|_| value.to_string())
}

pub fn hint(value: &Value) -> Option<String> {
    let locator = serde_json::from_value::<LocatorSpec>(value.clone()).ok()?;
    match locator.query {
        LocatorQuery::Role {
            name: Some(name), ..
        } => Some(name),
        LocatorQuery::Role { role, .. } => Some(role),
        LocatorQuery::Label { text, .. }
        | LocatorQuery::Placeholder { text }
        | LocatorQuery::Text { text, .. } => Some(text),
        LocatorQuery::Css { selector } => Some(selector),
        LocatorQuery::BackendNode { .. } | LocatorQuery::Node { .. } => None,
    }
}

pub fn summary(action: &Value) -> (String, Option<String>) {
    let kind = action["kind"].as_str().unwrap_or("action").to_owned();
    let detail = match action.get("target") {
        Some(target) => Some(describe_value(target)),
        None => action
            .get("url")
            .or_else(|| action.get("key"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    (kind, detail)
}
