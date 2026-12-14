use eoka_protocol::Response;

const PAGE_VALUES: &[&str] = &[
    "eval",
    "frame_eval",
    "get_attribute",
    "storage",
    "dump_storage",
];

fn page_value(response: &Response) -> bool {
    response
        .meta
        .as_ref()
        .and_then(|meta| meta.cmd.as_deref())
        .is_some_and(|cmd| PAGE_VALUES.contains(&cmd))
}

pub fn print_response(response: &Response, json_mode: bool) {
    if json_mode {
        let mut value = serde_json::to_value(response).unwrap_or_default();
        if page_value(response) {
            let data = value
                .get_mut("data")
                .map(serde_json::Value::take)
                .or_else(|| response.ok.then_some(serde_json::Value::Null));
            prune_nulls(&mut value);
            if let (Some(data), Some(envelope)) = (data, value.as_object_mut()) {
                envelope.insert("data".into(), data);
            }
        } else {
            prune_nulls(&mut value);
        }
        println!("{value}");
        return;
    }

    if !response.ok {
        eprint!("{}", format_error(response));
        return;
    }

    if response.data.is_none() && page_value(response) {
        println!("null");
    }
    if let Some(ref data) = response.data {
        match data {
            serde_json::Value::String(s) => println!("{s}"),
            other if page_value(response) => println!(
                "{}",
                serde_json::to_string_pretty(other).unwrap_or_default()
            ),
            serde_json::Value::Object(obj) if obj.get("text").is_some() => {
                if let Some(text) = obj.get("text").and_then(|value| value.as_str()) {
                    println!("{text}");
                }
            }
            other => print!("{}", human(other, response_cmd(response))),
        }
    }
}

fn response_cmd(response: &Response) -> Option<&str> {
    response.meta.as_ref().and_then(|meta| meta.cmd.as_deref())
}

fn human(value: &serde_json::Value, cmd: Option<&str>) -> String {
    if value.get("outcome").is_some() && value.get("action").is_some() {
        return operation(value);
    }
    match cmd {
        Some("extract") => return extracted(value),
        Some("fetch") => return fetched(value),
        Some("live_view" | "handoff" | "handoff_wait" | "live_stop") => return live(value),
        _ => {}
    }
    let mut pruned = value.clone();
    prune_nulls(&mut pruned);
    format!(
        "{}\n",
        serde_json::to_string_pretty(&pruned).unwrap_or_default()
    )
}

fn fetched(value: &serde_json::Value) -> String {
    let mut text = format!(
        "{} {} {}\n",
        value["status"],
        value["statusText"].as_str().unwrap_or_default(),
        value["url"].as_str().unwrap_or_default()
    );
    if let Some(reason) = value["bodyOmitted"].as_str() {
        text.push_str(&format!("[body omitted: {reason}]\n"));
        return text;
    }
    let body = value["body"].as_str().unwrap_or_default();
    text.push_str(body);
    if !body.is_empty() && !body.ends_with('\n') {
        text.push('\n');
    }
    if value["truncated"] == true {
        text.push_str(&format!(
            "[truncated after {} bytes; raise --max-body]\n",
            value["bytesRead"]
        ));
    }
    text
}

fn live(value: &serde_json::Value) -> String {
    let mut text = String::new();
    if let Some(url) = value["url"].as_str() {
        let access = if value["control"] == true {
            "watch and control"
        } else {
            "watch only"
        };
        text.push_str(&format!(
            "Live view ({access}, {} viewers): {url}\n",
            value["viewers"].as_u64().unwrap_or_default()
        ));
    } else if value["stopped"] == true {
        text.push_str("Live view stopped\n");
    } else {
        text.push_str("No live view was running\n");
    }
    let handoff = &value["handoff"];
    if let Some(state) = handoff["state"].as_str() {
        text.push_str(&format!(
            "Handoff {state}: {}\n",
            handoff["reason"].as_str().unwrap_or_default()
        ));
    }
    if let Some(note) = handoff["note"].as_str() {
        text.push_str(&format!("Note (untrusted): {note}\n"));
    }
    text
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
    let code = detail.map_or("eoka_error", |d| &d.code);
    let mut text = format!(
        "Error [{code}]: {}\n",
        eoka_protocol::ErrorDetail::without_code(
            code,
            response.error.as_deref().unwrap_or("Command failed")
        )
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
    let quote = eoka_protocol::shell_word;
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
    } else if code == "download_busy" {
        let _ = writeln!(
            text,
            "Next: eoka --session {} download list",
            quote(session)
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
    use super::{format_error, human, page_value};
    use eoka_protocol::{Response, ResponseMeta};
    use serde_json::json;

    fn from(cmd: &str, data: serde_json::Value) -> Response {
        Response::ok(data).with_meta(ResponseMeta {
            cmd: Some(cmd.into()),
            ..ResponseMeta::default()
        })
    }

    #[test]
    fn page_values_are_printed_whole() {
        assert!(page_value(&from("eval", json!({"text":"x","n":null}))));
        assert!(page_value(&from("get_attribute", json!({"value":null}))));
        assert!(!page_value(&from("info", json!({}))));
    }

    #[test]
    fn a_receipt_prints_as_one_line() {
        let record = json!({"action":"navigate","outcome":"verified_complete","state":"finished","receipt":{"elapsed_ms":51,"effect":null},"error":null});
        assert_eq!(
            human(&record, None),
            "navigate: verified_complete (51 ms)\n"
        );
    }

    #[test]
    fn a_fetch_prints_its_status_and_body_not_an_empty_extract() {
        let fetched = json!({"url":"https://a.test/api","status":200,"statusText":"OK","body":"{\"id\":1}","truncated":true,"bytesRead":8,"bodyOmitted":null});
        assert_eq!(
            human(&fetched, Some("fetch")),
            "200 OK https://a.test/api\n{\"id\":1}\n[truncated after 8 bytes; raise --max-body]\n"
        );
    }

    #[test]
    fn a_handoff_prints_its_url_and_state() {
        let view = json!({"url":"http://127.0.0.1:4/#t","control":true,"viewers":0,"handoff":{"reason":"Enter the SMS code","state":"with_human","requested_at_ms":1}});
        assert_eq!(
            human(&view, Some("handoff")),
            "Live view (watch and control, 0 viewers): http://127.0.0.1:4/#t\nHandoff with_human: Enter the SMS code\n"
        );
        let stopped = json!({"stopped":true,"handoff":{"reason":"x","state":"returned","note":"done","requested_at_ms":1}});
        assert_eq!(
            human(&stopped, Some("live_stop")),
            "Live view stopped\nHandoff returned: x\nNote (untrusted): done\n"
        );
    }

    #[test]
    fn other_data_drops_null_fields() {
        assert_eq!(human(&json!({"a":1,"b":null}), None), "{\n  \"a\": 1\n}\n");
    }

    #[test]
    fn a_refused_download_points_at_the_list_not_at_a_job_that_never_started() {
        let refused = Response::err_detail(
            eoka_protocol::ErrorDetail::new("download_busy", "A download is already active")
                .context(eoka_protocol::ErrorContext {
                    action_status: Some(eoka_protocol::ActionStatus::NotAttempted),
                    ..Default::default()
                }),
        );
        let text = format_error(&refused);
        assert!(text.contains("download list"), "{text}");
        assert!(!text.contains("download status"), "{text}");
    }
}
