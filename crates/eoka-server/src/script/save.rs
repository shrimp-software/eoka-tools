use serde_json::{json, Value};
use serde_yaml::{Mapping, Value as Yaml};

use eoka_protocol::{ScriptDialog, ScriptSaveArgs, ScriptSaveResult, ScriptStep, ScriptStepKind};

use super::locator;
use crate::engine::blockers::Remedies;

pub const DEFAULT_NAME: &str = "Recorded flow";
const LEADING_KEYS: &[&str] = &["kind", "frame", "query", "url"];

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

fn replace_words(text: &str, literal: &str, placeholder: &str) -> String {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let parts: Vec<&str> = text.split(literal).collect();
    let mut result = String::new();
    let mut before = None;
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            let after = part.chars().next().or_else(|| {
                (index + 1 < parts.len())
                    .then(|| literal.chars().next())
                    .flatten()
            });
            let bounded = !word(before) && !word(after);
            result.push_str(if bounded { placeholder } else { literal });
            before = literal.chars().last();
        }
        result.push_str(part);
        before = part.chars().last().or(before);
    }
    result
}

fn replace_text(text: &mut String, literal: &str, placeholder: &str) {
    if text == literal {
        *text = placeholder.into();
    } else if literal.chars().count() >= 3 {
        *text = replace_words(text, literal, placeholder);
    }
}

fn replace_value(value: &mut Value, literal: &str, placeholder: &str) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                match child {
                    Value::String(text) if matches!(key.as_str(), "value" | "text") => {
                        replace_text(text, literal, placeholder);
                    }
                    _ => replace_value(child, literal, placeholder),
                }
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|child| replace_value(child, literal, placeholder)),
        _ => {}
    }
}

fn tidy(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, field| {
                !(field.is_null()
                    || (matches!(key.as_str(), "exact" | "double" | "human") && *field == false))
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
            let rank = |key: &str| {
                LEADING_KEYS
                    .iter()
                    .position(|leading| *leading == key)
                    .unwrap_or(LEADING_KEYS.len())
            };
            let mut ordered: Vec<_> = map.iter().collect();
            ordered.sort_by_key(|(key, _)| rank(key));
            for (key, child) in ordered {
                mapping.insert(key.clone().into(), yaml(child));
            }
            Yaml::Mapping(mapping)
        }
        Value::Array(items) => Yaml::Sequence(items.iter().map(yaml).collect()),
        other => serde_yaml::to_value(other).unwrap_or(Yaml::Null),
    }
}

const SECRET_PARTS: &[&str] = &[
    "token",
    "secret",
    "passw",
    "signature",
    "session",
    "apikey",
    "credential",
    "jwt",
    "nonce",
    "otp",
];
const SECRET_WORDS: &[&str] = &["code", "key", "sig", "sid", "auth", "pwd", "pass", "ticket"];

fn secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    SECRET_PARTS.iter().any(|part| lower.contains(part))
        || lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| SECRET_WORDS.contains(&word))
}

fn secret_pairs(pairs: &str, params: &mut Params, place: &str) -> String {
    pairs
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) if !value.is_empty() => {
                let decoded = |text: &str| {
                    url::form_urlencoded::parse(format!("x={text}").as_bytes())
                        .next()
                        .map(|(_, value)| value.into_owned())
                        .unwrap_or_default()
                };
                let key = decoded(name);
                if !secret_name(&key) {
                    return pair.to_owned();
                }
                let param = params.bind(
                    Some(key.clone()),
                    &decoded(value),
                    format!("The {key} value of a recorded URL's {place}"),
                );
                format!("{name}=${{{param}}}")
            }
            _ => pair.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn without_secrets(address: &str, params: &mut Params) -> String {
    let Some(mut parsed) = url::Url::parse(address).ok().filter(url::Url::has_host) else {
        return address.to_owned();
    };
    let password = parsed.password().map(|password| {
        let decoded = percent_encoding::percent_decode_str(password)
            .decode_utf8_lossy()
            .into_owned();
        params.bind(
            Some("url_password".into()),
            &decoded,
            format!("The password in {}'s URL", parsed.host_str().unwrap_or("a")),
        )
    });
    let query = parsed
        .query()
        .map(|query| secret_pairs(query, params, "query"));
    let fragment = parsed
        .fragment()
        .filter(|fragment| fragment.contains('='))
        .map(|fragment| secret_pairs(fragment, params, "fragment"));
    if password.is_some() {
        let _ = parsed.set_password(None);
    }
    parsed.set_query(None);
    if fragment.is_some() {
        parsed.set_fragment(None);
    }
    let mut text = parsed.to_string();
    if let Some(param) = password {
        let user_end = text
            .find("://")
            .map(|start| start + 3 + parsed.username().len())
            .unwrap_or_default();
        let at = if parsed.username().is_empty() {
            "@"
        } else {
            ""
        };
        text.insert_str(user_end, &format!(":${{{param}}}{at}"));
    }
    let hash = text.find('#');
    let (base, rest) = text.split_at(hash.unwrap_or(text.len()));
    let mut rebuilt = base.to_owned();
    if let Some(query) = query {
        rebuilt.push('?');
        rebuilt.push_str(&query);
    }
    rebuilt.push_str(rest);
    if let Some(fragment) = fragment {
        rebuilt.push('#');
        rebuilt.push_str(&fragment);
    }
    rebuilt
}

fn one_line(locator: &Value) -> Value {
    match serde_json::from_value::<eoka::LocatorSpec>(locator.clone()) {
        Ok(spec)
            if spec.frame_id.is_none()
                && spec.index.is_none()
                && spec.to_string().parse().ok().as_ref() == Some(&spec) =>
        {
            Value::String(spec.to_string())
        }
        _ => {
            let mut locator = locator.clone();
            tidy(&mut locator);
            locator
        }
    }
}

fn exploratory(step: &ScriptStep) -> bool {
    matches!(&step.kind, ScriptStepKind::Perform { options, .. } if step.unverified && options.get("expect").is_none_or(Value::is_null))
}

fn perform(step: &ScriptStep, params: &mut Params, inline: bool) -> Value {
    let ScriptStepKind::Perform {
        action,
        options,
        frame,
        fallback,
        row,
        dialog,
    } = &step.kind
    else {
        return Value::Null;
    };
    let (mut action, mut options) = (action.clone(), options.clone());
    if let Some(key) = super::trace::typed_key(&action).filter(|_| !inline) {
        if let Some(literal) = action[key].as_str().map(str::to_owned) {
            let target = action.get("target").cloned().unwrap_or_default();
            let name = params.bind(
                locator::hint(&target),
                &literal,
                format!("Text entered into {}", locator::describe_value(&target)),
            );
            action[key] = Value::String(format!("${{{name}}}"));
        }
    }
    tidy(&mut action);
    tidy(&mut options);
    let mut perform = json!({ "action": action });
    if let Some(frame) = frame {
        perform["frame"] = serde_json::to_value(frame).unwrap_or_default();
    }
    if !fallback.is_empty() {
        perform["fallback"] = fallback.iter().map(one_line).collect();
    }
    if !row.is_empty() {
        perform["row"] = json!(row);
    }
    if exploratory(step) {
        perform["exploratory"] = Value::Bool(true);
    }
    if let Some(dialog) = dialog {
        perform["dialog"] = match dialog {
            ScriptDialog::Prompt(text) if !inline => {
                let name = params.bind(
                    Some("prompt".into()),
                    text,
                    "Text entered into a prompt dialog".into(),
                );
                json!({ "prompt": format!("${{{name}}}") })
            }
            answer => serde_json::to_value(answer).unwrap_or_default(),
        };
    }
    if options
        .as_object()
        .is_some_and(|options| !options.is_empty())
    {
        perform["options"] = options;
    }
    json!({ "perform": perform })
}

pub fn unstable_steps(steps: &[ScriptStep], from_step: usize) -> Vec<String> {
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

fn inferred_steps(steps: &[ScriptStep], from_step: usize) -> Vec<String> {
    steps
        .iter()
        .enumerate()
        .skip(from_step.saturating_sub(1))
        .filter_map(|(index, step)| {
            let ScriptStepKind::Perform { options, .. } = &step.kind else {
                return None;
            };
            step.unverified.then(|| {
                let check = if exploratory(step) {
                    "it is saved as exploratory, so replay checks only that it was sent".to_owned()
                } else {
                    format!("replay checks that the URL contains {}", options["expect"]["value"])
                };
                format!(
                    "step {} ({}) ran without an expectation; {check}. Edit its expect to verify more.",
                    index + 1,
                    step.command
                )
            })
        })
        .collect()
}

fn positional_steps(steps: &[ScriptStep], from_step: usize) -> Vec<String> {
    steps
        .iter()
        .enumerate()
        .skip(from_step.saturating_sub(1))
        .filter(|(_, step)| step.unstable.is_none())
        .filter_map(|(index, step)| {
            let ScriptStepKind::Perform { action, row, .. } = &step.kind else {
                return None;
            };
            let picks = row.is_empty() && action["target"]["index"].is_u64();
            picks.then(|| {
                format!(
                    "step {} ({}) picks {} by its position, so replay acts on another one if the page gains, loses or reorders such controls. Act through a css: or label: target that matches only it to save it safely.",
                    index + 1,
                    step.command,
                    locator::describe_value(&action["target"])
                )
            })
        })
        .collect()
}

pub fn build(
    steps: &[ScriptStep],
    options: &ScriptSaveArgs,
    remedies: Remedies,
) -> Result<ScriptSaveResult, String> {
    let name = options
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_NAME.to_owned());
    if options.from_step == 0 {
        return Err(format!("{} counts from 1", remedies.option("from_step")));
    }
    let selected = steps.get(options.from_step - 1..).unwrap_or_default();
    let Some(first) = selected.first() else {
        return Err(if steps.is_empty() {
            "Nothing is recorded in this session yet. Every navigation and every action that succeeded is recorded.".into()
        } else {
            format!(
                "{} {} is past the last recorded step ({})",
                remedies.option("from_step"),
                options.from_step,
                steps.len()
            )
        });
    };
    let unstable = unstable_steps(steps, options.from_step);
    let inferred = inferred_steps(steps, options.from_step);
    if !unstable.is_empty() && !options.allow_unstable {
        return Err(format!(
            "These steps have no replayable locator:\n  {}\nAct on them again with a live target (label:, role:<role>:<name>, placeholder:, css:) or {} first and use its targets, then save again. {} saves them anyway.",
            unstable.join("\n  "),
            remedies.view(),
            remedies.option("allow_unstable"),
        ));
    }
    let (url, rest) = match &first.kind {
        ScriptStepKind::Goto { url } => (url.clone(), &selected[1..]),
        ScriptStepKind::Perform { .. } => (
            first.page_url.clone().ok_or_else(|| {
                format!(
                    "The page URL before step {} is unknown, so the script has no starting URL; save from a navigation step",
                    options.from_step
                )
            })?,
            selected,
        ),
    };
    let mut params = Params::default();
    let inline = options.inline_values;
    let url = if inline {
        url
    } else {
        without_secrets(&url, &mut params)
    };
    let mut actions: Vec<Value> = rest
        .iter()
        .map(|step| match &step.kind {
            ScriptStepKind::Goto { url } if !inline => {
                json!({ "goto": { "url": without_secrets(url, &mut params) } })
            }
            ScriptStepKind::Goto { url } => json!({ "goto": { "url": url } }),
            ScriptStepKind::Perform { .. } => perform(step, &mut params, inline),
        })
        .collect();
    if !inline {
        for action in &mut actions {
            for param in params.0.iter().filter(|param| !param.value.is_empty()) {
                let placeholder = format!("${{{}}}", param.name);
                if let Some(options) = action.pointer_mut("/perform/options") {
                    replace_value(options, &param.value, &placeholder);
                }
                for line in action
                    .pointer_mut("/perform/row")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if let Value::String(text) = line {
                        replace_text(text, &param.value, &placeholder);
                    }
                }
            }
        }
    }
    let mut document = Mapping::new();
    document.insert("name".into(), name.clone().into());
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
        "# Recorded by eoka script save. Replay it in a browser session with script run, or run it with eoka-runner.\n{body}"
    );
    Ok(ScriptSaveResult {
        yaml,
        name,
        url,
        steps: rest.len() + 1,
        params: params.0.into_iter().map(|param| param.name).collect(),
        warnings: unstable
            .into_iter()
            .map(|warning| format!("unstable {warning}"))
            .chain(positional_steps(steps, options.from_step))
            .chain(inferred)
            .collect(),
        kept: None,
    })
}
