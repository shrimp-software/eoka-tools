use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use eoka_protocol::{
    ApiBody, ApiEndpoint, ApiLocation, ApiPageKind, ApiPagination, ApiParam, ApiSpec, ApiToken,
    ApiTokenSource, ApiType,
};
use serde_json::{Map, Value};

use super::schema;

#[derive(Debug, Clone, Default)]
pub struct Exchange {
    pub method: String,
    pub url: String,
    pub resource_type: Option<String>,
    pub request_headers: Vec<(String, String)>,
    pub request_body: Option<String>,
    pub status: Option<u16>,
    pub response_mime: Option<String>,
    pub response_body: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Clues {
    pub page: String,
    pub typed: Vec<String>,
    pub cookies: Vec<(String, String)>,
    pub metas: Vec<(String, String)>,
    pub inputs: Vec<(String, String)>,
    pub storage: Vec<(String, String)>,
}

const SKIPPED_HEADERS: [&str; 10] = [
    "accept-encoding",
    "accept-language",
    "connection",
    "content-length",
    "cookie",
    "host",
    "origin",
    "priority",
    "referer",
    "user-agent",
];
const PAGE_KEYS: [&str; 5] = ["page", "p", "page_number", "pageNumber", "pageNum"];
const OFFSET_KEYS: [&str; 4] = ["offset", "start", "skip", "from"];
const SHORTEST_TOKEN: usize = 8;

struct Sample {
    query: Vec<(String, String)>,
    path: Vec<String>,
    body: Option<(ApiBody, Map<String, Value>)>,
    headers: Vec<(String, String)>,
    response: Option<Value>,
}

struct Group {
    method: String,
    base: String,
    segments: Vec<Segment>,
    operation: Option<String>,
    samples: Vec<Sample>,
}

#[derive(Clone, PartialEq, Eq)]
enum Segment {
    Fixed(String),
    Variable(String),
}

impl Segment {
    fn is_empty(&self) -> bool {
        matches!(self, Self::Fixed(text) if text.is_empty())
    }
}

pub fn compile(name: &str, exchanges: &[Exchange], clues: &Clues) -> (ApiSpec, Vec<String>) {
    let mut warnings = Vec::new();
    let page = url::Url::parse(&clues.page).ok();
    let site = page
        .as_ref()
        .map(|page| page.origin().ascii_serialization())
        .unwrap_or_default();
    let mut groups: Vec<Group> = Vec::new();
    let mut skipped = BTreeMap::<&str, usize>::new();
    for exchange in exchanges {
        let Some(url) = url::Url::parse(&exchange.url).ok() else {
            continue;
        };
        if !matches!(exchange.resource_type.as_deref(), Some("XHR" | "Fetch")) {
            continue;
        }
        if !page.as_ref().is_some_and(|page| same_site(page, &url)) {
            *skipped.entry("another site").or_default() += 1;
            continue;
        }
        if !exchange
            .status
            .is_some_and(|status| (200..300).contains(&status))
        {
            *skipped.entry("not a 2xx answer").or_default() += 1;
            continue;
        }
        let response = exchange
            .response_body
            .as_deref()
            .and_then(|body| serde_json::from_str::<Value>(body).ok());
        if response.is_none()
            && !exchange
                .response_mime
                .as_deref()
                .is_some_and(|mime| mime.contains("json"))
        {
            *skipped.entry("not JSON").or_default() += 1;
            continue;
        }
        let body = match request_body(exchange) {
            RequestBody::Empty => None,
            RequestBody::Fields(kind, fields) => Some((kind, fields)),
            RequestBody::Unreadable => {
                *skipped
                    .entry("a body that is neither JSON nor a form")
                    .or_default() += 1;
                continue;
            }
        };
        let base = if url.origin().ascii_serialization() == site {
            String::new()
        } else {
            url.origin().ascii_serialization()
        };
        let path: Vec<String> = url
            .path_segments()
            .map(|segments| segments.map(str::to_owned).collect())
            .unwrap_or_default();
        let segments = template(&path);
        let operation = body
            .as_ref()
            .and_then(|(_, fields)| fields.get("operationName"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let sample = Sample {
            query: url
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect(),
            path,
            body,
            headers: exchange
                .request_headers
                .iter()
                .filter(|(name, _)| kept_header(name))
                .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
                .collect(),
            response,
        };
        let method = exchange.method.to_ascii_uppercase();
        match groups.iter_mut().find(|group| {
            group.method == method
                && group.base == base
                && group.segments == segments
                && group.operation == operation
        }) {
            Some(group) => group.samples.push(sample),
            None => groups.push(Group {
                method,
                base,
                segments,
                operation,
                samples: vec![sample],
            }),
        }
    }
    for (reason, count) in skipped {
        warnings.push(format!(
            "Left out {count} request{} with {reason}",
            if count == 1 { "" } else { "s" }
        ));
    }
    let mut endpoints = BTreeMap::new();
    for group in &mut groups {
        rename_shared_path_params(group);
        let endpoint = endpoint(group, clues, &mut warnings);
        let mut name = tool_name(group);
        let stem = name.clone();
        let mut n = 2;
        while endpoints.contains_key(&name) {
            name = format!("{stem}_{n}");
            n += 1;
        }
        endpoints.insert(name, endpoint);
    }
    if endpoints.is_empty() {
        warnings.push(
            "No JSON calls to this site were captured; start network recording before doing the task"
                .into(),
        );
    }
    (
        ApiSpec {
            name: name.to_owned(),
            site,
            page: clues.page.clone(),
            endpoints,
        },
        warnings,
    )
}

fn decoded(segment: &str) -> String {
    percent_encoding::percent_decode_str(segment)
        .decode_utf8_lossy()
        .into_owned()
}

fn same_site(page: &url::Url, url: &url::Url) -> bool {
    let (Some(page), Some(host)) = (page.host_str(), url.host_str()) else {
        return false;
    };
    if page == host {
        return true;
    }
    let parent = |host: &str| -> String {
        let labels: Vec<&str> = host.rsplit('.').take(2).collect();
        labels.into_iter().rev().collect::<Vec<_>>().join(".")
    };
    page.parse::<std::net::IpAddr>().is_err() && parent(page) == parent(host)
}

fn kept_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !(SKIPPED_HEADERS.contains(&name.as_str())
        || name.starts_with("sec-")
        || name.starts_with("proxy-")
        || name.starts_with(':'))
}

enum RequestBody {
    Empty,
    Fields(ApiBody, Map<String, Value>),
    Unreadable,
}

fn request_body(exchange: &Exchange) -> RequestBody {
    let Some(text) = exchange
        .request_body
        .as_deref()
        .filter(|text| !text.is_empty())
    else {
        return RequestBody::Empty;
    };
    let content_type = exchange
        .request_headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.to_ascii_lowercase())
        .unwrap_or_default();
    if let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(text) {
        return RequestBody::Fields(ApiBody::Json, fields);
    }
    if content_type.contains("x-www-form-urlencoded") {
        let pairs: Vec<(String, String)> = url::form_urlencoded::parse(text.as_bytes())
            .into_owned()
            .collect();
        let repeated = repeated(std::iter::once(&pairs));
        let fields = grouped(&pairs, &repeated).into_iter().collect();
        return RequestBody::Fields(ApiBody::Form, fields);
    }
    RequestBody::Unreadable
}

fn id_like(segment: &str) -> bool {
    let digits = segment.chars().filter(char::is_ascii_digit).count();
    let letters = segment.chars().filter(char::is_ascii_alphabetic).count();
    let hexish = segment.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    (digits > 0 && digits + segment.matches('-').count() == segment.len())
        || (hexish && digits > 0 && segment.len() >= 8)
        || (segment.len() >= 16 && digits > 0 && letters > 0 && !segment.contains('.'))
}

fn singular(word: &str) -> String {
    let word = word
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_alphanumeric(), "_");
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    if word.ends_with("ss") {
        return word;
    }
    word.strip_suffix('s').map_or(word.clone(), str::to_owned)
}

fn template(path: &[String]) -> Vec<Segment> {
    let mut names = BTreeSet::new();
    path.iter()
        .enumerate()
        .map(|(i, segment)| {
            if !id_like(&decoded(segment)) {
                return Segment::Fixed(segment.clone());
            }
            let stem = i
                .checked_sub(1)
                .and_then(|before| path.get(before))
                .map(|before| decoded(before))
                .filter(|before| !before.is_empty() && !id_like(before))
                .map_or_else(
                    || "id".to_owned(),
                    |before| format!("{}_id", singular(&before)),
                );
            let mut name = stem.clone();
            let mut n = 2;
            while !names.insert(name.clone()) {
                name = format!("{stem}_{n}");
                n += 1;
            }
            Segment::Variable(name)
        })
        .collect()
}

fn rename_shared_path_params(group: &mut Group) {
    let mut taken: HashSet<String> = group
        .samples
        .iter()
        .flat_map(|sample| {
            let body = sample.body.iter().flat_map(|(_, body)| body.keys());
            sample.query.iter().map(|(name, _)| name).chain(body)
        })
        .cloned()
        .collect();
    for segment in &mut group.segments {
        if let Segment::Variable(name) = segment {
            while !taken.insert(name.clone()) {
                name.insert_str(0, "path_");
            }
        }
    }
}

fn ignored_segment(segment: &str) -> bool {
    let lower = segment.to_ascii_lowercase();
    matches!(lower.as_str(), "api" | "rest" | "graphql" | "json" | "ajax")
        || (lower.len() >= 2
            && lower.starts_with('v')
            && lower.chars().skip(1).all(|c| c.is_ascii_digit()))
}

fn snake(text: &str) -> String {
    let mut out = String::new();
    let mut previous_lower = false;
    for c in text.chars() {
        if c.is_ascii_uppercase() && previous_lower {
            out.push('_');
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        } else {
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            previous_lower = false;
        }
    }
    out.trim_matches('_').to_owned()
}

fn tool_name(group: &Group) -> String {
    if let Some(operation) = &group.operation {
        return snake(operation);
    }
    let mut words: Vec<String> = Vec::new();
    for (i, segment) in group.segments.iter().enumerate() {
        match segment {
            Segment::Fixed(text) if !ignored_segment(text) => {
                let text = &decoded(text);
                let before_variable =
                    matches!(group.segments.get(i + 1), Some(Segment::Variable(_)));
                let word = if before_variable {
                    singular(text)
                } else {
                    text.clone()
                };
                words.push(snake(&word));
            }
            _ => {}
        }
    }
    let ends_with_variable = matches!(
        group.segments.iter().rfind(|segment| !segment.is_empty()),
        Some(Segment::Variable(_))
    );
    let verb = match group.method.as_str() {
        "GET" if ends_with_variable => "get",
        "GET" => "",
        other => &other.to_ascii_lowercase(),
    };
    let mut name: Vec<String> = Vec::new();
    if !verb.is_empty() {
        name.push(verb.to_owned());
    }
    name.extend(words.into_iter().filter(|word| !word.is_empty()));
    if name.is_empty() {
        name.push(group.method.to_ascii_lowercase());
        name.push("root".into());
    }
    name.join("_")
}

fn path_text(group: &Group) -> String {
    let path: String = group
        .segments
        .iter()
        .map(|segment| match segment {
            Segment::Fixed(text) => format!("/{text}"),
            Segment::Variable(name) => format!("/{{{name}}}"),
        })
        .collect();
    let path = if path.is_empty() {
        "/".to_owned()
    } else {
        path
    };
    format!("{}{path}", group.base)
}

fn scalar(text: &str) -> Value {
    if let Ok(integer) = text.parse::<i64>() {
        if integer.to_string() == text {
            return Value::from(integer);
        }
    }
    match text {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => Value::String(text.to_owned()),
    }
}

fn kind_of(values: &[Value]) -> ApiType {
    let mut kinds = values
        .iter()
        .filter(|value| !value.is_null())
        .map(|value| match value {
            Value::Bool(_) => ApiType::Boolean,
            Value::Number(number) if number.is_i64() || number.is_u64() => ApiType::Integer,
            Value::Number(_) => ApiType::Number,
            Value::Array(_) => ApiType::Array,
            Value::Object(_) => ApiType::Object,
            Value::String(_) | Value::Null => ApiType::String,
        });
    let Some(first) = kinds.next() else {
        return ApiType::String;
    };
    kinds.fold(first, |kind, next| match (kind, next) {
        (a, b) if a == b => a,
        (ApiType::Integer, ApiType::Number) | (ApiType::Number, ApiType::Integer) => {
            ApiType::Number
        }
        _ => ApiType::String,
    })
}

fn token_source(value: &str, clues: &Clues) -> Option<(ApiTokenSource, String)> {
    let (prefix, token) = match value.split_once(' ') {
        Some((scheme, token)) if scheme.eq_ignore_ascii_case("bearer") => {
            (format!("{scheme} "), token)
        }
        _ => (String::new(), value),
    };
    if token.len() < SHORTEST_TOKEN || clues.typed.iter().any(|typed| typed == token) {
        return None;
    }
    let find = |pairs: &[(String, String)]| {
        pairs
            .iter()
            .find(|(_, candidate)| candidate == token)
            .map(|(name, _)| name.clone())
    };
    find(&clues.cookies)
        .map(ApiTokenSource::Cookie)
        .or_else(|| find(&clues.metas).map(ApiTokenSource::Meta))
        .or_else(|| find(&clues.inputs).map(ApiTokenSource::Input))
        .or_else(|| find(&clues.storage).map(ApiTokenSource::Storage))
        .map(|source| (source, prefix))
}

fn names_an_id(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "id" || lower.ends_with("_id") || (name.ends_with("Id") && name.len() > 2)
}

fn typed(value: &Value, clues: &Clues) -> bool {
    value
        .as_str()
        .is_some_and(|text| clues.typed.iter().any(|typed| typed == text))
}

fn repeated<'a>(sent: impl Iterator<Item = &'a Vec<(String, String)>>) -> HashSet<String> {
    sent.flat_map(|pairs| {
        let mut once = HashSet::new();
        pairs
            .iter()
            .filter(move |(name, _)| !once.insert(name))
            .map(|(name, _)| name.clone())
    })
    .collect()
}

fn grouped(pairs: &[(String, String)], repeated: &HashSet<String>) -> BTreeMap<String, Value> {
    let mut values = BTreeMap::new();
    for (name, text) in pairs {
        if repeated.contains(name) {
            if let Value::Array(items) = values
                .entry(name.clone())
                .or_insert_with(|| Value::Array(Vec::new()))
            {
                items.push(scalar(text));
            }
        } else {
            values.insert(name.clone(), scalar(text));
        }
    }
    values
}

fn sent_twice(group: &Group) -> impl Iterator<Item = &String> {
    let names: BTreeSet<&String> = group
        .samples
        .iter()
        .filter_map(|sample| Some((&sample.query, &sample.body.as_ref()?.1)))
        .flat_map(|(query, body)| {
            let queried = query.iter().map(|(name, _)| name);
            queried.filter(|name| body.contains_key(*name))
        })
        .collect();
    names.into_iter()
}

fn listed(value: &Value) -> Value {
    match value {
        Value::Array(_) => value.clone(),
        single => Value::Array(vec![single.clone()]),
    }
}

struct Field {
    location: ApiLocation,
    values: Vec<Option<Value>>,
}

fn fields(group: &Group) -> BTreeMap<String, Field> {
    let mut fields: BTreeMap<String, Field> = BTreeMap::new();
    let count = group.samples.len();
    let repeated_in_query = repeated(group.samples.iter().map(|sample| &sample.query));
    let repeated_in_form: HashSet<&String> = group
        .samples
        .iter()
        .filter_map(|sample| sample.body.as_ref())
        .flat_map(|(_, body)| body.iter())
        .filter(|(_, value)| value.is_array())
        .map(|(name, _)| name)
        .collect();
    let mut put = |name: &str, location: ApiLocation, index: usize, value: Value| {
        let field = fields.entry(name.to_owned()).or_insert_with(|| Field {
            location,
            values: vec![None; count],
        });
        if let Some(slot) = field.values.get_mut(index) {
            *slot = Some(value);
        }
    };
    for (index, sample) in group.samples.iter().enumerate() {
        for (position, segment) in group.segments.iter().enumerate() {
            if let (Segment::Variable(name), Some(text)) = (segment, sample.path.get(position)) {
                put(name, ApiLocation::Path, index, scalar(&decoded(text)));
            }
        }
        for (name, value) in grouped(&sample.query, &repeated_in_query) {
            put(&name, ApiLocation::Query, index, value);
        }
        if let Some((kind, body)) = &sample.body {
            for (name, value) in body {
                let value = if *kind == ApiBody::Form && repeated_in_form.contains(name) {
                    listed(value)
                } else {
                    value.clone()
                };
                if !sample.query.iter().any(|(queried, _)| queried == name) {
                    put(name, ApiLocation::Body, index, value);
                }
            }
        }
    }
    fields
}

fn endpoint(group: &Group, clues: &Clues, warnings: &mut Vec<String>) -> ApiEndpoint {
    let path = path_text(group);
    let mut endpoint = ApiEndpoint {
        method: group.method.clone(),
        path: path.clone(),
        body: group
            .samples
            .iter()
            .find_map(|sample| sample.body.as_ref().map(|(kind, _)| *kind)),
        ..ApiEndpoint::default()
    };
    for (name, value) in headers(group, clues, &path, warnings, &mut endpoint.tokens) {
        endpoint.headers.insert(name, value);
    }
    let responses: Vec<Option<&Value>> =
        group.samples.iter().map(|s| s.response.as_ref()).collect();
    let mut cursor: Option<(String, String)> = None;
    let fields = fields(group);
    warnings.extend(sent_twice(group).map(|name| {
        format!(
            "{} {path}: {name} is both a query param and a body field; a call sends only the query param",
            group.method
        )
    }));
    let first_seen = first_appearances(cursor_candidates(&fields), &responses);
    for (name, field) in fields {
        let present: Vec<Value> = field.values.iter().flatten().cloned().collect();
        let constant = present.windows(2).all(|pair| pair[0] == pair[1]);
        let first = present.first().cloned();
        if let Some(text) = first.as_ref().and_then(Value::as_str).filter(|_| constant) {
            if field.location != ApiLocation::Path {
                if let Some((from, prefix)) = token_source(text, clues) {
                    endpoint.tokens.push(ApiToken {
                        location: field.location,
                        name,
                        from,
                        prefix,
                    });
                    continue;
                }
            }
        }
        if cursor.is_none() && field.location != ApiLocation::Path {
            if let Some(pointer) = cursor_pointer(&name, &field.values, &responses, &first_seen) {
                cursor = Some((name.clone(), pointer));
            }
        }
        let paging = cursor.as_ref().is_some_and(|(param, _)| *param == name);
        let required = field.location == ApiLocation::Path
            || present.iter().any(|value| typed(value, clues))
            || (!paging && names_an_id(&name));
        let always = present.len() == field.values.len();
        let first = if paging {
            first.as_ref().map(stringly)
        } else {
            first
        };
        let mut param = ApiParam {
            location: field.location,
            kind: if paging {
                ApiType::String
            } else {
                kind_of(&present)
            },
            required,
            default: None,
            example: None,
        };
        if !present.iter().any(|value| typed(value, clues)) {
            if !required && always && !paging {
                param.default = first;
            } else {
                param.example = first;
            }
        }
        endpoint.params.insert(name, param);
    }
    endpoint.pagination = cursor
        .map(|(param, next)| ApiPagination {
            kind: ApiPageKind::Cursor,
            param,
            next: Some(next),
        })
        .or_else(|| numbered(&endpoint.params, &responses));
    let bodies: Vec<&Value> = responses.iter().flatten().copied().collect();
    if !bodies.is_empty() {
        endpoint.returns = Some(schema::infer(&bodies));
    }
    endpoint
}

fn headers(
    group: &Group,
    clues: &Clues,
    path: &str,
    warnings: &mut Vec<String>,
    tokens: &mut Vec<ApiToken>,
) -> BTreeMap<String, String> {
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for sample in &group.samples {
        for (name, value) in &sample.headers {
            seen.entry(name.clone()).or_default().push(value.clone());
        }
    }
    let mut constant = BTreeMap::new();
    for (name, values) in seen {
        let Some(last) = values.last().cloned() else {
            continue;
        };
        if let Some((from, prefix)) = token_source(&last, clues) {
            tokens.push(ApiToken {
                location: ApiLocation::Header,
                name,
                from,
                prefix,
            });
            continue;
        }
        if values.iter().any(|value| *value != last) {
            warnings.push(format!(
                "{} {path}: header {name} changed between calls and was not traced; its last value is sent",
                group.method
            ));
        } else if last.len() >= 24 && name != "content-type" && name != "accept" {
            warnings.push(format!(
                "{} {path}: header {name} looks like a token but was not found in a cookie, meta tag, input or storage; its captured value is sent",
                group.method
            ));
        }
        constant.insert(name, last);
    }
    constant
}

struct Appearance {
    response: usize,
    pointer: String,
}

fn cursor_candidates(fields: &BTreeMap<String, Field>) -> HashSet<String> {
    fields
        .values()
        .filter(|field| field.location != ApiLocation::Path)
        .flat_map(|field| field.values.iter().flatten())
        .filter_map(cursor_text)
        .collect()
}

fn cursor_text(value: &Value) -> Option<String> {
    match stringly(value) {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn names_a_cursor(pointer: &str, param: &str) -> bool {
    let key = pointer.rsplit('/').next().unwrap_or_default();
    let lower = key.to_ascii_lowercase();
    lower.contains("scroll")
        || (key != param
            && ["next", "cursor", "continu"]
                .iter()
                .any(|word| lower.contains(word)))
}

fn cursor_pointer(
    param: &str,
    values: &[Option<Value>],
    responses: &[Option<&Value>],
    first_seen: &HashMap<String, Appearance>,
) -> Option<String> {
    values.iter().enumerate().find_map(|(index, value)| {
        let wanted = value.as_ref().and_then(cursor_text)?;
        let handed_out_again = |pointer: &str| {
            !names_a_cursor(pointer, param)
                && responses
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|answer| answer.pointer(pointer))
                    .and_then(cursor_text)
                    .is_some_and(|text| text == wanted)
        };
        first_seen
            .get(&wanted)
            .filter(|seen| seen.response < index && !handed_out_again(&seen.pointer))
            .map(|seen| seen.pointer.clone())
    })
}

fn first_appearances(
    mut unseen: HashSet<String>,
    responses: &[Option<&Value>],
) -> HashMap<String, Appearance> {
    let mut first_seen = HashMap::new();
    for (response, body) in responses.iter().enumerate() {
        if unseen.is_empty() {
            break;
        }
        if let Some(body) = body {
            each_leaf(body, &mut Vec::new(), &mut |text, keys| {
                if let Some(text) = unseen.take(text) {
                    let pointer = keys.iter().map(|key| format!("/{}", escape(key))).collect();
                    first_seen.insert(text, Appearance { response, pointer });
                }
            });
        }
    }
    first_seen
}

fn stringly(value: &Value) -> Value {
    match value {
        Value::Number(number) => Value::String(number.to_string()),
        other => other.clone(),
    }
}

fn each_leaf<'a>(value: &'a Value, keys: &mut Vec<&'a str>, visit: &mut impl FnMut(&str, &[&str])) {
    match value {
        Value::String(text) => visit(text, keys),
        Value::Number(number) => visit(&number.to_string(), keys),
        Value::Object(map) => {
            for (key, child) in map {
                keys.push(key);
                each_leaf(child, keys, visit);
                keys.pop();
            }
        }
        _ => {}
    }
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn numbered(
    params: &BTreeMap<String, ApiParam>,
    responses: &[Option<&Value>],
) -> Option<ApiPagination> {
    let integer = |key: &&str| {
        params.get(*key).is_some_and(|param| {
            param.kind == ApiType::Integer && param.location != ApiLocation::Path
        })
    };
    let (kind, param) = [
        (ApiPageKind::Page, &PAGE_KEYS[..]),
        (ApiPageKind::Offset, &OFFSET_KEYS[..]),
    ]
    .into_iter()
    .find_map(|(kind, keys)| Some((kind, keys.iter().copied().find(integer)?)))?;
    let sizes: Vec<usize> = params
        .iter()
        .filter(|(name, field)| *name != param && field.location != ApiLocation::Path)
        .filter_map(|(_, field)| field.default.as_ref().or(field.example.as_ref()))
        .filter_map(Value::as_u64)
        .filter_map(|size| usize::try_from(size).ok())
        .collect();
    let answers: Vec<&Value> = responses.iter().flatten().copied().collect();
    Some(ApiPagination {
        kind,
        param: param.to_owned(),
        next: schema::paged_list(&answers, &sizes),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn searched_pointer(values: &[Option<Value>], responses: &[Option<&Value>]) -> Option<String> {
        for (index, value) in values.iter().enumerate() {
            let Some(Value::String(wanted)) = value.as_ref().map(stringly) else {
                continue;
            };
            let Some(pointer) = responses
                .iter()
                .take(index)
                .flatten()
                .find_map(|response| find_pointer(response, &wanted, String::new()))
            else {
                continue;
            };
            let answered = responses[index].and_then(|answer| answer.pointer(&pointer));
            if answered.map(stringly) != Some(Value::String(wanted)) {
                return Some(pointer);
            }
        }
        None
    }

    fn find_pointer(value: &Value, wanted: &str, at: String) -> Option<String> {
        match value {
            Value::String(text) if text == wanted => Some(at),
            Value::Number(number) if number.to_string() == wanted => Some(at),
            Value::Object(map) => map.iter().find_map(|(key, child)| {
                find_pointer(child, wanted, format!("{at}/{}", escape(key)))
            }),
            _ => None,
        }
    }

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % sides
        }

        fn leaf(&mut self) -> Value {
            let n = self.roll(12);
            match self.roll(9) {
                0 => json!(n),
                1 => json!(n.to_string()),
                2 => json!(-1.5),
                3 => json!("-1.5"),
                4 => json!(n == 0),
                5 => Value::Null,
                6 => json!(""),
                7 => json!(format!("{}{n}", "long".repeat(50_000))),
                _ => json!(format!("cursor{n}")),
            }
        }

        fn tree(&mut self, depth: u64) -> Value {
            match self.roll(6) {
                0 if depth < 4 => json!([self.tree(depth + 1), self.leaf()]),
                1 | 2 => self.leaf(),
                _ if depth == 4 => self.leaf(),
                _ => {
                    let keys = ["next", "a/b", "a~b", "", "z"];
                    (0..self.roll(5))
                        .map(|_| {
                            let key = keys[self.roll(5) as usize].to_owned();
                            (key, self.tree(depth + 1))
                        })
                        .collect::<Map<_, _>>()
                        .into()
                }
            }
        }
    }

    #[test]
    fn indexed_cursors_match_a_search_of_every_earlier_response() {
        let (mut found, mut missed) = (0, 0);
        for seed in 1..=600 {
            let mut dice = Dice(seed);
            let calls = 1 + dice.roll(8) as usize;
            let bodies: Vec<Option<Value>> = (0..calls)
                .map(|_| (dice.roll(5) > 0).then(|| dice.tree(0)))
                .collect();
            let responses: Vec<Option<&Value>> = bodies.iter().map(Option::as_ref).collect();
            let fields: BTreeMap<String, Field> = ["after", "limit", "token"]
                .into_iter()
                .map(|name| {
                    let values = (0..calls)
                        .map(|_| match dice.roll(6) {
                            0 => None,
                            1 => Some(dice.tree(3)),
                            _ => Some(dice.leaf()),
                        })
                        .collect();
                    let location = ApiLocation::Query;
                    (name.to_owned(), Field { location, values })
                })
                .collect();
            let first_seen = first_appearances(cursor_candidates(&fields), &responses);
            for field in fields.values() {
                let expected = searched_pointer(&field.values, &responses);
                assert_eq!(
                    cursor_pointer("", &field.values, &responses, &first_seen),
                    expected,
                    "seed {seed}"
                );
                match expected {
                    Some(_) => found += 1,
                    None => missed += 1,
                }
            }
        }
        assert!(
            found > 200 && missed > 200,
            "{found} found, {missed} missed"
        );
    }

    #[test]
    fn a_cursor_must_appear_before_the_call_that_sends_it() {
        let (first, second) = (json!({"now": "b"}), json!({"next": {"id": 7}}));
        let responses = [Some(&first), Some(&second), None];
        let pointer = |sent: [Value; 3]| {
            let values = sent.map(Some);
            let unseen = values.iter().flatten().filter_map(cursor_text).collect();
            cursor_pointer(
                "",
                &values,
                &responses,
                &first_appearances(unseen, &responses),
            )
        };

        assert_eq!(pointer([json!("b"), json!(7), json!(true)]), None);
        assert_eq!(
            pointer([json!("b"), json!(7), json!("7")]).as_deref(),
            Some("/next/id")
        );
        assert_eq!(
            pointer([json!("b"), json!("b"), json!("7")]).as_deref(),
            Some("/now")
        );
    }
}
