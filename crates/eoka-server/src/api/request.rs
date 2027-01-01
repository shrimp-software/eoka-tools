use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use eoka_protocol::{
    ApiBody, ApiEndpoint, ApiLocation, ApiPageKind, ApiParam, ApiSpec, ApiToken, ApiType,
};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::{json, Map, Value};

use crate::sync::lock;

#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
}

pub fn endpoint<'a>(spec: &'a ApiSpec, name: &str) -> Result<&'a ApiEndpoint, String> {
    spec.endpoints.get(name).ok_or_else(|| {
        format!(
            "API `{}` has no endpoint `{name}`; it has {}",
            spec.name,
            spec.endpoints
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

fn coerce(name: &str, param: &ApiParam, value: &Value) -> Result<Value, String> {
    let wrong = || format!("{name} must be {}", article(param.kind));
    match (param.kind, value) {
        (ApiType::Integer, Value::String(text)) => text
            .trim()
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| wrong()),
        (ApiType::Number, Value::String(text)) => text
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(wrong),
        (ApiType::Boolean, Value::String(text)) => match text.as_str() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(wrong()),
        },
        (ApiType::Object | ApiType::Array, Value::String(text)) => {
            serde_json::from_str(text).map_err(|_| wrong())
        }
        (ApiType::String, Value::Number(number)) => Ok(Value::String(number.to_string())),
        (ApiType::String, Value::Bool(flag)) => Ok(Value::String(flag.to_string())),
        (ApiType::Integer, Value::Number(number)) if !(number.is_i64() || number.is_u64()) => {
            Err(wrong())
        }
        (ApiType::Integer | ApiType::Number, Value::Number(_))
        | (ApiType::Boolean, Value::Bool(_))
        | (ApiType::Object, Value::Object(_))
        | (ApiType::Array, Value::Array(_))
        | (ApiType::String, Value::String(_))
        | (_, Value::Null) => Ok(value.clone()),
        _ => Err(wrong()),
    }
}

fn article(kind: ApiType) -> &'static str {
    match kind {
        ApiType::String => "a string",
        ApiType::Integer => "an integer",
        ApiType::Number => "a number",
        ApiType::Boolean => "true or false",
        ApiType::Object => "an object",
        ApiType::Array => "an array",
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn pairs(name: &str, value: &Value) -> Vec<(String, String)> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(|item| (name.to_owned(), text(item)))
            .collect(),
        single => vec![(name.to_owned(), text(single))],
    }
}

pub fn values(
    endpoint: &ApiEndpoint,
    args: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    if let Some(unknown) = args
        .keys()
        .find(|name| !endpoint.params.contains_key(*name))
    {
        return Err(format!(
            "Unknown param `{unknown}`; this endpoint takes {}",
            if endpoint.params.is_empty() {
                "none".to_owned()
            } else {
                endpoint
                    .params
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
    }
    let mut values = Map::new();
    for (name, param) in &endpoint.params {
        let value = match args.get(name).or(param.default.as_ref()) {
            Some(value) => coerce(name, param, value)?,
            None if param.required => return Err(format!("{name} is required")),
            None => continue,
        };
        values.insert(name.clone(), value);
    }
    Ok(values)
}

pub fn prepare(
    spec: &ApiSpec,
    endpoint: &ApiEndpoint,
    values: &Map<String, Value>,
    tokens: &[(&ApiToken, String)],
) -> Result<Prepared, String> {
    let mut path = endpoint.path.clone();
    let mut query: Vec<(String, String)> = Vec::new();
    let mut body = Map::new();
    let mut headers = endpoint.headers.clone();
    let mut put = |location: ApiLocation, name: &str, value: Value| match location {
        ApiLocation::Path => {
            path = path.replace(
                &format!("{{{name}}}"),
                &utf8_percent_encode(&text(&value), NON_ALPHANUMERIC).to_string(),
            );
        }
        ApiLocation::Query => query.extend(pairs(name, &value)),
        ApiLocation::Body => {
            body.insert(name.to_owned(), value);
        }
        ApiLocation::Header => {
            headers.insert(name.to_owned(), text(&value));
        }
    };
    for (name, value) in values {
        if let Some(param) = endpoint.params.get(name) {
            if !value.is_null() || param.location == ApiLocation::Body {
                put(param.location, name, value.clone());
            }
        }
    }
    for (token, value) in tokens {
        put(
            token.location,
            &token.name,
            Value::String(format!("{}{value}", token.prefix)),
        );
    }
    let mut url = if path.starts_with("http://") || path.starts_with("https://") {
        path
    } else {
        format!("{}{path}", spec.site)
    };
    if !query.is_empty() {
        url.push('?');
        url.push_str(
            &url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(query)
                .finish(),
        );
    }
    let body = match endpoint.body {
        Some(ApiBody::Json) => Some(Value::Object(body).to_string()),
        Some(ApiBody::Form) => Some(
            url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(body.iter().flat_map(|(name, value)| pairs(name, value)))
                .finish(),
        ),
        None => None,
    };
    Ok(Prepared {
        url,
        method: endpoint.method.clone(),
        headers,
        body,
    })
}

fn listed(data: &Value, pointer: Option<&str>) -> usize {
    pointer
        .and_then(|pointer| data.pointer(pointer))
        .or_else(|| super::schema::longest_list(data).and_then(|pointer| data.pointer(&pointer)))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

pub fn next(
    endpoint: &ApiEndpoint,
    values: &Map<String, Value>,
    data: &Value,
) -> Option<Map<String, Value>> {
    let paging = endpoint.pagination.as_ref()?;
    let param = endpoint.params.get(&paging.param)?;
    let value = match paging.kind {
        ApiPageKind::Cursor => {
            let cursor = data.pointer(paging.next.as_deref()?)?;
            match cursor {
                Value::String(text) if !text.is_empty() => {
                    coerce(&paging.param, param, cursor).ok()?
                }
                Value::Number(_) => coerce(&paging.param, param, cursor).ok()?,
                _ => return None,
            }
        }
        ApiPageKind::Page | ApiPageKind::Offset => {
            let count = listed(data, paging.next.as_deref());
            if count == 0 {
                return None;
            }
            let first = i64::from(paging.kind == ApiPageKind::Page);
            let current = values
                .get(&paging.param)
                .and_then(Value::as_i64)
                .unwrap_or(first);
            let step = if paging.kind == ApiPageKind::Page {
                1
            } else {
                count as i64
            };
            Value::from(current + step)
        }
    };
    let mut args: Map<String, Value> = values
        .iter()
        .filter(|(name, value)| {
            endpoint
                .params
                .get(*name)
                .is_some_and(|param| param.default.as_ref() != Some(*value))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    args.insert(paging.param.clone(), value);
    Some(args)
}

const MAX_WALKS: usize = 1000;

#[derive(Clone, Default)]
pub struct Walks(Arc<Mutex<HashMap<String, (Value, u64)>>>);

impl Walks {
    pub fn next(
        &self,
        api: &str,
        endpoint: &ApiEndpoint,
        values: &Map<String, Value>,
        data: &Value,
    ) -> Option<Map<String, Value>> {
        let args = next(endpoint, values, data)?;
        let paging = endpoint.pagination.as_ref()?;
        let mut walk = values.clone();
        let at = walk.remove(&paging.param).unwrap_or_default();
        if paging.kind == ApiPageKind::Cursor {
            return (args.get(&paging.param) != Some(&at)).then_some(args);
        }
        let Some(rows) = super::schema::rows(data) else {
            return Some(args);
        };
        let walk = json!([api, endpoint.path, walk]);
        let mut walks = lock(&self.0);
        if walks.len() >= MAX_WALKS {
            walks.clear();
        }
        let before = walks.insert(walk.to_string(), (at.clone(), rows));
        let repeats = before.is_some_and(|(page, seen)| page != at && seen == rows);
        (!repeats).then_some(args)
    }
}
