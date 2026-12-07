use serde_json::{json, Value};
use serde_yaml::{Mapping, Value as Yaml};

use super::locator;
use super::trace::{Step, StepKind};

pub struct SaveOptions {
    pub name: String,
    pub inline_values: bool,
    pub from_step: usize,
    pub allow_unstable: bool,
}

#[derive(Debug)]
pub struct Saved {
    pub yaml: String,
    pub steps: usize,
    pub url: String,
    pub params: Vec<String>,
    pub warnings: Vec<String>,
}

struct Param {
    name: String,
    value: String,
    description: String,
}

#[derive(Default)]
struct Params(Vec<Param>);

fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
        if slug.len() >= 32 {
            break;
        }
    }
    let slug = slug.trim_end_matches('_').to_owned();
    match slug.chars().next() {
        None => "value".into(),
        Some(first) if first.is_ascii_digit() => format!("field_{slug}"),
        Some(_) => slug,
    }
}

impl Params {
    fn bind(&mut self, hint: Option<String>, value: &str, description: String) -> String {
        let base = slug(hint.as_deref().unwrap_or_default());
        let mut name = base.clone();
        let mut suffix = 1;
        loop {
            match self.0.iter().find(|param| param.name == name) {
                Some(param) if param.value == value => return name,
                Some(_) => {
                    suffix += 1;
                    name = format!("{base}_{suffix}");
                }
                None => break,
            }
        }
        self.0.push(Param {
            name: name.clone(),
            value: value.into(),
            description,
        });
        name
    }
}

fn replace_exact(value: &mut Value, literal: &str, placeholder: &str) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                match child {
                    Value::String(text)
                        if text == literal && matches!(key.as_str(), "value" | "text") =>
                    {
                        *text = placeholder.into()
                    }
                    _ => replace_exact(child, literal, placeholder),
                }
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|child| replace_exact(child, literal, placeholder)),
        _ => {}
    }
}

fn tidy(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, field| {
                !(field.is_null()
                    || (matches!(key.as_str(), "exact" | "double" | "human") && *field == false)
                    || (key == "input_mode" && field == "sequential"))
            });
            map.values_mut().for_each(tidy);
        }
        Value::Array(items) => items.iter_mut().for_each(tidy),
        _ => {}
    }
}

fn yaml(value: &Value) -> Yaml {
    match value {
        Value::Object(map) => {
            let mut mapping = Mapping::new();
            let ordered = map
                .iter()
                .filter(|(key, _)| *key == "kind")
                .chain(map.iter().filter(|(key, _)| *key != "kind"));
            for (key, child) in ordered {
                mapping.insert(key.clone().into(), yaml(child));
            }
            Yaml::Mapping(mapping)
        }
        Value::Array(items) => Yaml::Sequence(items.iter().map(yaml).collect()),
        other => serde_yaml::to_value(other).unwrap_or(Yaml::Null),
    }
}

fn typed_value(action: &Value) -> Option<&'static str> {
    match action["kind"].as_str()? {
        "fill" => Some("value"),
        "type" => Some("text"),
        _ => None,
    }
}

fn perform(mut action: Value, mut options: Value, params: &mut Params, inline: bool) -> Value {
    if let Some(key) = typed_value(&action).filter(|_| !inline) {
        if let Some(literal) = action[key].as_str().map(str::to_owned) {
            let target = action.get("target").cloned().unwrap_or_default();
            let name = params.bind(
                locator::hint(&target),
                &literal,
                format!("Text entered into {}", locator::describe_value(&target)),
            );
            let placeholder = format!("${{{name}}}");
            action[key] = Value::String(placeholder.clone());
            if !literal.is_empty() {
                replace_exact(&mut options, &literal, &placeholder);
            }
        }
    }
    tidy(&mut action);
    tidy(&mut options);
    let mut perform = json!({ "action": action });
    if options
        .as_object()
        .is_some_and(|options| !options.is_empty())
    {
        perform["options"] = options;
    }
    json!({ "perform": perform })
}

pub fn unstable_steps(steps: &[Step], from_step: usize) -> Vec<String> {
    steps
        .iter()
        .enumerate()
        .skip(from_step.saturating_sub(1))
        .filter_map(|(index, step)| {
            step.unstable
                .as_ref()
                .map(|reason| format!("step {}: {reason}", index + 1))
        })
        .collect()
}

pub fn build(steps: &[Step], options: &SaveOptions) -> Result<Saved, String> {
    if options.from_step == 0 {
        return Err("--from-step counts from 1".into());
    }
    let selected = steps.get(options.from_step - 1..).unwrap_or_default();
    let Some(first) = selected.first() else {
        return Err(if steps.is_empty() {
            "Nothing is recorded in this session yet. Only verified `open` navigations and verified actions are recorded.".into()
        } else {
            format!(
                "--from-step {} is past the last recorded step ({})",
                options.from_step,
                steps.len()
            )
        });
    };
    let unstable = unstable_steps(steps, options.from_step);
    if !unstable.is_empty() && !options.allow_unstable {
        return Err(format!(
            "These steps have no replayable locator:\n  {}\nAct on them again with a live target (label:, role:<role>:<name>, placeholder:, css:) or `view` first and use its targets, then save again. --allow-unstable saves them anyway.",
            unstable.join("\n  ")
        ));
    }
    let (url, rest) = match &first.kind {
        StepKind::Goto { url } => (url.clone(), &selected[1..]),
        StepKind::Perform { .. } => (
            first.page_url.clone().ok_or_else(|| {
                format!(
                    "The page URL before step {} is unknown, so the script has no starting URL; save from an `open` step",
                    options.from_step
                )
            })?,
            selected,
        ),
    };
    let mut params = Params::default();
    let actions: Vec<Value> = rest
        .iter()
        .map(|step| match &step.kind {
            StepKind::Goto { url } => json!({ "goto": { "url": url } }),
            StepKind::Perform {
                action,
                options: step_options,
            } => perform(
                action.clone(),
                step_options.clone(),
                &mut params,
                options.inline_values,
            ),
        })
        .collect();
    let mut document = Mapping::new();
    document.insert("name".into(), options.name.clone().into());
    if !params.0.is_empty() {
        let mut declared = Mapping::new();
        for param in &params.0 {
            let mut definition = Mapping::new();
            definition.insert("required".into(), true.into());
            definition.insert("description".into(), param.description.clone().into());
            declared.insert(param.name.clone().into(), Yaml::Mapping(definition));
        }
        document.insert("params".into(), Yaml::Mapping(declared));
    }
    let mut target = Mapping::new();
    target.insert("url".into(), url.clone().into());
    document.insert("target".into(), Yaml::Mapping(target));
    document.insert("actions".into(), yaml(&Value::Array(actions)));
    let body =
        serde_yaml::to_string(&Yaml::Mapping(document)).map_err(|error| error.to_string())?;
    let yaml = format!(
        "# Recorded by `eoka script save`. Replay it in a session with `eoka script run FILE`,\n# or run it with eoka-runner.\n{body}"
    );
    Ok(Saved {
        yaml,
        steps: rest.len() + 1,
        url,
        params: params.0.into_iter().map(|param| param.name).collect(),
        warnings: unstable,
    })
}
