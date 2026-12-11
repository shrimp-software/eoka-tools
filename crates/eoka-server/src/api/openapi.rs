use eoka_protocol::{
    ApiBody, ApiEndpoint, ApiLocation, ApiParam, ApiSpec, ApiToken, ApiTokenSource, ApiType,
};
use serde_json::{json, Map, Value};

pub fn document(spec: &ApiSpec) -> Value {
    let mut paths = Map::new();
    let mut schemes = Map::new();
    for (name, endpoint) in &spec.endpoints {
        let (server, path) = split(&spec.site, &endpoint.path);
        let method = endpoint.method.to_ascii_lowercase();
        let taken = paths
            .get(&path)
            .is_some_and(|item: &Value| item.get(&method).is_some());
        let key = if taken {
            format!("{path}#{name}")
        } else {
            path
        };
        let item = paths
            .entry(key)
            .or_insert_with(|| json!({}))
            .as_object_mut();
        let Some(item) = item else { continue };
        if let Some(server) = server {
            item.insert("servers".into(), json!([{ "url": server }]));
        }
        item.insert(method, operation(name, endpoint, &mut schemes));
    }
    let mut document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": spec.name,
            "version": "1",
            "description": format!(
                "Compiled by eoka from the JSON calls {} made. The site expects its cookies and the tokens below; `eoka api call {} ENDPOINT` sends them from the browser.",
                spec.page, spec.name
            ),
        },
        "servers": [{ "url": spec.site }],
        "paths": paths,
    });
    if !schemes.is_empty() {
        document["components"] = json!({ "securitySchemes": schemes });
    }
    document
}

fn split(site: &str, path: &str) -> (Option<String>, String) {
    match url::Url::parse(path) {
        Ok(url) if path.starts_with("http://") || path.starts_with("https://") => {
            let origin = url.origin().ascii_serialization();
            let rest = path.get(origin.len()..).unwrap_or("/");
            let rest = if rest.starts_with('/') {
                rest.to_owned()
            } else {
                format!("/{rest}")
            };
            ((origin != site).then_some(origin), rest)
        }
        _ => (None, path.to_owned()),
    }
}

fn operation(name: &str, endpoint: &ApiEndpoint, schemes: &mut Map<String, Value>) -> Value {
    let mut parameters: Vec<Value> = endpoint
        .params
        .iter()
        .filter(|(_, param)| param.location != ApiLocation::Body)
        .map(|(name, param)| parameter(name, param))
        .collect();
    parameters.extend(
        endpoint
            .headers
            .iter()
            .filter(|(header, _)| {
                !["accept", "content-type", "authorization"]
                    .iter()
                    .any(|ignored| header.eq_ignore_ascii_case(ignored))
            })
            .map(|(header, value)| {
                json!({
                    "name": header,
                    "in": "header",
                    "schema": { "type": "string", "default": value },
                })
            }),
    );
    let mut operation = json!({ "operationId": name, "summary": summary(name) });
    let mut security = Map::new();
    let mut body_tokens = Vec::new();
    for token in &endpoint.tokens {
        match token.location {
            ApiLocation::Header | ApiLocation::Query => {
                let scheme = scheme_name(token);
                schemes.insert(scheme.clone(), security_scheme(token));
                security.insert(scheme, json!([]));
            }
            ApiLocation::Path => parameters.push(json!({
                "name": token.name,
                "in": "path",
                "required": true,
                "description": source_text(token),
                "schema": { "type": "string" },
            })),
            ApiLocation::Body => body_tokens.push(token),
        }
    }
    if !parameters.is_empty() {
        operation["parameters"] = Value::Array(parameters);
    }
    if let Some(body) = endpoint.body {
        operation["requestBody"] = request_body(endpoint, body, &body_tokens);
    }
    operation["security"] = if security.is_empty() {
        json!([])
    } else {
        json!([security])
    };
    let mut ok = json!({ "description": "The site's answer." });
    if let Some(returns) = &endpoint.returns {
        ok["content"] = json!({ "application/json": { "schema": returns } });
    }
    operation["responses"] = json!({ "200": ok });
    operation
}

fn summary(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

fn parameter(name: &str, param: &ApiParam) -> Value {
    let location = match param.location {
        ApiLocation::Path => "path",
        ApiLocation::Query | ApiLocation::Body => "query",
        ApiLocation::Header => "header",
    };
    let mut parameter = json!({
        "name": name,
        "in": location,
        "schema": schema(param),
    });
    if param.required || param.location == ApiLocation::Path {
        parameter["required"] = json!(true);
    }
    if let Some(example) = &param.example {
        parameter["example"] = example.clone();
    }
    parameter
}

fn schema(param: &ApiParam) -> Value {
    let mut schema = json!({ "type": type_name(param.kind) });
    if let Some(default) = &param.default {
        schema["default"] = default.clone();
    }
    schema
}

fn type_name(kind: ApiType) -> &'static str {
    match kind {
        ApiType::String => "string",
        ApiType::Integer => "integer",
        ApiType::Number => "number",
        ApiType::Boolean => "boolean",
        ApiType::Object => "object",
        ApiType::Array => "array",
    }
}

fn request_body(endpoint: &ApiEndpoint, body: ApiBody, tokens: &[&ApiToken]) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for (name, param) in &endpoint.params {
        if param.location != ApiLocation::Body {
            continue;
        }
        let mut property = schema(param);
        if let Some(example) = &param.example {
            property["examples"] = json!([example]);
        }
        properties.insert(name.clone(), property);
        if param.required {
            required.push(json!(name));
        }
    }
    for token in tokens {
        properties.insert(
            token.name.clone(),
            json!({ "type": "string", "description": source_text(token) }),
        );
        required.push(json!(token.name));
    }
    let mut schema = json!({ "type": "object", "properties": properties });
    if !required.is_empty() {
        schema["required"] = Value::Array(required);
    }
    let media = match body {
        ApiBody::Json => "application/json",
        ApiBody::Form => "application/x-www-form-urlencoded",
    };
    json!({ "required": true, "content": { media: { "schema": schema } } })
}

fn scheme_name(token: &ApiToken) -> String {
    let location = match token.location {
        ApiLocation::Query => "query",
        _ => "header",
    };
    format!("{location}_{}", token.name)
}

fn security_scheme(token: &ApiToken) -> Value {
    if token.location == ApiLocation::Header
        && token.name.eq_ignore_ascii_case("authorization")
        && token.prefix.eq_ignore_ascii_case("bearer ")
    {
        return json!({
            "type": "http",
            "scheme": "bearer",
            "description": format!("Read from {}.", source(&token.from)),
        });
    }
    let description = source_text(token);
    let location = match token.location {
        ApiLocation::Query => "query",
        _ => "header",
    };
    json!({
        "type": "apiKey",
        "in": location,
        "name": token.name,
        "description": description,
    })
}

fn source(from: &ApiTokenSource) -> String {
    match from {
        ApiTokenSource::Cookie(name) => format!("the site's `{name}` cookie"),
        ApiTokenSource::Meta(name) => format!("the page's `<meta name=\"{name}\">` content"),
        ApiTokenSource::Input(name) => format!("the page's `<input name=\"{name}\">` value"),
        ApiTokenSource::Storage(name) => format!("the site's `{name}` storage key"),
    }
}

fn source_text(token: &ApiToken) -> String {
    let source = source(&token.from);
    if token.prefix.is_empty() {
        format!("Read from {source}.")
    } else {
        format!("`{}` followed by the value of {source}.", token.prefix)
    }
}
