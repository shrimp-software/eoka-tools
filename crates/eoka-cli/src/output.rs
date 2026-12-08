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
    if value.get("controls").is_some() && value.get("page").is_some() {
        return view(value);
    }
    if value.get("observation").is_some() && value.get("operation_id").is_some() {
        let mut text = step(value);
        if let Some(observation) = value.get("observation").filter(|o| !o.is_null()) {
            text.push_str(&view(observation));
        }
        return text;
    }
    if value.get("outcome").is_some() && value.get("action").is_some() {
        return operation(value);
    }
    if value.get("url").is_some() && value.get("truncated").is_some() {
        return extracted(value);
    }
    let mut pruned = value.clone();
    prune_nulls(&mut pruned);
    format!(
        "{}\n",
        serde_json::to_string_pretty(&pruned).unwrap_or_default()
    )
}

fn extracted(value: &serde_json::Value) -> String {
    let mut text = String::new();
    for group in value["groups"].as_array().into_iter().flatten() {
        let rows = group["rows"].as_array().map_or(0, Vec::len);
        let count = group["count"].as_u64().unwrap_or_default();
        let mut heading = group["kind"].as_str().unwrap_or("group").to_owned();
        if let Some(name) = group["name"].as_str() {
            heading.push_str(&format!(" {name:?}"));
        }
        heading.push_str(&format!(" ({rows} of {count} rows"));
        if let Some(frame) = group["frame"].as_str() {
            heading.push_str(&format!(", frame {frame}"));
        }
        heading.push_str(&format!(
            ", selector {})\n",
            group["selector"].as_str().unwrap_or("")
        ));
        text.push_str(&heading);
        text.push_str(&cells(&group["columns"]));
        for row in group["rows"].as_array().into_iter().flatten() {
            text.push_str(&cells(row));
        }
        text.push('\n');
    }
    if let Some(fields) = value["fields"].as_object() {
        text.push_str("fields\n");
        for (key, field) in fields {
            text.push_str(&format!("{key}: {}\n", field.as_str().unwrap_or_default()));
        }
        text.push('\n');
    }
    for (key, label) in [("structured", "json-ld"), ("data", "data")] {
        if let Some(found) = value.get(key) {
            text.push_str(&format!("{label}\n{found}\n\n"));
        }
    }
    if let Some(missing) = value["missing"].as_array() {
        let names: Vec<&str> = missing
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        text.push_str(&format!("missing: {}\n", names.join(", ")));
    }
    if text.is_empty() {
        text.push_str("No tables, lists or fields found. Try read, or extract --full.\n");
    }
    if value["truncated"] == true {
        text.push_str("truncated: raise --max-rows or --max-groups, or narrow with --selector\n");
    }
    text
}

fn cells(row: &serde_json::Value) -> String {
    let values: Vec<String> = row
        .as_array()
        .into_iter()
        .flatten()
        .map(|cell| {
            cell.as_str()
                .unwrap_or_default()
                .replace('|', "\\|")
                .replace('\n', " ")
        })
        .collect();
    format!("{}\n", values.join(" | "))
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

fn step(result: &serde_json::Value) -> String {
    let action = result["operation"]["action"].as_str().unwrap_or("step");
    let status = result["status"].as_str().unwrap_or("unknown");
    let mut text = format!("{action}: {status}\n");
    for key in ["operation_error", "observation_error"] {
        if let Some(message) = result[key]["message"].as_str() {
            text.push_str(&format!("  {message}\n"));
        }
    }
    text
}

fn view(view: &serde_json::Value) -> String {
    let page = &view["page"];
    let mut text = format!(
        "{} — {}\n",
        page["title"].as_str().unwrap_or(""),
        page["url"].as_str().unwrap_or("")
    );
    for heading in page["headings"].as_array().into_iter().flatten() {
        if let Some(heading) = heading.as_str() {
            text.push_str(&format!("# {heading}\n"));
        }
    }
    for message in page["messages"].as_array().into_iter().flatten() {
        if let Some(message) = message.as_str() {
            text.push_str(&format!("! {message}\n"));
        }
    }
    let controls = view["controls"].as_array().map_or(&[][..], Vec::as_slice);
    for control in controls {
        text.push_str(&format!(
            "  {} {} {:?}{}\n",
            control["target"].as_str().unwrap_or("?"),
            control["role"].as_str().unwrap_or("?"),
            control["name"].as_str().unwrap_or(""),
            flags(control)
        ));
    }
    let tabs = view["tabs"].as_array().map_or(0, Vec::len);
    let total = view["total_controls"]
        .as_u64()
        .unwrap_or(controls.len() as u64);
    text.push_str(&format!("{total} controls"));
    if total > controls.len() as u64 {
        text.push_str(&format!(
            ", {} shown (--max-controls for more)",
            controls.len()
        ));
    }
    if tabs > 1 {
        text.push_str(&format!(", {tabs} tabs (tab list)"));
    }
    text.push('\n');
    text
}

fn flags(control: &serde_json::Value) -> String {
    let mut flags: Vec<String> = ["disabled", "focused", "readonly", "required", "invalid"]
        .into_iter()
        .filter(|flag| control[*flag] == true)
        .map(str::to_owned)
        .collect();
    for (key, on, off) in [
        ("checked", "checked", "unchecked"),
        ("expanded", "expanded", "collapsed"),
    ] {
        if let Some(state) = control[key].as_bool() {
            flags.push(if state { on } else { off }.to_owned());
        }
    }
    if let Some(frame) = control["frame"].as_str() {
        flags.push(format!("in frame {frame}"));
    }
    if let Some(message) = control["validation_message"].as_str() {
        flags.push(format!("\"{message}\""));
    }
    if flags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", flags.join(", "))
    }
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
        let _ = writeln!(
            text,
            "Next: eoka --session {} --agent observe",
            quote(session)
        );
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
    fn a_view_prints_targets_roles_names_and_set_flags_only() {
        let view = json!({
            "page":{"title":"Demo","url":"http://x/","headings":["Hello"],"messages":[]},
            "controls":[
                {"target":"@a:3","role":"textbox","name":"Email","required":true,"disabled":false,"checked":null,"validation_message":null},
                {"target":"@a:4","role":"checkbox","name":"Agree","checked":false}
            ],
            "tabs":[{"id":"1"}],
            "total_controls":2
        });
        assert_eq!(
            human(&view),
            "Demo — http://x/\n# Hello\n  @a:3 textbox \"Email\" [required]\n  @a:4 checkbox \"Agree\" [unchecked]\n2 controls\n"
        );
    }

    #[test]
    fn other_data_drops_null_fields() {
        assert_eq!(human(&json!({"a":1,"b":null})), "{\n  \"a\": 1\n}\n");
    }
}
