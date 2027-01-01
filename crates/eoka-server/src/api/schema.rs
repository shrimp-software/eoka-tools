use serde_json::{json, Map, Value};
use std::hash::{DefaultHasher, Hash, Hasher};

const DEEPEST: usize = 6;

pub fn infer(values: &[&Value]) -> Value {
    shape(values, 0)
}

fn shape(values: &[&Value], depth: usize) -> Value {
    let present: Vec<&Value> = values.iter().copied().filter(|v| !v.is_null()).collect();
    let nullable = present.len() < values.len();
    let mut schema = if depth >= DEEPEST {
        json!({})
    } else if !present.is_empty() && present.iter().all(|v| v.is_object()) {
        object(&present, depth)
    } else if !present.is_empty() && present.iter().all(|v| v.is_array()) {
        let items: Vec<&Value> = present
            .iter()
            .filter_map(|v| v.as_array())
            .flatten()
            .collect();
        if items.is_empty() {
            json!({"type": "array"})
        } else {
            json!({"type": "array", "items": shape(&items, depth + 1)})
        }
    } else {
        match scalar_type(&present) {
            Some(kind) => json!({"type": kind}),
            None => json!({}),
        }
    };
    if nullable {
        if let Some(kind) = schema.get("type").cloned() {
            schema["type"] = json!([kind, "null"]);
        }
    }
    schema
}

fn object(present: &[&Value], depth: usize) -> Value {
    let maps: Vec<&Map<String, Value>> = present.iter().filter_map(|v| v.as_object()).collect();
    let mut keys: Vec<&String> = maps.iter().flat_map(|map| map.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut properties = Map::new();
    let mut required = Vec::new();
    for key in keys {
        let children: Vec<&Value> = maps.iter().filter_map(|map| map.get(key)).collect();
        if children.len() == maps.len() {
            required.push(json!(key));
        }
        properties.insert(key.clone(), shape(&children, depth + 1));
    }
    let mut schema = json!({"type": "object", "properties": properties});
    if !required.is_empty() {
        schema["required"] = Value::Array(required);
    }
    schema
}

fn scalar_type(values: &[&Value]) -> Option<&'static str> {
    let mut kind = None;
    for value in values {
        let this = match value {
            Value::Bool(_) => "boolean",
            Value::Number(number) if number.is_i64() || number.is_u64() => "integer",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            _ => return None,
        };
        kind = match (kind, this) {
            (None, this) => Some(this),
            (Some(a), b) if a == b => Some(a),
            (Some("integer" | "number"), "integer" | "number") => Some("number"),
            _ => return None,
        };
    }
    kind
}

pub fn longest_list(value: &Value) -> Option<String> {
    longest(lists(value).into_iter())
}

pub fn paged_list(answers: &[&Value], sizes: &[usize]) -> Option<String> {
    let found = answers
        .iter()
        .map(|answer| lists(answer))
        .find(|found| !found.is_empty())?;
    let holds_ids = |(_, pointer): &&List| {
        answers
            .iter()
            .filter_map(|answer| answer.pointer(pointer)?.get(0)?.as_object())
            .any(|item| {
                item.keys()
                    .any(|key| matches!(key.as_str(), "id" | "_id" | "uuid"))
            })
    };
    let changes = |pointer: &str| {
        let mut seen = answers.iter().filter_map(|answer| answer.pointer(pointer));
        let first = seen.next();
        seen.any(|list| Some(list) != first)
    };
    let changing: Vec<List> = found
        .iter()
        .filter(|(_, pointer)| changes(pointer))
        .cloned()
        .collect();
    let candidates = if changing.is_empty() { found } else { changing };
    longest(
        candidates
            .iter()
            .filter(|(length, _)| *length > 0 && sizes.contains(length))
            .cloned(),
    )
    .or_else(|| longest(candidates.iter().filter(|list| holds_ids(list)).cloned()))
    .or_else(|| longest(candidates.into_iter()))
}

pub fn rows(data: &Value) -> Option<u64> {
    let lists = lists(data);
    let found: Vec<&Value> = lists
        .iter()
        .filter_map(|(_, pointer)| data.pointer(pointer))
        .collect();
    found
        .iter()
        .any(|list| list.get(0).is_some_and(Value::is_object))
        .then(|| {
            let mut hasher = DefaultHasher::new();
            found.hash(&mut hasher);
            hasher.finish()
        })
}

type List = (usize, String);

fn longest(lists: impl Iterator<Item = List>) -> Option<String> {
    lists
        .reduce(|best, list| if list.0 > best.0 { list } else { best })
        .map(|(_, pointer)| pointer)
}

fn lists(value: &Value) -> Vec<List> {
    let mut found = Vec::new();
    visit(value, String::new(), 0, &mut found);
    found
}

fn visit(value: &Value, at: String, depth: usize, found: &mut Vec<List>) {
    if depth > 3 {
        return;
    }
    match value {
        Value::Array(items) => found.push((items.len(), at)),
        Value::Object(map) => {
            for (key, child) in map {
                visit(
                    child,
                    format!("{at}/{}", key.replace('~', "~0").replace('/', "~1")),
                    depth + 1,
                    found,
                );
            }
        }
        _ => {}
    }
}
