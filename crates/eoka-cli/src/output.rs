use eoka_protocol::Response;

pub fn print_response(response: &Response, json_mode: bool) {
    if json_mode {
        let mut value = serde_json::to_value(response).unwrap_or_default();
        prune_nulls(&mut value);
        println!("{value}");
        return;
    }

    if !response.ok {
        eprint!("{}", format_error(response));
        return;
    }

    if let Some(ref data) = response.data {
        match data {
            serde_json::Value::String(s) => println!("{s}"),
            serde_json::Value::Object(obj) if obj.get("text").is_some() => {
                if let Some(text) = obj.get("text").and_then(|value| value.as_str()) {
                    println!("{text}");
                }
            }
            other => print!("{}", human(other)),
        }
    }
}

fn human(value: &serde_json::Value) -> String {
    if value.get("outcome").is_some() && value.get("action").is_some() {
        return operation(value);
    }
    let mut pruned = value.clone();
    prune_nulls(&mut pruned);
    format!(
        "{}\n",
        serde_json::to_string_pretty(&pruned).unwrap_or_default()
    )
}

fn operation(record: &serde_json::Value) -> String {
    let mut text = format!(
        "{}: {}",
        record["action"].as_str().unwrap_or("action"),
        record["outcome"].as_str().unwrap_or("unknown")
    );
    if let Some(elapsed) = record["receipt"]["elapsed_ms"].as_u64() {
        text.push_str(&format!(" ({elapsed} ms)"));
    }
    if let Some(effect) = record["receipt"]["effect"].as_str() {
        text.push_str(&format!(", saw {effect}"));
    }
    if let Some(message) = record["error"]["message"].as_str() {
        text.push_str(&format!("\n  {message}"));
    }
    text.push('\n');
    text
}

fn prune_nulls(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|_, item| !item.is_null());
            map.values_mut().for_each(prune_nulls);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(prune_nulls),
        _ => {}
    }
}

fn format_error(response: &Response) -> String {
    use std::fmt::Write;
    let detail = response.error_detail.as_ref();
    let context = detail.and_then(|detail| detail.context.as_deref());
    let mut text = format!(
        "Error [{}]: {}\n",
        detail.map_or("eoka_error", |d| &d.code),
        response.error.as_deref().unwrap_or("Command failed")
    );
    if let Some(context) = context {
        if let Some(action) = context.action_status {
            text.push_str(match action {
                eoka_protocol::ActionStatus::NotAttempted => "Action was not attempted.\n",
                eoka_protocol::ActionStatus::MayHaveExecuted => {
                    "Action may have executed; it was not replayed.\n"
                }
            });
        }
        if let Some(page) = &context.page {
            text.push_str(&eoka_server::page_context::format(page));
        }
    }
    let data = response.data.as_ref();
    let id = data
        .and_then(|data| data["id"].as_str())
        .or_else(|| context.and_then(|context| context.download_id.as_deref()));
    let session = response
        .meta
        .as_ref()
        .and_then(|meta| meta.session.as_deref())
        .unwrap_or("default");
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\"'\"'"));
    let operation_id = context
        .and_then(|c| c.operation_id.as_deref())
        .or_else(|| data.and_then(|d| d["operation_id"].as_str()))
        .or_else(|| {
            data.filter(|d| d.get("status").is_some())
                .and_then(|d| d["id"].as_str())
        });
    if let Some(id) = operation_id {
        let _ = writeln!(text, "Operation: {id}");
        let _ = writeln!(
            text,
            "Next: eoka --session {} operations get {}",
            quote(session),
            quote(id)
        );
    } else if let Some(id) = id {
        let _ = writeln!(text, "Download job: {id}");
        if let Some(data) = data {
            for key in ["state", "output", "published_path", "staging_path"] {
                if let Some(value) = data[key].as_str() {
                    let _ = writeln!(text, "{key}: {value}");
                }
            }
        } else {
            text.push_str("Current job state unavailable.\n");
        }
        let _ = writeln!(
            text,
            "Next: eoka --session {} download status {}",
            quote(session),
            quote(id)
        );
    } else if context.is_some_and(|context| context.page.is_some()) {
        let _ = writeln!(text, "Next: eoka --session {} --agent view", quote(session));
    }
    if let Some(hint) = detail.and_then(|detail| detail.hint.as_deref()) {
        let _ = writeln!(text, "Hint: {hint}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::human;
    use serde_json::json;

    #[test]
    fn a_receipt_prints_as_one_line() {
        let record = json!({"action":"navigate","outcome":"verified_complete","state":"finished","receipt":{"elapsed_ms":51,"effect":null},"error":null});
        assert_eq!(human(&record), "navigate: verified_complete (51 ms)\n");
    }

    #[test]
    fn other_data_drops_null_fields() {
        assert_eq!(human(&json!({"a":1,"b":null})), "{\n  \"a\": 1\n}\n");
    }
}
