mod compile;
pub mod library;
mod openapi;
mod request;
mod schema;
mod typescript;

pub use compile::{compile, Clues, Exchange};
pub use request::{endpoint, next, prepare, values, Prepared};

use eoka_protocol::{ApiExportFormat, ApiSpec, ApiTokenSource};

pub const CLUES_SCRIPT: &str = include_str!("clues.js");
pub const PAGE_TOKENS_SCRIPT: &str = include_str!("page_tokens.js");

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
