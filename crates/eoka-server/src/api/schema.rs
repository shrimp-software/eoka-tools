use serde_json::{json, Map, Value};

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
    let mut best: Option<(usize, String)> = None;
    visit(value, String::new(), 0, &mut best);
    best.map(|(_, pointer)| pointer)
}

fn visit(value: &Value, at: String, depth: usize, best: &mut Option<(usize, String)>) {
    if depth > 3 {
        return;
    }
    match value {
        Value::Array(items) => {
            if best.as_ref().is_none_or(|(len, _)| items.len() > *len) {
                *best = Some((items.len(), at));
            }
        }
        Value::Object(map) => {
            for (key, child) in map {
                visit(
                    child,
                    format!("{at}/{}", key.replace('~', "~0").replace('/', "~1")),
                    depth + 1,
                    best,
                );
            }
        }
        _ => {}
    }
}
