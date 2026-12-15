use std::path::{Path, PathBuf};

use eoka_protocol::{ApiList, ApiSpec};

use crate::script::library::{keep_in, key};

const EXTENSION: &str = "yaml";

pub fn directory() -> Result<PathBuf, String> {
    crate::operations::store::state_directory()
        .map(|state| state.join("apis"))
        .map_err(|error| format!("No API library: {error}"))
}

fn site(url: &str) -> Option<String> {
    let host = url::Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").map(str::to_owned).unwrap_or(host))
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

pub fn list_in(directory: &Path, url: Option<&str>) -> ApiList {
    let wanted = url.map(site);
    let Ok(entries) = std::fs::read_dir(directory) else {
        return ApiList::default();
    };
    let mut apis: Vec<ApiSpec> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            let mut spec: ApiSpec =
                serde_yaml::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            spec.name = path.file_stem()?.to_str()?.to_owned();
            Some(spec)
        })
        .filter(|spec| {
            wanted
                .as_ref()
                .is_none_or(|wanted| wanted.is_some() && site(&spec.site) == *wanted)
        })
        .collect();
    apis.sort_by(|a, b| a.name.cmp(&b.name));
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
