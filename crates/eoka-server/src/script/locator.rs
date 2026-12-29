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
        other => serde_json::to_string(other).unwrap_or_else(|_| "locator".into()),
    };
    match locator.index {
        Some(index) => format!("{query} [match {}]", index + 1),
        None => query,
    }
}

pub fn in_row(described: String, row: &[String]) -> String {
    if row.is_empty() {
        described
    } else {
        format!("{described} in the row {}", crate::row::describe(row))
    }
}

pub fn describe_value(value: &Value) -> String {
    serde_json::from_value::<LocatorSpec>(value.clone())
        .map_or_else(|_| value.to_string(), |locator| describe(&locator))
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
        _ => None,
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

#[derive(Debug, Clone)]
pub struct Control {
    pub frame: Option<String>,
    pub backend: i64,
    pub role: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Replayable {
    pub locator: LocatorSpec,
    pub unstable: Option<String>,
    pub fallback: Vec<LocatorSpec>,
    pub row: Vec<String>,
}

impl Replayable {
    pub fn live(locator: LocatorSpec) -> Self {
        Self {
            locator,
            unstable: None,
            fallback: Vec::new(),
            row: Vec::new(),
        }
    }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn spec(query: LocatorQuery, index: Option<usize>) -> LocatorSpec {
    let spec = LocatorSpec::new(query);
    match index {
        Some(index) => spec.nth(index),
        None => spec,
    }
}

pub fn replayable(controls: &[Control], backend: i64, target: &str) -> Replayable {
    let Some(index) = controls
        .iter()
        .position(|control| control.backend == backend)
    else {
        return Replayable {
            fallback: Vec::new(),
            row: Vec::new(),
            locator: spec(LocatorQuery::BackendNode { id: backend.into() }, None),
            unstable: Some(format!(
                "{target} is not a control in the page's accessibility tree, so its role and name are unknown"
            )),
        };
    };
    let control = &controls[index];
    let name = squash(&control.name);
    let role = control.role.clone();
    if name.is_empty() {
        let peers: Vec<usize> = controls
            .iter()
            .enumerate()
            .filter(|(_, peer)| peer.role == control.role)
            .map(|(position, _)| position)
            .collect();
        let position = peers.iter().position(|peer| *peer == index).unwrap_or(0);
        let ambiguous = peers.len() > 1;
        let unstable = ambiguous.then(|| {
            format!(
                "{target} has no accessible name; replay would pick {role} number {} of {} by position",
                position + 1,
                peers.len()
            )
        });
        let query = LocatorQuery::Role {
            role,
            name: None,
            matching: eoka::TextMatch::Contains,
        };
        return Replayable {
            locator: spec(query, ambiguous.then_some(position)),
            unstable,
            fallback: Vec::new(),
            row: Vec::new(),
        };
    }
    let needle = name.to_lowercase();
    let peers: Vec<usize> = controls
        .iter()
        .enumerate()
        .filter(|(_, peer)| {
            peer.role == control.role && squash(&peer.name).to_lowercase().contains(&needle)
        })
        .map(|(position, _)| position)
        .collect();
    let position = peers.iter().position(|peer| *peer == index).unwrap_or(0);
    let query = LocatorQuery::Role {
        role,
        name: Some(name),
        matching: eoka::TextMatch::Contains,
    };
    Replayable::live(spec(query, (peers.len() > 1).then_some(position)))
}
