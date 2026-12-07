use serde_json::{json, Value};

const LOCATOR: &str = "A locator string: css:SELECTOR, text:TEXT, label:TEXT, placeholder:TEXT, role:ROLE or role:ROLE:NAME, id:ID.";

pub(super) fn lean(mut schema: Value) -> Value {
    if let Some(definitions) = schema.get_mut("$defs").and_then(Value::as_object_mut) {
        for (name, definition) in definitions.iter_mut() {
            *definition = if name == "LocatorSpec" {
                json!({"type": "string", "description": LOCATOR})
            } else {
                summarized(definition).unwrap_or_else(|| definition.take())
            };
        }
    }
    if let Some(object) = schema.as_object_mut() {
        object.remove("$schema");
        object.remove("title");
    }
    trimmed(&mut schema);
    schema
}

fn without_null(object: &mut serde_json::Map<String, Value>) {
    if let Some(Value::Array(types)) = object.get_mut("type") {
        types.retain(|kind| kind != "null");
        if let [single] = types.as_slice() {
            let single = single.clone();
            object.insert("type".to_owned(), single);
        }
    }
    let nullable = object
        .get("anyOf")
        .and_then(Value::as_array)
        .and_then(|choices| match choices.as_slice() {
            [choice, null] if null == &json!({"type": "null"}) => choice.as_object().cloned(),
            _ => None,
        });
    if let Some(choice) = nullable {
        object.remove("anyOf");
        for (key, value) in choice {
            object.entry(key).or_insert(value);
        }
    }
}

fn first_sentence(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    line.split_once(". ")
        .map_or_else(|| line.to_owned(), |(head, _)| format!("{head}."))
}

fn kind_of(variant: &Value) -> Option<&str> {
    variant["properties"]["kind"]["const"].as_str()
}

fn signature(variant: &Value) -> Option<String> {
    let kind = kind_of(variant)?;
    let required: Vec<&str> = variant["required"]
        .as_array()
        .map_or_else(Default::default, |names| {
            names.iter().filter_map(Value::as_str).collect()
        });
    let fields: Vec<String> = variant["properties"]
        .as_object()?
        .keys()
        .filter(|field| *field != "kind")
        .map(|field| {
            if required.contains(&field.as_str()) {
                field.clone()
            } else {
                format!("{field}?")
            }
        })
        .collect();
    Some(if fields.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}({})", fields.join(", "))
    })
}

fn summarized(definition: &Value) -> Option<Value> {
    let variants = definition["oneOf"].as_array()?;
    let about = first_sentence(definition["description"].as_str().unwrap_or_default());
    if variants
        .iter()
        .all(|variant| variant.get("const").is_some())
    {
        let values: Vec<Value> = variants
            .iter()
            .map(|variant| variant["const"].clone())
            .collect();
        return Some(json!({"type": "string", "enum": values, "description": about}));
    }
    let signatures: Option<Vec<String>> = variants.iter().map(signature).collect();
    let signatures = signatures?;
    let kinds: Vec<&str> = variants.iter().filter_map(kind_of).collect();
    Some(json!({
        "type": "object",
        "required": ["kind"],
        "properties": {"kind": {"type": "string", "enum": kinds}},
        "description": format!(
            "{about} Fields by kind (? = optional): {}. Targets are locator strings such as css:#flash or label:Email.",
            signatures.join("; ")
        ),
    }))
}

fn trimmed(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("format");
            without_null(object);
            if object.get("minimum") == Some(&json!(0)) {
                object.remove("minimum");
            }
            if let Some(Value::String(description)) = object.get_mut("description") {
                *description = description.replace('\n', " ");
            }
            object.values_mut().for_each(trimmed);
        }
        Value::Array(items) => items.iter_mut().for_each(trimmed),
        _ => {}
    }
}
