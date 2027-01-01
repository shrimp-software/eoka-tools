mod compile;
pub mod library;
mod openapi;
mod request;
mod schema;
mod typescript;

pub use compile::{compile, Clues, Exchange};
pub use request::{endpoint, next, prepare, values, Prepared, Walks};

use eoka_protocol::{ApiExportFormat, ApiSpec, ApiTokenSource};

pub const CLUES_SCRIPT: &str = include_str!("clues.js");

pub fn merged(mut kept: ApiSpec, fresh: ApiSpec) -> ApiSpec {
    if kept.site != fresh.site {
        return fresh;
    }
    kept.page = fresh.page;
    kept.endpoints.extend(fresh.endpoints);
    kept
}

pub fn export(name: &str, format: ApiExportFormat) -> Result<String, String> {
    library::load(name).map(|spec| render(&spec, format))
}

fn render(spec: &ApiSpec, format: ApiExportFormat) -> String {
    match format {
        ApiExportFormat::Openapi => {
            serde_json::to_string_pretty(&openapi::document(spec)).unwrap_or_default() + "\n"
        }
        ApiExportFormat::Typescript => typescript::module(spec),
    }
}

pub fn needs_page(source: &ApiTokenSource) -> bool {
    matches!(source, ApiTokenSource::Meta(_) | ApiTokenSource::Input(_))
}

pub fn page_token(html: &str, source: &ApiTokenSource) -> Option<String> {
    let (tag, keys, value_key, wanted) = match source {
        ApiTokenSource::Meta(name) => ("meta", &["name", "property"][..], "content", name),
        ApiTokenSource::Input(name) => ("input", &["name"][..], "value", name),
        _ => return None,
    };
    tags(html, tag).find_map(|attrs| {
        keys.iter()
            .any(|key| attrs.get(*key) == Some(wanted))
            .then(|| attrs.get(value_key).cloned().unwrap_or_default())
    })
}

fn tags<'a>(
    html: &'a str,
    tag: &'a str,
) -> impl Iterator<Item = std::collections::HashMap<String, String>> + 'a {
    html.split('<').skip(1).filter_map(move |chunk| {
        let (name, rest) =
            chunk.split_at(chunk.find(|c: char| c.is_whitespace() || c == '>' || c == '/')?);
        name.eq_ignore_ascii_case(tag).then(|| attributes(rest))
    })
}

fn attributes(mut rest: &str) -> std::collections::HashMap<String, String> {
    let mut found = std::collections::HashMap::new();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || rest.starts_with('>') {
            return found;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '>' || c == '/')
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        let after = after.trim_start();
        let (value, remaining) = match after.strip_prefix('=') {
            Some(after) => {
                let after = after.trim_start();
                let quoted = after
                    .strip_prefix('"')
                    .map(|body| (body, '"'))
                    .or_else(|| after.strip_prefix('\'').map(|body| (body, '\'')));
                if let Some((body, quote)) = quoted {
                    body.split_once(quote).unwrap_or((body, ""))
                } else {
                    after.split_at(
                        after
                            .find(|c: char| c.is_whitespace() || c == '>')
                            .unwrap_or(after.len()),
                    )
                }
            }
            None => ("", after),
        };
        found
            .entry(name.to_ascii_lowercase())
            .or_insert_with(|| decode_entities(value));
        rest = remaining;
    }
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once('&') {
        out.push_str(before);
        let decoded = tail
            .split_once(';')
            .filter(|(entity, _)| entity.len() <= 10)
            .and_then(|(entity, after)| Some((entity_char(entity)?, after)));
        if let Some((c, after)) = decoded {
            out.push(c);
            rest = after;
        } else {
            out.push('&');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

fn entity_char(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
            .and_then(char::from_u32),
    }
}

pub fn typed_values(steps: &[eoka_protocol::ScriptStep]) -> Vec<String> {
    steps
        .iter()
        .filter_map(|step| {
            let eoka_protocol::ScriptStepKind::Perform { action, .. } = &step.kind else {
                return None;
            };
            let key = crate::script::typed_key(action)?;
            action[key].as_str().map(str::to_owned)
        })
        .filter(|text| !text.is_empty())
        .collect()
}

#[cfg(test)]
mod tests;
