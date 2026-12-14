use schemars::{JsonSchema, SchemaGenerator};
use serde_json::{Map, Value as Json};
use serde_yaml::Value;

const REMOVED: &[(&str, &str, &str)] = &[
    (
        "click",
        "scroll_into_view",
        "clicks always scroll their target into view, so delete the key",
    ),
    ("fill", "human", "use `input_mode: human` instead"),
    ("type", "human", "use `input_mode: human` instead"),
];

pub(crate) fn check<T: JsonSchema>(context: &str, value: &Value) -> Result<(), String> {
    let root = SchemaGenerator::default().into_root_schema_for::<T>();
    let root = root.as_value();
    let defs = root.get("$defs").and_then(Json::as_object);
    Walker { defs }.walk(context, value, root)
}

pub(crate) fn coerce<T: JsonSchema>(value: &mut Value) {
    let root = SchemaGenerator::default().into_root_schema_for::<T>();
    let root = root.as_value();
    let defs = root.get("$defs").and_then(Json::as_object);
    Walker { defs }.coerce(value, root);
}

pub(crate) fn single_key_map_error(kind: &str, first: &str, extra: &str) -> String {
    format!("{kind} `{first}` has a sibling key `{extra}`; write each {kind} as its own list item")
}

struct Walker<'a> {
    defs: Option<&'a Map<String, Json>>,
}

impl<'a> Walker<'a> {
    fn resolve(&self, schema: &'a Json) -> &'a Json {
        match schema
            .get("$ref")
            .and_then(Json::as_str)
            .and_then(|r| r.strip_prefix("#/$defs/"))
            .and_then(|name| self.defs?.get(name))
        {
            Some(target) => self.resolve(target),
            None => schema,
        }
    }

    fn object_schema(&self, schema: &'a Json, value: &Value) -> Option<&'a Json> {
        let schema = self.resolve(schema);
        if schema.get("properties").is_some() || schema.get("additionalProperties").is_some() {
            return Some(schema);
        }
        let mut branches = ["anyOf", "oneOf"]
            .iter()
            .filter_map(|k| schema.get(*k).and_then(Json::as_array))
            .flatten()
            .filter_map(|branch| self.object_schema(branch, value))
            .collect::<Vec<_>>();
        for keep in [constants_match, required_present] {
            if branches.len() > 1 {
                branches.retain(|branch| keep(branch, value));
            }
        }
        match branches.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    fn scalar_types(&self, schema: &'a Json) -> Vec<&'a str> {
        let schema = self.resolve(schema);
        let mut types: Vec<&str> = match schema.get("type") {
            Some(Json::String(kind)) => vec![kind.as_str()],
            Some(Json::Array(kinds)) => kinds.iter().filter_map(Json::as_str).collect(),
            _ => Vec::new(),
        };
        for key in ["anyOf", "oneOf"] {
            for branch in schema
                .get(key)
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                types.extend(self.scalar_types(branch));
            }
        }
        types
    }

    fn coerce(&self, value: &mut Value, schema: &'a Json) {
        match value {
            Value::Mapping(_) => {
                let Some(schema) = self.object_schema(schema, value) else {
                    return;
                };
                let properties = schema.get("properties").and_then(Json::as_object);
                let additional = schema.get("additionalProperties").filter(|a| a.is_object());
                let Value::Mapping(map) = value else {
                    return;
                };
                for (key, child) in map.iter_mut() {
                    let child_schema = key
                        .as_str()
                        .and_then(|key| properties.and_then(|p| p.get(key)))
                        .or(additional);
                    if let Some(child_schema) = child_schema {
                        self.coerce(child, child_schema);
                    }
                }
            }
            Value::Sequence(items) => {
                if let Some(item_schema) = self.resolve(schema).get("items") {
                    for item in items {
                        self.coerce(item, item_schema);
                    }
                }
            }
            Value::String(text) => {
                let types = self.scalar_types(schema);
                if types.contains(&"string") {
                    return;
                }
                let parsed = match serde_yaml::from_str::<Value>(text.trim()) {
                    Ok(Value::Bool(flag)) if types.contains(&"boolean") => Value::Bool(flag),
                    Ok(Value::Number(number))
                        if types.contains(&"number")
                            || (types.contains(&"integer") && !number.is_f64()) =>
                    {
                        Value::Number(number)
                    }
                    _ => return,
                };
                *value = parsed;
            }
            _ => {}
        }
    }

    fn walk(&self, path: &str, value: &Value, schema: &'a Json) -> Result<(), String> {
        match value {
            Value::Mapping(map) => {
                let Some(schema) = self.object_schema(schema, value) else {
                    return Ok(());
                };
                let properties = schema.get("properties").and_then(Json::as_object);
                let additional = schema.get("additionalProperties").filter(|a| a.is_object());
                for (key, child) in map {
                    let Some(key) = key.as_str() else {
                        continue;
                    };
                    let Some(child_schema) = properties.and_then(|p| p.get(key)).or(additional)
                    else {
                        match properties {
                            Some(properties) => {
                                return Err(unknown_key(path, key, properties.keys()))
                            }
                            None => continue,
                        }
                    };
                    self.walk(&format!("{path}.{key}"), child, child_schema)?;
                }
                Ok(())
            }
            Value::Sequence(items) => {
                let Some(item_schema) = self.resolve(schema).get("items") else {
                    return Ok(());
                };
                items.iter().enumerate().try_for_each(|(index, item)| {
                    self.walk(&format!("{path}[{index}]"), item, item_schema)
                })
            }
            _ => Ok(()),
        }
    }
}

fn constants_match(schema: &Json, value: &Value) -> bool {
    schema
        .get("properties")
        .and_then(Json::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, property)| Some((key, property.get("const")?)))
        .all(|(key, constant)| {
            value
                .get(key.as_str())
                .and_then(|v| serde_json::to_value(v).ok())
                .is_some_and(|v| &v == constant)
        })
}

fn required_present(schema: &Json, value: &Value) -> bool {
    schema
        .get("required")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .all(|key| value.get(key).is_some())
}

fn unknown_key<'k>(path: &str, key: &str, valid: impl Iterator<Item = &'k String>) -> String {
    let valid: Vec<&str> = valid.map(String::as_str).collect();
    let listed = valid
        .iter()
        .map(|k| format!("`{k}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut message = format!("unknown key `{key}` in `{path}`; valid keys: {listed}");
    if let Some((_, _, hint)) = REMOVED
        .iter()
        .find(|(action, removed, _)| *removed == key && path == *action)
    {
        message.push_str(&format!("; `{key}` was removed: {hint}"));
    } else if let Some(suggestion) = closest(key, &valid) {
        message.push_str(&format!("; did you mean `{suggestion}`?"));
    }
    message
}

fn closest<'v>(key: &str, valid: &[&'v str]) -> Option<&'v str> {
    valid
        .iter()
        .map(|candidate| (distance(key, candidate), *candidate))
        .filter(|(d, candidate)| *d <= (candidate.len().max(key.len()) / 3).max(1))
        .min_by_key(|(d, _)| *d)
        .map(|(_, candidate)| candidate)
}

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut table = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let substitution = table[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = substitution
                .min(table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = best;
        }
    }
    table[a.len()][b.len()]
}
