use std::path::{Path, PathBuf};

use eoka_protocol::{KeptScript, ScriptList};
use serde_yaml::{Mapping, Value as Yaml};

use unicode_normalization::UnicodeNormalization as _;

pub(crate) const EXTENSION: &str = "yaml";
const MAX_KEY: usize = 64;
const MAX_KEY_BYTES: usize = 200;
const WINDOWS_DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

pub fn directory() -> Result<PathBuf, String> {
    crate::operations::store::state_directory()
        .map(|state| state.join("scripts"))
        .map_err(|error| format!("No script library: {error}"))
}

pub fn key(name: &str) -> Result<String, String> {
    let mut key = String::new();
    for c in name.trim().nfc().flat_map(char::to_lowercase) {
        if key.len() + c.len_utf8() > MAX_KEY_BYTES {
            break;
        }
        if c.is_alphanumeric() {
            key.push(c);
        } else if !key.is_empty() && !key.ends_with('-') {
            key.push('-');
        }
        if key.chars().count() >= MAX_KEY {
            break;
        }
    }
    let key = key.trim_end_matches('-').to_owned();
    if key.is_empty() {
        return Err(format!(
            "`{name}` cannot name a kept script: use letters or digits"
        ));
    }
    if windows_device(&key) {
        return Ok(format!("{key}-script"));
    }
    Ok(key)
}

fn windows_device(key: &str) -> bool {
    let mut chars = key.chars();
    let port = chars.next_back();
    let stem = chars.as_str();
    WINDOWS_DEVICES.contains(&key)
        || ((stem == "com" || stem == "lpt")
            && port.is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³')))
}

pub(crate) fn site(url: &str) -> Option<String> {
    let host = url::Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").map(str::to_owned).unwrap_or(host))
}

fn entry(yaml: &str, key: &str) -> Option<Yaml> {
    let mut lines = yaml.split_inclusive('\n');
    let first = lines.find(|line| {
        line.strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    })?;
    let below = lines.take_while(|line| line.starts_with([' ', '-', '#', '\r', '\n']));
    let block: String = std::iter::once(first).chain(below).collect();
    let mut entry: Mapping = serde_yaml::from_str(&block).ok()?;
    entry.remove(key)
}

pub(crate) fn names_another_site(yaml: &str, address: &[&str], wanted: Option<&str>) -> bool {
    let Some((key, nested)) = address.split_first() else {
        return false;
    };
    let named = entry(yaml, key).and_then(|entry| {
        nested
            .iter()
            .try_fold(&entry, |value, key| value.get(*key))?
            .as_str()
            .and_then(site)
    });
    named.is_some_and(|named| Some(named.as_str()) != wanted)
}

fn text(document: &Mapping, key: &str) -> Option<String> {
    document.get(key)?.as_str().map(str::to_owned)
}

fn describe(name: String, yaml: &str) -> Option<KeptScript> {
    let document: Mapping = serde_yaml::from_str(yaml).ok()?;
    let url = document
        .get("target")
        .and_then(Yaml::as_mapping)
        .and_then(|target| text(target, "url"))?;
    let params = document
        .get("params")
        .and_then(Yaml::as_mapping)
        .map(|params| {
            params
                .iter()
                .filter(|(_, definition)| {
                    definition
                        .as_mapping()
                        .is_none_or(|definition| !definition.contains_key("default"))
                })
                .filter_map(|(param, _)| param.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let steps = 1 + document
        .get("actions")
        .and_then(Yaml::as_sequence)
        .map_or(0, Vec::len);
    Some(KeptScript {
        title: text(&document, "name").unwrap_or_else(|| name.clone()),
        name,
        url,
        steps,
        params,
    })
}

pub fn keep_in(directory: &Path, name: &str, yaml: &str) -> Result<String, String> {
    let key = key(name)?;
    let failed = |error: std::io::Error| {
        format!("Could not keep `{key}` in {}: {error}", directory.display())
    };
    std::fs::create_dir_all(directory)
        .and_then(|()| {
            crate::saved_state::write_private_atomic(
                &directory.join(format!("{key}.{EXTENSION}")),
                yaml.as_bytes(),
            )
        })
        .map_err(failed)?;
    Ok(key)
}

pub fn load_from(directory: &Path, name: &str) -> Result<String, String> {
    let key = key(name)?;
    std::fs::read_to_string(directory.join(format!("{key}.{EXTENSION}"))).map_err(|error| {
        match error.kind() {
            std::io::ErrorKind::NotFound => {
                let kept = names_in(directory);
                if kept.is_empty() {
                    format!("No script named `{key}` is kept; none are")
                } else {
                    format!(
                        "No script named `{key}` is kept; kept scripts: {}",
                        kept.join(", ")
                    )
                }
            }
            _ => format!("Could not read kept script `{key}`: {error}"),
        }
    })
}

pub(crate) fn names_in(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| kept_name(&entry.path()))
        .collect();
    names.sort();
    names
}

pub(crate) fn kept_name(path: &Path) -> Option<String> {
    (path.extension()? == EXTENSION).then(|| path.file_stem()?.to_str().map(str::to_owned))?
}

pub fn list_in(directory: &Path, url: Option<&str>) -> ScriptList {
    let wanted = url.map(site);
    let Ok(entries) = std::fs::read_dir(directory) else {
        return ScriptList::default();
    };
    let mut scripts: Vec<KeptScript> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let name = kept_name(&path)?;
            let yaml = std::fs::read_to_string(&path).ok()?;
            if wanted.as_ref().is_some_and(|wanted| {
                names_another_site(&yaml, &["target", "url"], wanted.as_deref())
            }) {
                return None;
            }
            describe(name, &yaml)
        })
        .filter(|script| {
            wanted
                .as_ref()
                .is_none_or(|wanted| wanted.is_some() && site(&script.url) == *wanted)
        })
        .collect();
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    ScriptList { scripts }
}

pub fn keep(name: &str, yaml: &str) -> Result<String, String> {
    keep_in(&directory()?, name, yaml)
}

pub fn load(name: &str) -> Result<String, String> {
    load_from(&directory()?, name)
}

pub fn list(url: Option<&str>) -> ScriptList {
    directory().map_or_else(
        |_| ScriptList::default(),
        |directory| list_in(&directory, url),
    )
}
