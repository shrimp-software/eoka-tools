use std::path::Path;

use eoka_protocol::{ApiEndpoint, ApiParam, ApiSpec};
use eoka_server::api::library;
use rmcp::model::{Tool, ToolAnnotations};
use serde_json::{json, Map, Value};

const LONGEST_NAME: usize = 64;

pub(super) struct ApiTool {
    pub(super) api: String,
    pub(super) endpoint: String,
    pub(super) tool: Tool,
}

pub(super) fn tools(taken: impl Fn(&str) -> bool) -> Vec<ApiTool> {
    library::directory().map_or_else(
        |_| Vec::new(),
        |directory| tools_in(&directory, |_| true, taken).collect(),
    )
}

pub(super) fn find(name: &str, taken: impl Fn(&str) -> bool) -> Option<ApiTool> {
    find_in(&library::directory().ok()?, name, taken)
}

fn find_in(directory: &Path, name: &str, taken: impl Fn(&str) -> bool) -> Option<ApiTool> {
    tools_in(directory, |api| name.starts_with(&prefix(api)), taken)
        .find(|api| api.tool.name == name)
}

fn tools_in(
    directory: &Path,
    wanted: impl Fn(&str) -> bool,
    taken: impl Fn(&str) -> bool,
) -> impl Iterator<Item = ApiTool> {
    library::kept_in(directory, wanted)
        .flat_map(|spec| {
            spec.endpoints
                .iter()
                .map(|(name, endpoint)| ApiTool {
                    api: spec.name.clone(),
                    endpoint: name.clone(),
                    tool: tool(&spec, name, endpoint),
                })
                .collect::<Vec<_>>()
        })
        .filter(move |api| api.tool.name.len() <= LONGEST_NAME && !taken(&api.tool.name))
}

fn prefix(api: &str) -> String {
    format!("{}_", api.replace('-', "_"))
}

fn tool(spec: &ApiSpec, name: &str, endpoint: &ApiEndpoint) -> Tool {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for (param, details) in &endpoint.params {
        properties.insert(param.clone(), schema(details));
        if details.required {
            required.push(Value::String(param.clone()));
        }
    }
    let mut description = format!(
        "{} {}{} on {}, compiled from the site's own traffic. Calls the site's JSON API from the browser with its cookies, without rendering, and returns its response",
        endpoint.method,
        if endpoint.path.starts_with("http") { "" } else { &spec.site },
        endpoint.path,
        spec.site
    );
    if let Some(paging) = &endpoint.pagination {
        description.push_str(&format!(
            " plus `next`, the args for the next page (`{}` is the {})",
            paging.param,
            match paging.kind {
                eoka_protocol::ApiPageKind::Page => "page number",
                eoka_protocol::ApiPageKind::Offset => "offset",
                eoka_protocol::ApiPageKind::Cursor => "cursor",
            }
        ));
    }
    description.push('.');
    if let Some(returns) = &endpoint.returns {
        description.push_str(&format!(" Response shape: {}", shape(returns)));
    }
    let mut input =
        json!({"type": "object", "properties": properties, "additionalProperties": false});
    if !required.is_empty() {
        input["required"] = Value::Array(required);
    }
    let mut tool = Tool::new(
        format!("{}{name}", prefix(&spec.name)),
        description,
        rmcp::model::object(input),
    );
    let reads = endpoint.method == "GET";
    tool.annotations = Some(
        ToolAnnotations::new()
            .read_only(reads)
            .destructive(!reads)
            .open_world(true),
    );
    tool
}

fn schema(param: &ApiParam) -> Value {
    let mut schema = json!({"type": param.kind});
    let place = match param.location {
        eoka_protocol::ApiLocation::Path => "Path",
        eoka_protocol::ApiLocation::Query => "Query",
        eoka_protocol::ApiLocation::Body => "Body",
        eoka_protocol::ApiLocation::Header => "Header",
    };
    let mut description = format!("{place} param.");
    if let Some(default) = &param.default {
        schema["default"] = default.clone();
    }
    if let Some(example) = &param.example {
        description.push_str(&format!(" The page sent {example}."));
    }
    schema["description"] = Value::String(description);
    schema
}

fn shape(schema: &Value) -> String {
    match schema["type"].as_str() {
        Some("object") => {
            let fields: Vec<String> = schema["properties"]
                .as_object()
                .map(|properties| {
                    properties
                        .iter()
                        .map(|(name, child)| format!("{name}: {}", shape(child)))
                        .collect()
                })
                .unwrap_or_default();
            format!("{{{}}}", fields.join(", "))
        }
        Some("array") => format!("[{}]", shape(&schema["items"])),
        Some(kind) => kind.to_owned(),
        None => schema["type"]
            .as_array()
            .and_then(|kinds| kinds.first())
            .and_then(Value::as_str)
            .map_or_else(|| "any".to_owned(), |kind| format!("{kind}?")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keep(directory: &Path, api: &str, endpoints: &[&str]) {
        let endpoints: Map<String, Value> = endpoints
            .iter()
            .map(|name| {
                let endpoint = json!({"method": "GET", "path": format!("/{api}/{name}")});
                ((*name).to_owned(), endpoint)
            })
            .collect();
        let spec = json!({
            "name": "kept under another name",
            "site": "https://shop.test",
            "page": "https://shop.test/",
            "endpoints": endpoints,
        });
        std::fs::write(directory.join(format!("{api}.yaml")), spec.to_string()).unwrap();
    }

    fn found(directory: &Path, name: &str) -> Option<(String, String)> {
        find_in(directory, name, |name| name == "shop_taken").map(|api| (api.api, api.endpoint))
    }

    fn owned(api: &str, endpoint: &str) -> Option<(String, String)> {
        Some((api.to_owned(), endpoint.to_owned()))
    }

    #[test]
    fn a_call_reaches_the_tool_the_list_shows_under_that_name() {
        let directory = tempfile::tempdir().unwrap();
        let directory = directory.path();
        let long = "l".repeat(60);
        keep(directory, "shop", &["get_items", "eu_get_items", "taken"]);
        keep(directory, "shop-eu", &["get_items", "get_carts"]);
        keep(directory, "shop_eu", &["get_items", "get_orders"]);
        keep(directory, "shop-eu-get", &["items"]);
        keep(directory, "café", &["get_menü"]);
        keep(directory, &long, &["get", "gets"]);
        std::fs::write(directory.join("shop-us.yaml"), "endpoints: [").unwrap();
        std::fs::create_dir(directory.join("shop-de.yaml")).unwrap();
        std::fs::write(directory.join("shop-fr.txt"), "{}").unwrap();

        let listed: Vec<ApiTool> =
            tools_in(directory, |_| true, |name| name == "shop_taken").collect();
        assert_eq!(listed.len(), 9);
        for tool in &listed {
            let first = listed
                .iter()
                .find(|other| other.tool.name == tool.tool.name)
                .unwrap();
            let called = find_in(directory, &tool.tool.name, |_| false).unwrap();
            assert_eq!(
                (called.api, called.endpoint, called.tool),
                (
                    first.api.clone(),
                    first.endpoint.clone(),
                    first.tool.clone()
                )
            );
        }
        assert_eq!(
            found(directory, "shop_eu_get_items"),
            owned("shop", "eu_get_items")
        );
        assert_eq!(
            found(directory, "shop_eu_get_orders"),
            owned("shop_eu", "get_orders")
        );
        assert_eq!(
            found(directory, &format!("{long}_get")),
            owned(&long, "get")
        );
        for absent in [
            "shop_taken",
            "shop_us_get_items",
            "shop_de_get_items",
            "shop_fr_get_items",
            "shop-eu_get_items",
            "shop_",
            "shop",
            "",
            &format!("{long}_gets"),
        ] {
            assert_eq!(found(directory, absent), None, "{absent}");
        }
    }

    #[test]
    fn a_call_sees_apis_added_changed_and_removed_since_the_last_one() {
        let directory = tempfile::tempdir().unwrap();
        let library = directory.path().join("apis");
        assert_eq!(found(&library, "shop_get_items"), None);
        std::fs::create_dir(&library).unwrap();
        assert_eq!(found(&library, "shop_get_items"), None);
        keep(&library, "shop", &["get_items"]);
        assert_eq!(
            found(&library, "shop_get_items"),
            owned("shop", "get_items")
        );
        keep(&library, "shop", &["get_carts"]);
        assert_eq!(found(&library, "shop_get_items"), None);
        assert_eq!(
            found(&library, "shop_get_carts"),
            owned("shop", "get_carts")
        );
        std::fs::remove_file(library.join("shop.yaml")).unwrap();
        assert_eq!(found(&library, "shop_get_carts"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_call_does_not_read_the_other_kept_apis() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let directory = tempfile::tempdir().unwrap();
        keep(directory.path(), "shop", &["get_items"]);
        let other = directory.path().join("bank.yaml");
        let made = std::process::Command::new("mkfifo").arg(&other).status();
        assert!(made.unwrap().success());
        let read = Arc::new(AtomicBool::new(false));
        let writer = std::thread::spawn({
            let (other, read) = (other.clone(), read.clone());
            move || {
                let opened_by_a_reader = std::fs::OpenOptions::new().write(true).open(other);
                read.store(true, Ordering::SeqCst);
                drop(opened_by_a_reader);
            }
        });

        let called = found(directory.path(), "shop_get_items");
        let read_during_the_call = read.load(Ordering::SeqCst);
        if !read_during_the_call {
            drop(std::fs::File::open(&other).unwrap());
        }
        writer.join().unwrap();

        assert_eq!(called, owned("shop", "get_items"));
        assert!(!read_during_the_call, "the call read another kept API");
    }
}
