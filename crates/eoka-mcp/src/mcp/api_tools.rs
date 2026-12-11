use eoka_protocol::{ApiEndpoint, ApiParam, ApiSpec};
use rmcp::model::{Tool, ToolAnnotations};
use serde_json::{json, Map, Value};

const LONGEST_NAME: usize = 64;

pub(super) struct ApiTool {
    pub(super) api: String,
    pub(super) endpoint: String,
    pub(super) tool: Tool,
}

pub(super) fn tools(taken: impl Fn(&str) -> bool) -> Vec<ApiTool> {
    eoka_server::api::library::list(None)
        .apis
        .iter()
        .flat_map(|spec| {
            spec.endpoints.iter().map(|(name, endpoint)| ApiTool {
                api: spec.name.clone(),
                endpoint: name.clone(),
                tool: tool(spec, name, endpoint),
            })
        })
        .filter(|api| api.tool.name.len() <= LONGEST_NAME && !taken(&api.tool.name))
        .collect()
}

pub(super) fn find(name: &str, taken: impl Fn(&str) -> bool) -> Option<ApiTool> {
    tools(taken).into_iter().find(|api| api.tool.name == name)
}

fn tool_name(api: &str, endpoint: &str) -> String {
    format!("{}_{endpoint}", api.replace('-', "_"))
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
        tool_name(&spec.name, name),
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
