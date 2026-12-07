use std::collections::VecDeque;

use eoka::{Action, ActionOptions, LocatorQuery, LocatorSpec};
use eoka_protocol::{AgentAction, AgentObservation, AgentStepArgs, Request, Response};
use eoka_server::operations::commands;
use eoka_server::target::{LivePattern, Target};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::locator;

pub const MAX_STEPS: usize = 500;
const MAX_VIEWS: usize = 16;
const MAX_CONTROLS: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Step {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
    #[serde(flatten)]
    pub kind: StepKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unstable: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum StepKind {
    Goto {
        url: String,
    },
    Perform {
        action: Value,
        #[serde(default)]
        options: Value,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Trace {
    pub steps: Vec<Step>,
    #[serde(default)]
    pub dropped: usize,
}

#[derive(Clone)]
struct Control {
    target: String,
    backend: Option<i64>,
    role: String,
    name: String,
    editable: bool,
}

struct View {
    id: String,
    controls: Vec<Control>,
}

#[derive(Clone, Copy)]
enum Field {
    Editable,
    Choice,
    Any,
}

#[derive(Default)]
pub struct Recorder {
    steps: VecDeque<Step>,
    dropped: usize,
    views: VecDeque<View>,
    url: Option<String>,
}

fn verified(response: &Response) -> bool {
    response.ok
        && response
            .data
            .as_ref()
            .and_then(|data| data.get("status"))
            .and_then(Value::as_str)
            == Some("verified_complete")
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn is_absolute(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn reference_id(target: &str) -> Option<i64> {
    target.rsplit_once(':')?.1.parse().ok()
}

fn spec(query: LocatorQuery, index: Option<usize>) -> LocatorSpec {
    LocatorSpec {
        query,
        frame_id: None,
        index,
    }
}

fn options_value(options: &ActionOptions) -> Value {
    let mut value = serde_json::to_value(options).unwrap_or_default();
    let defaults = serde_json::to_value(ActionOptions::default()).unwrap_or_default();
    if let Value::Object(map) = &mut value {
        map.retain(|key, field| !field.is_null() && defaults.get(key) != Some(field));
    }
    value
}

impl View {
    fn locate(&self, index: usize) -> (LocatorSpec, Option<String>) {
        let control = &self.controls[index];
        let name = squash(&control.name);
        let role = control.role.clone();
        if name.is_empty() {
            let peers: Vec<usize> = self
                .controls
                .iter()
                .enumerate()
                .filter(|(_, peer)| peer.role == control.role)
                .map(|(position, _)| position)
                .collect();
            let position = peers.iter().position(|peer| *peer == index).unwrap_or(0);
            let ambiguous = peers.len() > 1;
            let unstable = ambiguous.then(|| {
                format!(
                    "{} has no accessible name; replay would pick {role} number {} of {} by position",
                    control.target,
                    position + 1,
                    peers.len()
                )
            });
            let query = LocatorQuery::Role {
                role,
                name: None,
                exact: false,
            };
            return (spec(query, ambiguous.then_some(position)), unstable);
        }
        let needle = name.to_lowercase();
        let peers: Vec<usize> = self
            .controls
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
            exact: false,
        };
        (spec(query, (peers.len() > 1).then_some(position)), None)
    }
}

impl Recorder {
    pub fn trace(&self) -> Trace {
        Trace {
            steps: self.steps.iter().cloned().collect(),
            dropped: self.dropped,
        }
    }

    pub fn clear(&mut self) -> usize {
        let cleared = self.steps.len();
        self.steps.clear();
        self.dropped = 0;
        cleared
    }

    pub fn note(&mut self, request: &Request, response: &Response) -> bool {
        let step = verified(response).then(|| self.step(request)).flatten();
        let observation = match request {
            Request::AgentObserve(_) if response.ok => response.data.as_ref(),
            Request::AgentStep(_) => response
                .data
                .as_ref()
                .and_then(|data| data.get("observation")),
            _ => None,
        };
        let recorded = step.is_some();
        if let Some(step) = step {
            if self.steps.len() >= MAX_STEPS {
                self.steps.pop_front();
                self.dropped += 1;
            }
            self.steps.push_back(step);
        }
        if let Some(observation) = observation {
            self.remember(observation);
        }
        recorded
    }

    pub fn landed(&mut self, url: String) {
        if let Some(Step {
            kind: StepKind::Goto { url: requested },
            ..
        }) = self.steps.back_mut()
        {
            if !is_absolute(requested) {
                *requested = url.clone();
            }
        }
        self.url = Some(url);
    }

    pub fn remember(&mut self, observation: &Value) {
        let Ok(observation) = serde_json::from_value::<AgentObservation>(observation.clone())
        else {
            return;
        };
        if let Some(page) = &observation.page {
            self.url = Some(page.url.clone());
        }
        let controls = observation.controls.into_iter().map(|control| Control {
            backend: reference_id(&control.target),
            target: control.target,
            role: control.role,
            name: control.name,
            editable: control.editable,
        });
        if let Some(view) = self
            .views
            .iter_mut()
            .find(|view| view.id == observation.observation_id)
        {
            for control in controls {
                if view.controls.len() < MAX_CONTROLS
                    && !view
                        .controls
                        .iter()
                        .any(|known| known.target == control.target)
                {
                    view.controls.push(control);
                }
            }
            return;
        }
        if self.views.len() >= MAX_VIEWS {
            self.views.pop_front();
        }
        self.views.push_back(View {
            id: observation.observation_id,
            controls: controls.take(MAX_CONTROLS).collect(),
        });
    }

    fn step(&self, request: &Request) -> Option<Step> {
        match request {
            Request::Open(args) => Some(Step {
                command: "open".into(),
                page_url: self.url.clone(),
                kind: StepKind::Goto {
                    url: args.url.clone(),
                },
                unstable: None,
            }),
            Request::ActionPerform(args) => {
                Some(self.perform("action", &args.action, &args.options, Vec::new()))
            }
            Request::ActionCommand(envelope) => {
                let mut arguments = envelope.arguments.clone();
                if !arguments.is_object() {
                    arguments = serde_json::json!({});
                }
                self.command(&envelope.command, &arguments)
            }
            Request::AgentStep(args) => self.agent(args),
            convenience if convenience.is_convenience_action() => {
                self.command(convenience.cmd(), &convenience.args_json())
            }
            _ => None,
        }
    }

    fn command(&self, command: &str, arguments: &Value) -> Option<Step> {
        if command == "action_perform" || !commands::is_action(command) {
            return None;
        }
        let field = match command {
            "fill" => Field::Editable,
            "select" => Field::Choice,
            _ => Field::Any,
        };
        let mut reasons = Vec::new();
        let target = arguments["target"].as_str().map(|target| {
            let (locator, unstable) = self.resolve(field, target);
            reasons.extend(unstable);
            locator
        });
        let action = commands::action(command, arguments, target).ok()?;
        let options = commands::options(arguments).ok()?;
        Some(self.perform(command, &action, &options, reasons))
    }

    fn agent(&self, args: &AgentStepArgs) -> Option<Step> {
        let mut reasons = Vec::new();
        let mut target = |field: Field, target: &str| {
            let (locator, unstable) = self.resolve(field, target);
            reasons.extend(unstable);
            locator
        };
        let action = match &args.action {
            AgentAction::Click { target: t } => Action::Click {
                target: target(Field::Any, t),
                human: false,
                double: false,
            },
            AgentAction::Fill {
                target: t,
                text,
                input_mode,
            } => Action::Fill {
                target: target(Field::Editable, t),
                value: text.clone(),
                input_mode: *input_mode,
            },
            AgentAction::Type {
                target: t,
                text,
                input_mode,
            } => Action::Type {
                target: target(Field::Editable, t),
                text: text.clone(),
                input_mode: *input_mode,
            },
            AgentAction::Focus { target: t } => Action::Focus {
                target: target(Field::Any, t),
            },
            AgentAction::Select { target: t, value } => Action::SelectOption {
                target: target(Field::Choice, t),
                value: value.clone(),
            },
            AgentAction::Hover { target: t } => Action::Hover {
                target: target(Field::Any, t),
                human: false,
            },
            AgentAction::ScrollIntoView { target: t } => Action::ScrollIntoView {
                target: target(Field::Any, t),
            },
            AgentAction::PressKey { key } => Action::PressKey { key: key.clone() },
            AgentAction::Navigate { url } => Action::Navigate {
                url: url.clone(),
                referrer: None,
            },
            AgentAction::Back => Action::Back,
            AgentAction::Forward => Action::Forward,
        };
        let options = ActionOptions {
            destination: args.destination,
            timeout_ms: args.action_timeout_ms,
            expect: args.expect.clone(),
            ..Default::default()
        };
        Some(self.perform("step", &action, &options, reasons))
    }

    fn perform(
        &self,
        command: &str,
        action: &Action,
        options: &ActionOptions,
        mut reasons: Vec<String>,
    ) -> Step {
        let mut action = serde_json::to_value(action).unwrap_or_default();
        let mut options = options_value(options);
        self.stabilize(&mut action, &mut reasons);
        self.stabilize(&mut options, &mut reasons);
        Step {
            command: command.into(),
            page_url: self.url.clone(),
            kind: StepKind::Perform { action, options },
            unstable: (!reasons.is_empty()).then(|| reasons.join("; ")),
        }
    }

    fn resolve(&self, field: Field, target: &str) -> (LocatorSpec, Option<String>) {
        match Target::parse(target) {
            Target::Ref(reference) => self.reference(&reference),
            Target::Index(_) => (
                LocatorSpec::text(target),
                Some(format!("`{target}` is an observe index")),
            ),
            Target::Live(LivePattern::Text(text)) if !matches!(field, Field::Any) => {
                (self.named_field(field, &text), None)
            }
            Target::Live(_) => match commands::live_locator(target) {
                Ok(locator) => (locator, None),
                Err(error) => (LocatorSpec::text(target), Some(error.to_string())),
            },
        }
    }

    fn reference(&self, reference: &str) -> (LocatorSpec, Option<String>) {
        for view in self.views.iter().rev() {
            if let Some(index) = view
                .controls
                .iter()
                .position(|control| control.target == reference)
            {
                return view.locate(index);
            }
        }
        (
            spec(
                LocatorQuery::BackendNode {
                    id: reference_id(reference).unwrap_or_default(),
                },
                None,
            ),
            Some(format!(
                "`{reference}` was not in any `view` this session answered, so its role and name are unknown"
            )),
        )
    }

    fn backend(&self, id: i64) -> Option<(LocatorSpec, Option<String>)> {
        self.views.iter().rev().find_map(|view| {
            view.controls
                .iter()
                .position(|control| control.backend == Some(id))
                .map(|index| view.locate(index))
        })
    }

    fn named_field(&self, field: Field, text: &str) -> LocatorSpec {
        let wanted = squash(text).to_lowercase();
        let label = || {
            spec(
                LocatorQuery::Label {
                    text: text.into(),
                    exact: false,
                },
                None,
            )
        };
        let Some(view) = self.views.back() else {
            return label();
        };
        let fields: Vec<(usize, String)> = view
            .controls
            .iter()
            .enumerate()
            .filter(|(_, control)| match field {
                Field::Choice => matches!(control.role.as_str(), "combobox" | "listbox"),
                _ => control.editable,
            })
            .map(|(index, control)| (index, squash(&control.name).to_lowercase()))
            .filter(|(_, name)| !name.is_empty())
            .collect();
        let exact: Vec<usize> = fields
            .iter()
            .filter(|(_, name)| *name == wanted)
            .map(|(index, _)| *index)
            .collect();
        let matched: Vec<usize> = if exact.is_empty() {
            fields
                .iter()
                .filter(|(_, name)| name.contains(&wanted))
                .map(|(index, _)| *index)
                .collect()
        } else {
            exact
        };
        match matched.as_slice() {
            [index] => view.locate(*index).0,
            _ => label(),
        }
    }

    fn stabilize(&self, value: &mut Value, reasons: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                let kind = map
                    .get("query")
                    .and_then(|query| query.get("kind"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                match kind.as_deref() {
                    Some("backend_node") => {
                        let id = map["query"]["id"].as_i64().unwrap_or_default();
                        match self.backend(id) {
                            Some((locator, unstable)) => {
                                reasons.extend(unstable);
                                *value = serde_json::to_value(locator).unwrap_or_default();
                            }
                            None => reasons.push(format!(
                                "backend node {id} was not in any `view` this session answered"
                            )),
                        }
                        return;
                    }
                    Some("node") => {
                        reasons.push("a DOM node id cannot be replayed".into());
                        return;
                    }
                    Some(_) => {
                        if map.get("frame_id").is_some_and(|frame| !frame.is_null()) {
                            reasons.push(format!(
                                "{} names a frame id, which changes between page loads",
                                locator::describe_value(value)
                            ));
                        }
                        return;
                    }
                    None => {}
                }
                for child in map.values_mut() {
                    self.stabilize(child, reasons);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.stabilize(item, reasons);
                }
            }
            _ => {}
        }
    }
}
