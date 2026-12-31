use std::path::{Path, PathBuf};

use eoka_protocol::{ApiList, ApiSpec};

use crate::script::library::{keep_in, key, names_another_site, site, EXTENSION};

pub fn directory() -> Result<PathBuf, String> {
    crate::operations::store::state_directory()
        .map(|state| state.join("apis"))
        .map_err(|error| format!("No API library: {error}"))
}

pub fn keep_spec_in(directory: &Path, spec: &ApiSpec) -> Result<String, String> {
    let yaml = serde_yaml::to_string(spec).map_err(|error| error.to_string())?;
    keep_in(directory, &spec.name, &yaml)
}

pub fn load_from(directory: &Path, name: &str) -> Result<Option<ApiSpec>, String> {
    let key = key(name)?;
    match std::fs::read_to_string(directory.join(format!("{key}.{EXTENSION}"))) {
        Ok(yaml) => serde_yaml::from_str(&yaml)
            .map(Some)
            .map_err(|error| format!("Kept API `{key}` does not parse: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Could not read kept API `{key}`: {error}")),
    }
}

pub fn kept_in(directory: &Path, wanted: impl Fn(&str) -> bool) -> impl Iterator<Item = ApiSpec> {
    texts_in(directory, wanted).filter_map(|(name, yaml)| spec(name, &yaml))
}

fn spec(name: String, yaml: &str) -> Option<ApiSpec> {
    let mut spec: ApiSpec = serde_yaml::from_str(yaml).ok()?;
    spec.name = name;
    Some(spec)
}

fn texts_in(
    directory: &Path,
    wanted: impl Fn(&str) -> bool,
) -> impl Iterator<Item = (String, String)> {
    let mut files: Vec<(String, PathBuf)> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_owned();
            wanted(&name).then_some((name, path))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|(name, path)| Some((name, std::fs::read_to_string(path).ok()?)))
}

pub fn list_in(directory: &Path, url: Option<&str>) -> ApiList {
    let wanted = url.map(site);
    let apis = texts_in(directory, |_| true)
        .filter(|(_, yaml)| {
            wanted
                .as_ref()
                .is_none_or(|wanted| !names_another_site(yaml, &["site"], wanted.as_deref()))
        })
        .filter_map(|(name, yaml)| spec(name, &yaml))
        .filter(|spec| {
            wanted
                .as_ref()
                .is_none_or(|wanted| wanted.is_some() && site(&spec.site) == *wanted)
        })
        .collect();
    ApiList { apis }
}

pub fn keep_spec(spec: &ApiSpec) -> Result<String, String> {
    keep_spec_in(&directory()?, spec)
}

pub fn load(name: &str) -> Result<ApiSpec, String> {
    let directory = directory()?;
    load_from(&directory, name)?.ok_or_else(|| {
        let kept: Vec<String> = list_in(&directory, None)
            .apis
            .into_iter()
            .map(|api| api.name)
            .collect();
        if kept.is_empty() {
            format!("No API named `{name}` is kept; none are. Compile one with api compile")
        } else {
            format!(
                "No API named `{name}` is kept; kept APIs: {}",
                kept.join(", ")
            )
        }
    })
}

pub fn existing(name: &str) -> Result<Option<ApiSpec>, String> {
    load_from(&directory()?, name)
}

pub fn list(url: Option<&str>) -> ApiList {
    directory().map_or_else(|_| ApiList::default(), |directory| list_in(&directory, url))
}
