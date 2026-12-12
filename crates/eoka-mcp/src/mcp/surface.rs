use super::EokaServer;
use rmcp::model::{CallToolRequestParams, CallToolResult, Tool};
use rmcp::service::{RoleClient, RunningService};
use rmcp::ServiceExt;
use serde_json::{json, Value};

pub(super) type Client = RunningService<RoleClient, ()>;

fn keep_state_out_of_the_home_directory() {
    static STATE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let directory = STATE.get_or_init(|| {
        let directory = std::env::temp_dir().join(format!("eoka-mcp-state-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a scratch state directory");
        directory
    });
    std::env::set_var(eoka_protocol::env::STATE_DIR, directory);
}

pub(super) async fn connect(server: EokaServer) -> Client {
    keep_state_out_of_the_home_directory();
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        if let Ok(service) = server.serve(server_io).await {
            let _ = service.waiting().await;
        }
    });
    ().serve(client_io).await.expect("the client connects")
}

pub(super) async fn call(
    client: &Client,
    tool: &str,
    arguments: Value,
) -> Result<CallToolResult, String> {
    let mut params = CallToolRequestParams::new(tool.to_owned());
    if let Value::Object(arguments) = arguments {
        params = params.with_arguments(arguments);
    }
    client
        .call_tool(params)
        .await
        .map_err(|error| error.to_string())
}

pub(super) fn text(result: &CallToolResult) -> String {
    let blocks = serde_json::to_value(&result.content).unwrap_or_default();
    let blocks = blocks.as_array().cloned().unwrap_or_default();
    let texts: Vec<&str> = blocks
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect();
    if texts.len() == blocks.len() {
        return texts.join("\n");
    }
    let kinds: Vec<&str> = blocks
        .iter()
        .map(|block| block["type"].as_str().unwrap_or("unknown"))
        .collect();
    json!({"blocks": kinds, "text": texts.join("\n")}).to_string()
}

fn changed_lines(expected: &str, actual: &str) -> String {
    let removed = expected
        .lines()
        .filter(|line| !actual.lines().any(|other| other == *line))
        .map(|line| format!("- {line}"));
    let added = actual
        .lines()
        .filter(|line| !expected.lines().any(|other| other == *line))
        .map(|line| format!("+ {line}"));
    removed.chain(added).collect::<Vec<_>>().join("\n")
}

pub(super) fn assert_locked(name: &str, actual: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/locks")
        .join(name);
    if std::env::var_os("EOKA_UPDATE_LOCKS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        expected == actual,
        "{name} no longer matches what MCP clients see. If the change is intended, rerun with EOKA_UPDATE_LOCKS=1 and list it in the pull request.\n{}",
        changed_lines(&expected, actual)
    );
}

#[cfg(all(feature = "anti-captcha", feature = "datadome"))]
fn tool_lines(tools: &[Tool]) -> Vec<String> {
    let mut lines: Vec<String> = tools
        .iter()
        .map(|tool| serde_json::to_value(tool).unwrap().to_string())
        .collect();
    lines.sort();
    lines
}

async fn listed(include_opt_in: bool) -> Vec<Tool> {
    let listing = if include_opt_in {
        super::routes::Listing::parse("all")
    } else {
        super::routes::Listing::parse("")
    };
    let client = connect(EokaServer::with(listing)).await;
    let tools = client.list_all_tools().await.unwrap();
    let _ = client.cancel().await;
    tools
}

#[cfg(all(feature = "anti-captcha", feature = "datadome"))]
#[tokio::test]
async fn the_tool_list_a_client_sees_is_locked() {
    let every = tool_lines(&listed(true).await);
    assert_locked("tools.jsonl", &(every.join("\n") + "\n"));
    let default = listed(false).await;
    for line in tool_lines(&default) {
        assert!(
            every.contains(&line),
            "a default tool is defined differently when every tool is listed: {line}"
        );
    }
    let mut names: Vec<&str> = default.iter().map(|tool| tool.name.as_ref()).collect();
    names.sort_unstable();
    assert_locked("tools.default.txt", &(names.join("\n") + "\n"));
    assert_eq!(names.len(), super::routes::CORE.len());
    let size: usize = default
        .iter()
        .map(|tool| serde_json::to_string(tool).unwrap().len())
        .sum();
    assert!(size < 30_000, "the default tool list is {size} characters");
}

#[tokio::test]
async fn listing_picks_core_standard_all_or_named_tools() {
    use super::routes::Listing;
    let core = Listing::parse("");
    assert!(core.shows("click") && !core.shows("fetch") && !core.opt_in);
    assert_eq!(core, Listing::parse("core"));
    let named = Listing::parse("core,fetch");
    assert!(named.shows("click") && named.shows("fetch"));
    let only = Listing::parse("fetch");
    assert!(only.shows("fetch") && !only.shows("click"));
    let standard = Listing::parse("standard");
    assert!(standard.shows("fetch") && !standard.opt_in);
    assert!(Listing::parse("all").opt_in);
    assert!(Listing::parse("clone_from").opt_in);
}

#[tokio::test]
async fn tools_from_plugins_left_out_of_the_build_are_not_listed() {
    let every = listed(true).await;
    let listed_as = |name: &str| every.iter().any(|tool| tool.name == name);
    assert_eq!(listed_as("solve_captcha"), cfg!(feature = "anti-captcha"));
    assert_eq!(listed_as("captcha_datadome"), cfg!(feature = "datadome"));
    assert!(listed_as("captcha_turnstile"));
}

const PAGE: &str = "<!doctype html><title>Fixture</title><h1 id=\"h\">Heading</h1><p>Body text</p><a href=\"/next\">Next</a><button id=\"b\">Press</button><input id=\"i\" placeholder=\"Name\"><select id=\"s\"><option>a</option><option>b</option></select><script>localStorage.setItem('k','v');sessionStorage.setItem('s','t');document.cookie='c=1; path=/';console.log('hello');</script>";

async fn fixture() -> (String, tokio::task::JoinHandle<()>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let served = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                    match stream.read(&mut chunk).await {
                        Ok(0) | Err(_) => return,
                        Ok(read) => request.extend_from_slice(&chunk[..read]),
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let (kind, body) = if path.starts_with("/data") {
                    ("application/json", "{\"ok\":true}")
                } else if path.starts_with("/file") {
                    (
                        "application/octet-stream\r\nContent-Disposition: attachment; filename=\"file.bin\"",
                        "fixture download",
                    )
                } else {
                    ("text/html; charset=utf-8", PAGE)
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    (origin, served)
}

fn is_uuid(candidate: &str) -> bool {
    candidate.len() == 36
        && candidate.char_indices().all(|(index, character)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                character == '-'
            } else {
                character.is_ascii_hexdigit()
            }
        })
}

fn without_identifiers(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let window: String = characters[index..(index + 36).min(characters.len())]
            .iter()
            .collect();
        if is_uuid(&window) {
            out.push_str("<uuid>");
            index += 36;
            let digits = characters[index..]
                .iter()
                .skip(1)
                .take_while(|character| character.is_ascii_digit())
                .count();
            if out.ends_with("@<uuid>") && characters.get(index) == Some(&':') && digits > 0 {
                out.push_str(":<node>");
                index += 1 + digits;
            }
            continue;
        }
        let hex: String = characters[index..]
            .iter()
            .take_while(|character| character.is_ascii_hexdigit())
            .collect();
        if hex.len() == 32 {
            out.push_str("<id>");
            index += 32;
            continue;
        }
        out.push(characters[index]);
        index += 1;
    }
    out
}

fn volatile(key: &str) -> bool {
    key.ends_with("_ms")
        || key.ends_with("_at")
        || key.ends_with("Ms")
        || matches!(
            key,
            "elapsed"
                | "duration"
                | "timestamp"
                | "time"
                | "expires"
                | "size"
                | "age"
                | "x"
                | "y"
                | "width"
                | "height"
        )
}

fn without_timings(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, entry) in map.iter_mut() {
                if volatile(key) && entry.is_number() {
                    *entry = json!(0);
                } else {
                    without_timings(entry);
                }
                if let ("tabs", Value::Array(tabs)) = (key.as_str(), entry) {
                    tabs.sort_by_key(|tab| tab["url"].as_str().map(str::to_owned));
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(without_timings),
        _ => {}
    }
}

fn located(text: &str, origin: &str, scratch: &str) -> String {
    let host = origin.trim_start_matches("http://");
    without_identifiers(
        &text
            .replace(origin, "http://fixture")
            .replace(host, "fixture")
            .replace(scratch, "<scratch>")
            .replace("/private<scratch>", "<scratch>"),
    )
}

fn stable(reply: &str, origin: &str, scratch: &str) -> Value {
    let reply = located(reply, origin, scratch);
    match serde_json::from_str::<Value>(&reply) {
        Ok(mut parsed) if parsed.is_object() || parsed.is_array() => {
            without_timings(&mut parsed);
            if let Value::Array(items) = &mut parsed {
                items.sort_by_key(|item| item["name"].as_str().map(str::to_owned));
            }
            parsed
        }
        _ => Value::String(without_elapsed(&reply)),
    }
}

fn without_elapsed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(" (") {
        let (head, tail) = rest.split_at(start + 2);
        out.push_str(head);
        let after = tail.trim_start_matches(|character: char| character.is_ascii_digit());
        if after.len() < tail.len() && after.starts_with(" ms)") {
            out.push('0');
            rest = after;
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

#[expect(clippy::string_slice, reason = "indices come from find")]
#[tokio::test]
#[ignore = "requires Chrome; records what every engine-backed MCP tool replies"]
async fn every_mcp_tool_answers() {
    let (origin, served) = fixture().await;
    let scratch = std::env::temp_dir().join(format!("eoka-mcp-surface-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let scratch_text = scratch.to_string_lossy().into_owned();
    let state = scratch.join("state.json").to_string_lossy().into_owned();
    let saved = scratch.join("file.bin").to_string_lossy().into_owned();
    let action = uuid::Uuid::new_v4().to_string();
    let batched = uuid::Uuid::new_v4().to_string();
    let unexpected = uuid::Uuid::new_v4().to_string();
    let client = connect(EokaServer::listing(false)).await;
    let steps: Vec<(&str, Value)> = vec![
        ("page_info", json!({})),
        ("click", json!({"target": "css:#b"})),
        ("agent_observe", json!({})),
        ("cookies", json!({})),
        ("navigate", json!({"url": "file:///etc/hostname"})),
        ("navigate", json!({"url": format!("{origin}/")})),
        ("page_info", json!({})),
        ("page_text", json!({})),
        ("read", json!({})),
        ("read", json!({"selector": "#absent"})),
        ("extract", json!({})),
        (
            "extract",
            json!({"schema": {"type": "array", "items": {"type": "object", "properties": {"title": {"type": "string"}}}}}),
        ),
        ("find_text", json!({"text": "Heading"})),
        ("find_text", json!({"text": "Next"})),
        ("find_text", json!({"text": "Absent"})),
        ("snapshot", json!({})),
        ("spa_info", json!({})),
        ("cookies", json!({})),
        ("set_cookie", json!({"name": "added", "value": "yes"})),
        (
            "set_cookie",
            json!({"name": "scoped", "value": "1", "domain": "127.0.0.1", "path": "/"}),
        ),
        ("set_cookie", json!({"value": "missing name"})),
        ("cookies", json!({})),
        ("delete_cookie", json!({"name": "added"})),
        ("delete_cookie", json!({"name": "never-set"})),
        ("clear_cookies", json!({})),
        ("cookies", json!({})),
        ("local_storage_get", json!({"key": "k"})),
        ("local_storage_get", json!({"key": "absent"})),
        ("local_storage_get", json!({})),
        ("local_storage_set", json!({"key": "k2", "value": "v2"})),
        ("local_storage_get", json!({"key": "k2"})),
        ("session_storage_get", json!({"key": "s"})),
        ("session_storage_get", json!({"key": "absent"})),
        ("session_storage_set", json!({"key": "s2", "value": "t2"})),
        ("dump_storage", json!({})),
        ("console", json!({})),
        ("console", json!({"level": "error", "clear": true})),
        ("errors", json!({})),
        ("errors", json!({"clear": true})),
        ("detect_captcha", json!({})),
        ("wait_ms", json!({"ms": 20})),
        ("wait_for_text", json!({"text": "heading", "timeout": 3000})),
        (
            "wait_for_text",
            json!({"text": "never shown", "timeout": 300}),
        ),
        ("scroll", json!({"target": "css:#b"})),
        ("scroll", json!({"target": "down"})),
        (
            "scroll",
            json!({"target": "css:#missing", "timeout_ms": 300}),
        ),
        ("mouse_move", json!({"x": 5, "y": 5})),
        ("mouse_down", json!({"x": 5, "y": 5, "button": "left"})),
        ("mouse_up", json!({"x": 5, "y": 5, "button": "left"})),
        ("mouse_down", json!({"x": 5, "y": 5})),
        ("key_down", json!({"key": "Shift"})),
        ("key_up", json!({"key": "Shift"})),
        ("release_all_inputs", json!({})),
        ("fetch", json!({"url": format!("{origin}/data")})),
        (
            "fetch",
            json!({"url": format!("{origin}/data"), "body_only": true}),
        ),
        ("save_state", json!({"path": state})),
        ("spa_navigate", json!({"path": "/next"})),
        ("page_info", json!({})),
        ("content", json!({})),
        ("get_text", json!({"selector": "#h"})),
        ("get_text", json!({"selector": "#absent"})),
        ("exists", json!({"selector": "#h"})),
        ("exists", json!({"selector": "a["})),
        ("navigate", json!({"url": format!("{origin}/")})),
        ("agent_observe", json!({"max_controls": 3})),
        (
            "agent_step",
            json!({"action": {"kind": "hover", "target": "css:#b"}}),
        ),
        (
            "agent_step",
            json!({"action": {"kind": "click", "target": "css:#b"}, "mode": "explore"}),
        ),
        ("click", json!({"target": "css:#b"})),
        ("fill", json!({"target": "css:#i", "text": "Ada"})),
        ("select", json!({"target": "css:#s", "value": "b"})),
        ("hover", json!({"target": "css:#b"})),
        ("type_key", json!({"key": "Tab"})),
        (
            "click",
            json!({"target": "text:Next", "expect": {"kind": "url", "value": "/next", "contains": true}}),
        ),
        ("back", json!({})),
        ("forward", json!({})),
        ("history_go", json!({"delta": -1})),
        (
            "click",
            json!({"target": "css:#b", "expect": {"kind": "url", "value": "/", "contains": true}}),
        ),
        (
            "action_perform",
            json!({
                "operation_id": unexpected,
                "action": {"kind": "click", "target": {"query": {"kind": "css", "selector": "#b"}}}
            }),
        ),
        ("click", json!({"target": "css:#absent", "timeout_ms": 500})),
        (
            "fill",
            json!({"target": "css:#absent", "text": "x", "timeout_ms": 500}),
        ),
        (
            "action_perform",
            json!({"operation_id": action, "action": {"kind": "reload"}}),
        ),
        ("operation_get", json!({"id": action})),
        ("operation_wait", json!({"id": action, "timeout_ms": 2000})),
        ("operation_cancel", json!({"id": action})),
        (
            "operation_get",
            json!({"id": "00000000-0000-4000-8000-000000000000"}),
        ),
        ("operation_list", json!({"limit": 1, "before_ms": 1})),
        ("script_clear", json!({})),
        ("fill", json!({"target": "css:#i", "text": "Ada"})),
        ("script_show", json!({})),
        ("script_save", json!({"name": "sweep"})),
        ("script_list", json!({})),
        ("api_list", json!({})),
        ("api_call", json!({"name": "sweep", "endpoint": "items"})),
        (
            "script_run",
            json!({"yaml": format!("name: sweep\nparams:\n  name: {{required: true}}\ntarget:\n  url: {origin}/\nactions:\n- perform:\n    action:\n      kind: fill\n      target: {{query: {{kind: css, selector: '#i'}}}}\n      value: ${{name}}\n"), "params": {"name": "Grace"}}),
        ),
        ("script_run", json!({"yaml": "name: broken\n"})),
        (
            "batch",
            json!({"actions": [{"operation_id": batched, "action": {"kind": "reload"}}]}),
        ),
        ("eval", json!({"code": "() => document.title"})),
        ("eval", json!({"code": "document.title", "raw": true})),
        ("eval", json!({"code": "() => { throw new Error('boom') }"})),
        (
            "exec",
            json!({"code": "() => { document.body.dataset.done = '1' }"}),
        ),
        ("exec", json!({"code": "() => 0", "no_await": true})),
        ("inject_captcha_token", json!({"token": "fixture-token"})),
        (
            "wait_for_network_idle",
            json!({"network_idle": 100, "timeout": 3000}),
        ),
        ("screenshot", json!({})),
        (
            "exec",
            json!({"code": "setTimeout(() => alert('hello'), 0)", "raw": true}),
        ),
        ("wait_ms", json!({"ms": 400})),
        ("page_text", json!({})),
        ("click", json!({"target": "css:#b"})),
        ("accept_dialog", json!({})),
        ("page_info", json!({})),
        (
            "exec",
            json!({"code": "setTimeout(() => confirm('sure?'), 0)", "raw": true}),
        ),
        ("wait_ms", json!({"ms": 400})),
        ("dismiss_dialog", json!({})),
        ("dismiss_dialog", json!({})),
        ("list_tabs", json!({})),
        ("new_tab", json!({"url": format!("{origin}/next")})),
        ("page_info", json!({})),
        ("switch_tab", json!({"tab_id": "$first"})),
        ("page_info", json!({})),
        ("close_tab", json!({"tab_id": "$new"})),
        ("close_tab", json!({"tab_id": "missing"})),
        ("switch_tab", json!({"tab_id": "missing"})),
        ("close_tab", json!({"tab_id": "$first"})),
        ("download_list", json!({})),
        (
            "download_start",
            json!({"url": format!("{origin}/file"), "output": saved}),
        ),
        (
            "download_wait",
            json!({"id": "$download", "timeout_ms": 10000}),
        ),
        ("download_get", json!({"id": "$download"})),
        ("download_cancel", json!({"id": "$download"})),
        ("download_get", json!({"id": "missing"})),
        ("load_state", json!({"path": state})),
        ("page_info", json!({})),
        ("load_state", json!({"path": "/nonexistent/state.json"})),
        (
            "click_intercept_nav",
            json!({"target": "text:Next", "expect": {"kind": "url", "value": "/next", "contains": true}}),
        ),
        (
            "solve_captcha",
            json!({"api_key": "k", "captcha_type": "unknown", "website_url": "u", "website_key": "w"}),
        ),
        ("close", json!({})),
        ("page_text", json!({})),
        ("click", json!({"target": "css:#b"})),
        ("list_tabs", json!({})),
        ("close", json!({})),
    ];
    let mut remembered: std::collections::HashMap<&str, String> = Default::default();
    let mut transcript = String::new();
    for (tool, arguments) in steps {
        let mut filled = arguments.to_string();
        for (name, value) in &remembered {
            filled = filled.replace(name, value);
        }
        let outcome = call(&client, tool, serde_json::from_str(&filled).unwrap()).await;
        let (answered, reply) = match &outcome {
            Ok(result) if result.is_error == Some(true) => ("tool_error", text(result)),
            Ok(result) => ("ok", text(result)),
            Err(error) => ("protocol_error", error.clone()),
        };
        let first_match = |pattern: &str| {
            let start = reply.find(pattern)? + pattern.len();
            let rest = &reply[start..];
            Some(rest[..rest.find(['"', ']'])?].to_owned())
        };
        let reply = match tool {
            "list_tabs" => {
                let mut tabs: Vec<String> = Vec::new();
                for line in reply.lines() {
                    match tabs.last_mut() {
                        Some(tab) if !line.starts_with('[') => {
                            tab.push('\n');
                            tab.push_str(line);
                        }
                        _ => tabs.push(line.to_owned()),
                    }
                }
                let listed = reply
                    .lines()
                    .find(|line| line.contains("] * "))
                    .and_then(|line| line.strip_prefix('[')?.split(']').next())
                    .map(str::to_owned);
                remembered.extend(listed.map(|id| ("$first", id)));
                tabs.sort_by_key(|tab| tab.split_once("] ").map(|(_, rest)| rest.to_owned()));
                tabs.join("\n") + "\n"
            }
            _ => reply.clone(),
        };
        match tool {
            "new_tab" => remembered.extend(first_match("[").map(|id| ("$new", id))),
            "download_start" => {
                remembered.extend(first_match("\"id\":\"").map(|id| ("$download", id)));
            }
            _ => {}
        }
        let arguments: Value =
            serde_json::from_str(&located(&arguments.to_string(), &origin, &scratch_text)).unwrap();
        let line = json!({
            "tool": tool,
            "arguments": arguments,
            "answered": answered,
            "reply": stable(&reply, &origin, &scratch_text),
        });
        transcript.push_str(&line.to_string());
        transcript.push('\n');
    }
    let _ = client.cancel().await;
    served.abort();
    let _ = std::fs::remove_dir_all(&scratch);
    let decoded = super::decoded::take();
    let drift: Vec<String> = decoded
        .iter()
        .filter_map(|(cmd, outcome)| {
            outcome
                .as_ref()
                .err()
                .map(|error| format!("{cmd}: {error}"))
        })
        .collect();
    assert!(
        drift.is_empty(),
        "engine replies drifted from their declared result types:\n{}",
        drift.join("\n")
    );
    let decoded: std::collections::BTreeSet<&str> =
        decoded.iter().map(|(cmd, _)| cmd.as_str()).collect();
    let undecoded: Vec<&str> = eoka_protocol::all_operations()
        .iter()
        .map(|operation| operation.cmd)
        .filter(|cmd| !decoded.contains(cmd))
        .collect();
    assert_eq!(
        undecoded, UNDECODED_ENGINE_RESULTS,
        "the set of operations whose engine replies this sweep decodes changed"
    );
    assert_locked("replies.jsonl", &transcript);
}

const UNDECODED_ENGINE_RESULTS: &[&str] = &[
    "session_hello",
    "api_compile",
    "api_call",
    "api_export",
    "back",
    "forward",
    "history_go",
    "reload",
    "emulate",
    "get_attribute",
    "click_shadow",
    "recording_start",
    "recording_get",
    "recording_stop",
    "recording_cancel",
    "live_view",
    "live_stop",
    "handoff",
    "handoff_wait",
    "click",
    "dblclick",
    "fill",
    "select",
    "hover",
    "key",
    "frames",
    "frame_eval",
    "headers",
    "tab_attach",
    "clone_from",
    "fake_camera",
    "wasm_info",
    "wasm_read",
    "wasm_write",
    "wasm_find",
    "intercept_add",
    "intercept_list",
    "intercept_remove",
    "intercept_log",
    "js_mode",
    "js_allow",
    "js_block",
    "js_remove",
    "js_list",
    "network_record_start",
    "network_record_stop",
    "network_record_status",
    "network_log",
    "network_show",
    "network_replay",
    "network_wait",
    "network_export",
    "network_clear",
    "shutdown",
    "captcha_datadome",
    "captcha_turnstile",
];

#[tokio::test]
#[ignore = "requires Chrome; an operation the engine admitted is cancelled from an MCP tool"]
async fn an_operation_started_by_the_engine_can_be_cancelled_from_mcp() {
    use eoka_server::eoka::{Action, ActionOptions, Expectation, LocatorSpec};
    let server = EokaServer::listing(false);
    let client = connect(server.clone()).await;
    call(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>one</title><button id='b'>Press</button>"}),
    )
    .await
    .unwrap();
    let (page, engine_operations) = {
        let engine = server.engine.lock().await;
        (engine.current_page().unwrap(), engine.operation_manager())
    };
    let id = uuid::Uuid::new_v4().to_string();
    let mut options: ActionOptions = serde_json::from_value(json!({"timeout_ms": 20000})).unwrap();
    options.expect = Some(Expectation::Text {
        target: LocatorSpec::css("#never"),
        value: "never".into(),
        contains: false,
    });
    engine_operations
        .submit(
            page,
            id.clone(),
            Action::Click {
                target: LocatorSpec::css("#b"),
                human: false,
                double: false,
            },
            options,
        )
        .await
        .unwrap();
    let cancelled = call(&client, "operation_cancel", json!({"id": id}))
        .await
        .unwrap();
    assert_ne!(cancelled.is_error, Some(true), "{}", text(&cancelled));
    let waited = call(
        &client,
        "operation_wait",
        json!({"id": id, "timeout_ms": 5000}),
    )
    .await
    .unwrap();
    assert!(
        !text(&waited).contains("\"state\":\"running\""),
        "{}",
        text(&waited)
    );
    call(&client, "close", json!({})).await.unwrap();
    let _ = client.cancel().await;
}

#[tokio::test]
#[ignore = "requires Chrome; an engine tool notices a lost browser and the next navigation relaunches"]
async fn a_lost_browser_is_noticed_by_an_engine_tool_and_relaunched() {
    let server = EokaServer::listing(false);
    let client = connect(server.clone()).await;
    call(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>one</title><p>first</p>"}),
    )
    .await
    .unwrap();
    let page = server.engine.lock().await.current_page().unwrap();
    page.session().transport().close().await.unwrap();
    let lost = call(&client, "page_text", json!({})).await.unwrap();
    assert_eq!(lost.is_error, Some(true), "{}", text(&lost));
    assert!(text(&lost).contains("browser_lost"), "{}", text(&lost));
    assert!(text(&lost).contains("Chrome exited"), "{}", text(&lost));
    assert!(!server.engine.lock().await.is_open());
    let relaunched = call(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>two</title><p>second</p>"}),
    )
    .await
    .unwrap();
    assert_ne!(relaunched.is_error, Some(true), "{}", text(&relaunched));
    let read = call(&client, "page_text", json!({})).await.unwrap();
    assert!(text(&read).contains("second"), "{}", text(&read));
    call(&client, "close", json!({})).await.unwrap();
    let _ = client.cancel().await;
}

#[tokio::test]
#[ignore = "requires Chrome; a hung page is reported without relaunching the browser"]
async fn a_hung_page_does_not_relaunch_the_browser() {
    let server = EokaServer::listing(false);
    let client = connect(server.clone()).await;
    call(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>hung</title><p>busy</p><script>setTimeout(()=>{for(;;){}},300)</script>"}),
    )
    .await
    .unwrap();
    let before = server.engine.lock().await.current_page().unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let stuck = call(&client, "page_text", json!({})).await.unwrap();
    assert_eq!(stuck.is_error, Some(true), "{}", text(&stuck));
    assert!(!text(&stuck).contains("browser_lost"), "{}", text(&stuck));
    assert!(server.engine.lock().await.is_open());
    assert!(!before.session().transport().is_closed());
    call(&client, "close", json!({})).await.unwrap();
    let _ = client.cancel().await;
}
