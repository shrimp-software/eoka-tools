use super::surface::{call, connect, serve, text, Client};
use super::EokaServer;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

async fn answer(client: &Client, tool: &str, arguments: Value) -> (bool, String) {
    match call(client, tool, arguments).await {
        Ok(result) => (result.is_error != Some(true), text(&result)),
        Err(error) => (false, error),
    }
}

async fn done(client: &Client, tool: &str, arguments: Value) -> String {
    let (ok, reply) = answer(client, tool, arguments).await;
    assert!(ok, "{tool} failed: {reply}");
    reply
}

async fn failed(client: &Client, tool: &str, arguments: Value) -> String {
    let (ok, reply) = answer(client, tool, arguments).await;
    assert!(!ok, "{tool} should have failed: {reply}");
    reply
}

fn data(reply: &str) -> Value {
    let parsed: Value =
        serde_json::from_str(reply).unwrap_or_else(|_| Value::String(reply.to_owned()));
    match parsed.get("data") {
        Some(data) if parsed.get("ok").is_some() => data.clone(),
        _ => parsed,
    }
}

fn target(view: &str, control: &str) -> String {
    view.lines()
        .find(|line| line.contains(control))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("{control} not in {view}"))
        .to_owned()
}

async fn page_value(client: &Client, code: &str) -> Value {
    data(&done(client, "eval", json!({"code": code})).await)
}

fn tab_entries(listing: &str) -> Vec<String> {
    let lines: Vec<&str> = listing.lines().collect();
    let mut entries: Vec<String> = lines.chunks(2).map(|entry| entry.join("\n")).collect();
    entries.sort();
    entries
}

async fn finish(client: Client) {
    done(&client, "close", json!({})).await;
    let _ = client.cancel().await;
}

#[tokio::test]
#[ignore = "requires Chrome; MCP agent loop"]
async fn actions_work_without_ids_and_find_fields_by_label() {
    let client = connect(EokaServer::listing(false)).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<label>Name<input id=name></label><button id=go onclick=\"document.body.insertAdjacentHTML('beforeend','<p id=done>Done</p>')\">Join</button>"}),
    )
    .await;

    let fill = done(&client, "fill", json!({"target": "Name", "value": "Ada"})).await;
    assert!(fill.starts_with("fill: verified ("), "{fill}");
    assert_eq!(
        page_value(&client, "() => document.querySelector('#name').value").await,
        "Ada"
    );

    let unverified = done(&client, "click", json!({"target": "Join"})).await;
    let operation = unverified
        .lines()
        .next()
        .and_then(|line| line.split("; operation ").nth(1))
        .unwrap_or_default();
    assert!(
        unverified.starts_with("click: outcome_unknown") && unverified.contains("not verified"),
        "{unverified}"
    );
    assert!(uuid::Uuid::parse_str(operation).is_ok(), "{unverified}");
    assert_eq!(
        page_value(&client, "() => !!document.querySelector('#done')").await,
        true
    );
    done(
        &client,
        "exec",
        json!({"code": "() => { document.querySelector('#done').remove() }"}),
    )
    .await;

    let click = done(
        &client,
        "click",
        json!({
            "target": "Join",
            "expect": {"kind": "visible", "target": {"query": {"kind": "css", "selector": "#done"}}}
        }),
    )
    .await;
    assert!(click.starts_with("click: verified"), "{click}");
    let step = done(
        &client,
        "agent_step",
        json!({"action": {"kind": "fill", "target": "Name", "text": "Grace"}}),
    )
    .await;
    assert!(step.starts_with("fill: verified"), "{step}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; MCP agent loop"]
async fn mcp_agent_step_returns_fresh_state_and_preserves_unchanged_targets() {
    let client = connect(EokaServer::listing(false)).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<label>Name<input id=name></label><button id=go>Save</button><p id=status></p>"}),
    )
    .await;
    done(
        &client,
        "exec",
        json!({"code": "() => { window.hits = 0; document.querySelector('#go').onclick = () => { window.hits++; document.querySelector('#status').textContent = 'Saved' } }"}),
    )
    .await;
    let view = done(&client, "agent_observe", json!({})).await;
    let field = target(&view, "textbox \"Name\"");
    let button = target(&view, "button \"Save\"");
    let fill = done(
        &client,
        "agent_step",
        json!({"action": {"kind": "fill", "target": field, "text": "Ada"}}),
    )
    .await;
    assert!(fill.starts_with("fill: verified"), "{fill}");
    assert!(!fill.contains(&format!("- {button}")), "{fill}");
    let click = done(
        &client,
        "agent_step",
        json!({
            "action": {"kind": "click", "target": button},
            "expect": {"kind": "text", "target": {"query": {"kind": "css", "selector": "#status"}}, "value": "Saved"}
        }),
    )
    .await;
    assert!(click.starts_with("click: verified"), "{click}");
    assert!(click.contains("\ntext: Saved\n"), "{click}");
    assert_eq!(page_value(&client, "() => window.hits").await, 1);

    done(
        &client,
        "exec",
        json!({"code": "() => { document.querySelector('#go').onclick = () => { window.hits++; const child = window.open('about:blank'); child.document.body.innerHTML = '<button id=ready>Ready</button>' } }"}),
    )
    .await;
    let request = json!({
        "operation_id": uuid::Uuid::new_v4().to_string(),
        "action": {"kind": "click", "target": button},
        "expect": {"kind": "visible", "target": {"query": {"kind": "css", "selector": "#ready"}}}
    });
    let first = done(&client, "agent_step", request.clone()).await;
    let second = done(&client, "agent_step", request).await;
    assert_eq!(first.lines().next(), second.lines().next());
    assert!(first.contains(" button \"Ready\""), "{first}");
    let popup = first
        .lines()
        .find(|line| line.starts_with('*'))
        .unwrap_or_else(|| panic!("no selected tab: {first}"));
    let first_tab = first
        .lines()
        .find(|line| line.starts_with(' ') && line.contains("data:"))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("no opener tab: {first}"))
        .to_owned();
    assert!(!popup.contains("data:"), "{first}");
    done(&client, "switch_tab", json!({"tab_id": first_tab})).await;
    assert_eq!(page_value(&client, "() => window.hits").await, 2);
    finish(client).await;
}

const LONG_LISTS: &str = r#"() => {
    const options = (names) => names.map((name) => `<option value="v-${name}">${name}</option>`).join('');
    const towns = Array.from({ length: 60 }, (_, n) => `Town ${n + 1}`);
    document.body.innerHTML = `
        <label>Country<select id=country><option value="">Choose…</option>
            <optgroup label=Europa>${options(['Österreich', 'España', 'Côte d’Ivoire', '日本国', 'United Kingdom'])}</optgroup>
            <optgroup label=Closed disabled>${options(['Atlantis'])}</optgroup>
            <option disabled value=x>Untied Kingdom</option>
            <option value=il>Springfield</option><option value=ma>Springfield</option>
            ${options(towns)}</select></label>
        <label>Towns<select id=towns multiple>${options(towns)}</select></label>
        <label>Few<select id=few multiple>${options(['One', 'Two'])}</select></label>
        <select id=unnamed>${options(towns)}</select>`;
    document.querySelector('#country').value = 'v-Town 60';
    for (const index of [40, 50]) document.querySelector('#towns').options[index].selected = true;
    document.querySelector('#few').options[1].selected = true;
}"#;

#[tokio::test]
#[ignore = "requires Chrome; long drop-downs are cut and stay selectable"]
async fn long_drop_downs_are_cut_until_asked_for_and_any_option_can_be_selected() {
    let client = connect(EokaServer::listing(true)).await;
    done(&client, "navigate", json!({"url": "about:blank"})).await;
    done(&client, "exec", json!({"code": LONG_LISTS})).await;

    let view = done(&client, "agent_observe", json!({})).await;
    for expected in [
        "combobox \"Country\" value=\"Town 60\" options \"Choose…\" \"Österreich\" \"España\" \"Côte d’Ivoire\" \"日本国\" and 65 more\n",
        "listbox \"Towns\" value=\"Town 41, Town 51\" options \"Town 1\" \"Town 2\" \"Town 3\" \"Town 4\" \"Town 5\" and 55 more\n",
        "listbox \"Few\" options \"One\" \"Two\"\n",
        "combobox \"\" value=\"Town 1\" options ",
    ] {
        assert!(view.contains(expected), "{expected} not in {view}");
    }
    assert_eq!(view.matches("long lists are cut").count(), 1, "{view}");

    for filter in [json!({"name": "country"}), json!({"role": "combobox"})] {
        let whole = done(&client, "agent_observe", filter).await;
        assert!(whole.contains("\"Town 59\" \"Town 60\"\n"), "{whole}");
        assert!(whole.contains("\"Untied Kingdom\" \"Springfield\" \"Springfield\""));
        assert!(!whole.contains(" more"), "{whole}");
    }
    let found = done(&client, "find_text", json!({"text": "Country"})).await;
    assert!(found.contains("\"Town 59\" \"Town 60\"\n"), "{found}");

    let step = |label: &str| json!({"action": {"kind": "select", "target": "css:#country", "value": label}});
    for label in ["日本国", "Town 37"] {
        let picked = done(&client, "agent_step", step(label)).await;
        assert!(picked.starts_with("select: verified"), "{picked}");
        assert!(
            picked.contains(&format!("combobox \"Country\" value=\"{label}\"")),
            "{picked}"
        );
        assert!(picked.contains(" and 65 more\n"), "{picked}");
    }

    for (wrong, closest) in [
        ("osterreich", "\"Österreich\""),
        ("Republic of Côte d'Ivoire", "\"Côte d’Ivoire\""),
        ("日本", "\"日本国\""),
        ("Untied Kingdom", "\"United Kingdom\""),
        ("town 6", "\"Town 6\", \"Town 60\""),
        (
            "Springfield",
            "\"Springfield\" (value \"il\"), \"Springfield\" (value \"ma\")",
        ),
    ] {
        let refused = failed(&client, "agent_step", step(wrong)).await;
        assert!(
            refused.contains(&format!("; closest of 68 options: {closest}")),
            "{refused}"
        );
        assert!(refused.contains("not_dispatched"), "{refused}");
        assert!(
            refused.contains("hint: Retry with one of these options"),
            "{refused}"
        );
    }
    let refused = failed(&client, "agent_step", step("Ελλάδα")).await;
    assert!(
        refused.contains("; none is similar; first 10 of 68 options: \"Choose…\", \"Österreich\""),
        "{refused}"
    );
    let refused = failed(&client, "agent_step", step("Atlantis")).await;
    assert!(!refused.contains("options: \"Atlantis\""), "{refused}");
    let refused = failed(
        &client,
        "agent_step",
        json!({"action": {"kind": "select", "target": "css:#few", "value": "Three"}}),
    )
    .await;
    assert!(
        refused.contains("\"Three\"; options: One, Two\n"),
        "{refused}"
    );
    let refused = failed(
        &client,
        "select",
        json!({"target": "Country", "value": "il-"}),
    )
    .await;
    assert!(
        refused.contains("\"Springfield\" (value \"il\")"),
        "{refused}"
    );
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; catalog tools run on the MCP session's current tab"]
async fn catalog_tools_share_the_mcp_browser_and_current_tab() {
    let client = connect(EokaServer::listing(false)).await;
    failed(&client, "content", json!({})).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>one</title><h1 id='h'>Heading</h1><a href='/next'>next</a>"}),
    )
    .await;
    let content = done(&client, "content", json!({})).await;
    assert!(content.contains("Heading"), "{content}");
    let attribute = done(
        &client,
        "get_attribute",
        json!({"selector": "a", "name": "href"}),
    )
    .await;
    assert!(attribute.contains("/next"), "{attribute}");
    failed(&client, "get_text", json!({})).await;
    let absent = failed(&client, "get_text", json!({"selector": "#absent"})).await;
    assert!(absent.starts_with("element_not_found: "), "{absent}");
    let reload = done(&client, "reload", json!({})).await;
    assert!(reload.starts_with("reload: verified"), "{reload}");
    let info = done(&client, "page_info", json!({})).await;
    assert!(info.contains("one"), "{info}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; durable navigation diagnostic"]
async fn intercepted_click_keeps_durable_identity_and_does_not_replay() {
    let client = connect(EokaServer::listing(false)).await;
    let navigation = uuid::Uuid::new_v4().to_string();
    done(
        &client,
        "navigate",
        json!({
            "operation_id": navigation,
            "url": "data:text/html,<button id='save' onclick=\"window.clicks=(window.clicks||0)+1;history.pushState({},'',String.fromCharCode(35)+'report');document.getElementById('status').textContent='Saved'\">Save</button><p id='status'></p>"
        }),
    )
    .await;
    let navigated = done(
        &client,
        "operation_wait",
        json!({"id": navigation, "timeout_ms": 30000}),
    )
    .await;
    assert!(navigated.starts_with("navigate: verified"), "{navigated}");
    let id = uuid::Uuid::new_v4().to_string();
    for _ in 0..2 {
        done(
            &client,
            "click_intercept_nav",
            json!({
                "target": "css:#save",
                "intercept_nav": "block",
                "operation_id": id,
                "expect": {"kind": "text", "target": {"query": {"kind": "css", "selector": "#status"}}, "value": "Saved"},
                "timeout_ms": 3000
            }),
        )
        .await;
        let waited = done(
            &client,
            "operation_wait",
            json!({"id": id, "timeout_ms": 3000}),
        )
        .await;
        assert!(waited.starts_with("click: verified"), "{waited}");
    }
    let result = page_value(
        &client,
        "() => ({clicks: window.clicks, nav: window.__eoka_nav, hash: location.hash})",
    )
    .await;
    assert_eq!(result["clicks"], 1, "{result}");
    assert_eq!(result["nav"]["url"], "#report", "{result}");
    assert_eq!(result["hash"], "", "{result}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; MCP observation and download evidence"]
async fn mcp_observation_and_download_failures_share_page_context() {
    let client = connect(EokaServer::listing(false)).await;
    let navigation = uuid::Uuid::new_v4().to_string();
    done(
        &client,
        "navigate",
        json!({
            "operation_id": navigation,
            "url": "data:text/html,<title>MCP fixture</title><h1>Unavailable</h1><p role='alert'>Transfer unavailable</p><button>Features</button>"
        }),
    )
    .await;
    let navigated = done(
        &client,
        "operation_wait",
        json!({"id": navigation, "timeout_ms": 30000}),
    )
    .await;
    assert!(navigated.starts_with("navigate: verified"), "{navigated}");
    let view = done(&client, "agent_observe", json!({})).await;
    let refused = failed(
        &client,
        "download_start",
        json!({
            "click": "text:Download",
            "output": std::env::temp_dir().join("eoka-mcp-not-created.bin"),
            "start_timeout_ms": 1000
        }),
    )
    .await;
    finish(client).await;
    assert!(view.starts_with("MCP fixture | data:"), "{view}");
    assert!(view.contains("\n! Transfer unavailable\n"), "{view}");
    assert_eq!(view.matches(" button ").count(), 1, "{view}");
    assert!(
        refused.contains("\nthe action was not attempted\n"),
        "{refused}"
    );
    assert!(refused.ends_with("\n! Transfer unavailable"), "{refused}");
}

#[tokio::test]
#[ignore = "requires Chrome; MCP scripts accept functions, expressions and statements once"]
async fn mcp_scripts_run_expressions_and_statements_exactly_once() {
    let client = connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": "about:blank"})).await;
    done(
        &client,
        "exec",
        json!({"code": "(() => { window.runs = (window.runs || 0) + 1 })()"}),
    )
    .await;
    done(
        &client,
        "exec",
        json!({"code": "const step = 1;\nwindow.runs += step;"}),
    )
    .await;
    failed(
        &client,
        "exec",
        json!({"code": "(window.runs += 1, JSON.parse('{'))"}),
    )
    .await;
    for (code, expected) in [
        ("window.runs", json!(3)),
        ("window.runs * 2;", json!(6)),
        ("const n = window.runs;\nreturn n + 1", json!(4)),
        ("await Promise.resolve({a: [1]})", json!({"a": [1]})),
        ("void (window.runs += 1)", json!(null)),
        ("window.runs += 1;\nconst unused = 0;", json!(5)),
        ("window.runs", json!(5)),
    ] {
        let value = data(&done(&client, "eval", json!({"code": code})).await);
        assert_eq!(value, expected, "{code}");
    }
    let sum = data(
        &done(
            &client,
            "eval",
            json!({"code": "(a, b) => a + b", "arguments": [2, 3]}),
        )
        .await,
    );
    assert_eq!(sum, json!(5));
    let arguments = failed(
        &client,
        "eval",
        json!({"code": "const x = 1;", "arguments": [1]}),
    )
    .await;
    assert!(
        arguments.contains("arguments need code that is a function"),
        "{arguments}"
    );
    let syntax = failed(&client, "eval", json!({"code": "const = 1"})).await;
    assert!(syntax.contains("does not parse"), "{syntax}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; MCP function execution contract"]
async fn mcp_functions_preserve_arguments_exceptions_and_limits() {
    let client = connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": "about:blank"})).await;
    for _ in 0..2 {
        let value = data(
            &done(
                &client,
                "eval",
                json!({
                    "code": "value=>{const local=value;return local}",
                    "arguments": [{"quoted": "é😀\""}]
                }),
            )
            .await,
        );
        assert_eq!(value["quoted"], "é😀\"", "{value}");
    }
    let thrown = failed(
        &client,
        "exec",
        json!({"code": "async()=>{throw new Error('mcp-fixture-exception')}"}),
    )
    .await;
    assert!(thrown.contains("mcp-fixture-exception"), "{thrown}");
    for code in [
        "()=>({missing:undefined})",
        "()=>({n:NaN})",
        "()=>9007199254740992",
        "()=>new Date(0)",
        "()=> 'é'.repeat(524288)",
    ] {
        failed(&client, "eval", json!({"code": code})).await;
    }
    let oversized = failed(
        &client,
        "eval",
        json!({"code": "()=> 'oversized'", "max_size": 2}),
    )
    .await;
    assert!(oversized.contains("byte limit"), "{oversized}");
    let unawaited = failed(&client, "exec", json!({"code": "()=>0", "no_await": true})).await;
    assert!(unawaited.contains("requires raw"), "{unawaited}");
    let (_, unknown) = answer(
        &client,
        "exec",
        json!({"code": "Promise.resolve(0)", "raw": true, "no_await": true}),
    )
    .await;
    assert!(unknown.contains("outcome_unknown"), "{unknown}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; a dialog or a silent server is diagnosed instead of timing out"]
async fn blocked_tabs_are_diagnosed_and_never_relaunch_the_browser() {
    let client = connect(EokaServer::listing(false)).await;
    let first = "data:text/html,<title>one</title><h1>Heading</h1>";
    done(&client, "navigate", json!({"url": first})).await;
    let tabs = done(&client, "list_tabs", json!({})).await;
    answer(
        &client,
        "exec",
        json!({"code": "setTimeout(() => alert('saved'), 100); 0", "raw": true}),
    )
    .await;
    let opened = Instant::now();
    let refused = loop {
        let (ok, reply) = answer(&client, "page_info", json!({})).await;
        if !ok {
            break reply;
        }
        assert!(
            opened.elapsed() < Duration::from_secs(5),
            "the dialog was never reported"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(refused.contains("dialog_open"), "{refused}");
    assert!(refused.contains("accept_dialog"), "{refused}");
    assert!(refused.contains("saved"), "{refused}");
    done(&client, "dismiss_dialog", json!({})).await;
    done(&client, "page_info", json!({})).await;

    let started = Instant::now();
    let interrupted = failed(
        &client,
        "eval",
        json!({"code": "() => new Promise(() => setTimeout(() => alert('later'), 300))"}),
    )
    .await;
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "a read in flight must be interrupted by the dialog"
    );
    assert!(interrupted.contains("dialog_open"), "{interrupted}");
    done(&client, "dismiss_dialog", json!({})).await;
    done(&client, "page_info", json!({})).await;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let silent = format!("http://{}/", listener.local_addr().unwrap());
    let held = tokio::spawn(async move {
        let mut connections = Vec::new();
        while let Ok((connection, _)) = listener.accept().await {
            connections.push(connection);
        }
    });
    let started = Instant::now();
    let (_, stalled) = answer(
        &client,
        "navigate",
        json!({"url": silent, "timeout_ms": 2000}),
    )
    .await;
    assert!(started.elapsed() < Duration::from_secs(15));
    assert!(stalled.contains("navigation_timeout"), "{stalled}");
    done(&client, "navigate", json!({"url": first})).await;
    let info = done(&client, "page_info", json!({})).await;
    assert!(info.contains("one"), "{info}");
    assert_eq!(
        tab_entries(&done(&client, "list_tabs", json!({})).await),
        tab_entries(&tabs),
        "the same browser and tab are still in use"
    );
    held.abort();
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; a dialog that opens before any page tool ran is still named"]
async fn a_dialog_that_opens_before_the_first_page_tool_is_reported() {
    let client = connect(EokaServer::listing(false)).await;
    done(
        &client,
        "new_tab",
        json!({"url": "data:text/html,<title>early</title><h1>Early</h1><script>setTimeout(() => alert('early'), 400)</script>"}),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let started = Instant::now();
    let refused = failed(&client, "page_text", json!({})).await;
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the open dialog was not known in advance: {refused}"
    );
    assert!(refused.contains("dialog_open"), "{refused}");
    assert!(refused.contains("early"), "{refused}");
    done(&client, "accept_dialog", json!({})).await;
    let read = done(&client, "page_text", json!({})).await;
    assert!(read.contains("Early"), "{read}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; operations can be listed and cancelled while a page tool is running"]
async fn operation_tools_answer_while_another_tool_holds_the_browser() {
    let client = connect(EokaServer::listing(false)).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>one</title><p>text</p>"}),
    )
    .await;
    let waiting = answer(
        &client,
        "wait_for_text",
        json!({"text": "never shown", "timeout": 8000}),
    );
    let asked = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let started = Instant::now();
        let listed = answer(&client, "operation_list", json!({"limit": 5})).await;
        let downloads = answer(&client, "download_list", json!({})).await;
        (listed, downloads, started.elapsed())
    };
    let (waited, (listed, downloads, elapsed)) = tokio::join!(waiting, asked);
    assert!(!waited.0, "{}", waited.1);
    assert!(listed.0, "{}", listed.1);
    assert!(downloads.0, "{}", downloads.1);
    assert!(
        elapsed < Duration::from_secs(3),
        "operation and download queries waited {elapsed:?} for the page tool"
    );
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; a browser launched after close starts without the old network recording"]
async fn a_relaunched_browser_does_not_inherit_the_old_network_recording() {
    let client = connect(EokaServer::listing(true)).await;
    let page = "data:text/html,<title>one</title><p>text</p>";
    done(&client, "navigate", json!({"url": page})).await;
    done(&client, "network_record_start", json!({})).await;
    done(&client, "reload", json!({})).await;
    let recording = data(&done(&client, "network_record_status", json!({})).await);
    assert_eq!(recording["status"]["active"], true, "{recording}");
    done(&client, "close", json!({})).await;

    done(&client, "navigate", json!({"url": page})).await;
    let relaunched = data(&done(&client, "network_record_status", json!({})).await);
    assert_eq!(relaunched["status"]["active"], false, "{relaunched}");
    assert_eq!(relaunched["status"]["entry_count"], 0, "{relaunched}");
    done(&client, "network_record_start", json!({})).await;
    let again = data(&done(&client, "network_record_status", json!({})).await);
    assert_eq!(again["status"]["active"], true, "{again}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; a queued call is held to the busy limit"]
async fn a_queued_call_is_refused_once_it_has_waited_the_busy_limit() {
    let mut server = EokaServer::listing(false);
    server.busy_limit = Duration::from_millis(700);
    let client = std::sync::Arc::new(connect(server).await);
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<p>busy</p>"}),
    )
    .await;
    let wait = |delay: u64| {
        let client = client.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            let started = Instant::now();
            let reply = answer(&client, "wait_ms", json!({"ms": 500})).await;
            (reply, started.elapsed())
        })
    };
    let first = wait(0);
    let second = wait(50);
    let third = wait(100);
    let (first, _) = first.await.unwrap();
    let (second, _) = second.await.unwrap();
    let ((ok, reply), waited) = third.await.unwrap();
    assert!(first.0, "{first:?}");
    assert!(second.0, "{second:?}");
    assert!(!ok, "the third call waited {waited:?} and ran: {reply}");
    assert!(reply.contains("daemon_busy"), "{reply}");
    assert!(waited < Duration::from_millis(1000), "{waited:?}");
    done(&client, "close", json!({})).await;
}

#[tokio::test]
async fn a_batch_cannot_navigate_to_a_local_file() {
    let client = connect(EokaServer::listing(false)).await;
    let reply = failed(
        &client,
        "batch",
        json!({"actions":[{"operation_id": uuid::Uuid::new_v4().to_string(),
            "action":{"kind":"navigate","url":"file:///etc/passwd"}}]}),
    )
    .await;
    assert!(reply.contains("file: URLs are blocked"), "{reply}");
    let _ = client.cancel().await;
}

#[tokio::test]
async fn script_tools_answer_before_any_browser_exists() {
    let client = connect(EokaServer::listing(false)).await;
    let shown = data(&done(&client, "script_show", json!({})).await);
    assert_eq!(shown, json!({"steps": [], "dropped": 0}));
    let refused = failed(&client, "script_save", json!({})).await;
    assert!(refused.contains("Nothing is recorded"), "{refused}");
    assert!(refused.contains("script_not_saved"), "{refused}");
    let cleared = data(&done(&client, "script_clear", json!({})).await);
    assert_eq!(cleared["cleared"], 0);
    let _ = client.cancel().await;
}

#[tokio::test]
#[ignore = "requires Chrome; MCP steps are recorded, saved and replayed"]
async fn mcp_steps_are_saved_as_a_script_and_replayed_with_new_values() {
    let client = connect(EokaServer::listing(false)).await;
    let page = "data:text/html,<label>Name<input id=name></label><button id=go onclick=\"document.querySelector('%23out').textContent=document.querySelector('%23name').value\">Join</button><button onclick=\"this.title='seen'\">Hint</button><p id=out></p>";
    done(&client, "navigate", json!({"url": page})).await;
    done(&client, "fill", json!({"target": "Name", "text": "Ada"})).await;
    done(&client, "click", json!({"target": "Hint"})).await;
    done(
        &client,
        "exec",
        json!({"code": "() => { document.querySelector('#out').textContent = '' }"}),
    )
    .await;
    let joined = json!({"kind": "text", "target": {"query": {"kind": "css", "selector": "#out"}}, "value": "Ada"});
    done(
        &client,
        "click",
        json!({"target": "Join", "expect": joined, "timeout_ms": 3000}),
    )
    .await;

    let shown = data(&done(&client, "script_show", json!({})).await);
    let steps = shown["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 4, "{shown}");
    assert_eq!(steps[2]["unverified"], true, "{shown}");
    assert!(steps[2]["options"].get("expect").is_none(), "{shown}");
    assert_eq!(steps[1]["command"], "fill");
    assert_eq!(
        steps[1]["action"]["target"]["query"],
        json!({"kind": "role", "role": "textbox", "name": "Name", "exact": true})
    );
    let saved = data(&done(&client, "script_save", json!({"name": "join"})).await);
    assert_eq!(saved["params"], json!(["name"]), "{saved}");
    let yaml = saved["yaml"].as_str().unwrap().to_owned();
    assert!(!yaml.contains("Ada"), "{yaml}");
    assert_eq!(yaml.matches("exploratory: true").count(), 1, "{yaml}");

    done(&client, "navigate", json!({"url": "about:blank"})).await;
    let replayed = data(
        &done(
            &client,
            "script_run",
            json!({"yaml": yaml, "params": {"name": "Grace"}}),
        )
        .await,
    );
    assert_eq!(replayed["completed"], 4, "{replayed}");
    let joined = page_value(&client, "() => document.querySelector('#out').textContent").await;
    assert_eq!(joined, "Grace");

    let missing = failed(&client, "script_run", json!({"yaml": yaml})).await;
    assert!(missing.contains("script_invalid"), "{missing}");
    assert!(missing.contains("`params`"), "{missing}");
    let broken = yaml.replace("text: Join", "text: Leave");
    assert_ne!(broken, yaml, "{yaml}");
    let healed = done(
        &client,
        "script_run",
        json!({"yaml": broken, "params": {"name": "Grace"}}),
    )
    .await;
    let healed = data(&healed);
    assert_eq!(
        healed["retargeted"][0]["recorded"], "text:Leave",
        "{healed}"
    );
    assert_eq!(healed["retargeted"][0]["used"], "css:#go", "{healed}");
    let mut listing = false;
    let broken: String = broken
        .lines()
        .filter(|line| {
            listing = *line == "    fallback:"
                || (listing && (line.starts_with("    - ") || line.starts_with("      ")));
            !listing
        })
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(!broken.contains("fallback"), "{broken}");
    let report = failed(
        &client,
        "script_run",
        json!({"yaml": broken, "params": {"name": "Grace"}}),
    )
    .await;
    let envelope: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(envelope["error_detail"]["code"], "script_step_failed");
    let stopped = &envelope["data"];
    assert_eq!(stopped["completed"], 3, "{report}");
    assert_eq!(stopped["failed_step"]["locator"], "text:Leave");
    assert!(stopped["observation"]["controls"].is_array(), "{report}");
    assert!(stopped["next"].as_str().unwrap().contains("`script_save`"));
    finish(client).await;
}

fn login_site(path: &str) -> (&'static str, &'static str) {
    let body = if path.starts_with("/login.html") {
        "<title>Log in</title><label>Email<input id=email></label><button onclick=\"remembered.value = 'yes'\">Remember me</button><input type=hidden id=remembered value=no><button onclick=\"setTimeout(() => location.href = '/account.html?u=' + encodeURIComponent(email.value) + '&r=' + remembered.value, 50)\">Log in</button>"
    } else if path.starts_with("/account.html") {
        "<title>Account</title><h1 id=who></h1><script>const query = new URLSearchParams(location.search); who.textContent = query.get('u') + ' ' + query.get('r')</script>"
    } else {
        "<title>Shop</title><h1>Shop</h1><a href=\"/login.html\">Sign in</a>"
    };
    ("text/html; charset=utf-8", body)
}

#[tokio::test]
#[ignore = "requires Chrome; an MCP click without expect is saved and replayed"]
async fn mcp_clicks_without_an_expectation_are_saved_and_replayed() {
    let (origin, served) = serve(login_site).await;
    let client = connect(EokaServer::listing(false)).await;
    let home = format!("{origin}/");
    done(&client, "navigate", json!({"url": home})).await;
    let clicked = done(&client, "click", json!({"target": "Sign in"})).await;
    assert!(clicked.contains("outcome_unknown"), "{clicked}");
    done(
        &client,
        "fill",
        json!({"target": "Email", "text": "ada@example.com"}),
    )
    .await;
    done(&client, "click", json!({"target": "Remember me"})).await;
    let account = json!({"kind": "url", "value": "/account.html", "contains": true});
    done(
        &client,
        "click",
        json!({"target": "Log in", "expect": account, "timeout_ms": 5000}),
    )
    .await;

    let saved = data(&done(&client, "script_save", json!({"name": "login"})).await);
    assert_eq!(saved["url"], home, "{saved}");
    assert_eq!(saved["steps"], 5, "{saved}");
    assert_eq!(saved["params"], json!(["email"]), "{saved}");
    let warnings = saved["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{saved}");
    let login = format!("{origin}/login.html");
    let warning = warnings[0].as_str().unwrap();
    assert!(warning.starts_with("step 2 (click)"), "{warning}");
    assert!(warning.contains(&login), "{warning}");
    let remembered = warnings[1].as_str().unwrap();
    assert!(remembered.starts_with("step 4 (click)"), "{remembered}");
    assert!(remembered.contains("exploratory"), "{remembered}");
    let yaml = saved["yaml"].as_str().unwrap().to_owned();
    assert!(yaml.contains("Sign in"), "{yaml}");
    assert!(!yaml.contains("ada@example.com"), "{yaml}");

    done(&client, "navigate", json!({"url": "about:blank"})).await;
    let replayed = data(
        &done(
            &client,
            "script_run",
            json!({"yaml": yaml, "params": {"email": "grace@example.com"}}),
        )
        .await,
    );
    assert_eq!(replayed["completed"], 5, "{replayed}");
    let who = page_value(&client, "() => document.querySelector('#who').textContent").await;
    assert_eq!(who, "grace@example.com yes");
    finish(client).await;
    served.abort();
}

#[tokio::test]
#[ignore = "requires Chrome; a kept MCP script is listed on navigate and runs by name"]
async fn a_kept_script_is_offered_by_navigate_and_runs_by_name() {
    let (origin, served) = serve(login_site).await;
    let client = connect(EokaServer::listing(false)).await;
    let login = format!("{origin}/login.html");
    done(&client, "navigate", json!({"url": login})).await;
    done(
        &client,
        "fill",
        json!({"target": "Email", "text": "ada@example.com"}),
    )
    .await;
    let account = json!({"kind": "url", "value": "/account.html", "contains": true});
    done(
        &client,
        "click",
        json!({"target": "Log in", "expect": account, "timeout_ms": 5000}),
    )
    .await;
    let name = format!("MCP log in {}", uuid::Uuid::new_v4().simple());
    let kept = data(&done(&client, "script_save", json!({"name": name, "keep": true})).await);
    let key = kept["kept"].as_str().unwrap().to_owned();
    assert!(key.starts_with("mcp-log-in-"), "{kept}");
    let listed = data(&done(&client, "script_list", json!({"url": login})).await);
    assert!(
        listed["scripts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|script| script["name"] == key.as_str() && script["params"] == json!(["email"])),
        "{listed}"
    );

    done(&client, "navigate", json!({"url": "about:blank"})).await;
    let offered = done(&client, "navigate", json!({"url": format!("{origin}/")})).await;
    assert!(offered.contains("kept scripts for this site"), "{offered}");
    assert!(offered.contains(&key), "{offered}");
    assert!(
        offered.contains("run: script_run with name and params"),
        "{offered}"
    );

    let replayed = data(
        &done(
            &client,
            "script_run",
            json!({"name": key, "params": {"email": "grace@example.com"}}),
        )
        .await,
    );
    assert_eq!(replayed["completed"], 3, "{replayed}");
    assert_eq!(
        replayed["observation"]["page"]["title"], "Account",
        "{replayed}"
    );
    let both = failed(
        &client,
        "script_run",
        json!({"name": key, "yaml": "name: x"}),
    )
    .await;
    assert!(both.contains("not both"), "{both}");
    finish(client).await;
    served.abort();
}

#[tokio::test]
#[ignore = "requires Chrome; replies on a big page stay bounded"]
async fn a_big_page_is_answered_in_pieces_that_join_into_the_whole() {
    let client = connect(EokaServer::with(super::routes::Listing::parse("all"))).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>Big</title><body></body>"}),
    )
    .await;
    done(&client, "exec", json!({"code": "() => { for (let i = 0; i < 3000; i++) { const button = document.createElement('button'); button.textContent = 'Row number ' + i; document.body.append(button, document.createElement('br')); } }"})).await;
    for tool in ["page_text", "content", "snapshot"] {
        let whole = done(&client, tool, json!({"max_chars": 500_000})).await;
        assert!(whole.contains("Row number 2999"), "{tool}");
        let mut joined = String::new();
        let mut pieces = 0;
        loop {
            let offset = joined.chars().count();
            let reply = done(&client, tool, json!({"offset": offset})).await;
            pieces += 1;
            let Some((piece, notice)) = reply.split_once("\n\n[cut at character ") else {
                joined.push_str(&reply);
                break;
            };
            assert_eq!(piece.chars().count(), 40_000, "{tool}");
            joined.push_str(piece);
            assert!(
                notice.ends_with(&format!(
                    "; continue with offset {}]",
                    joined.chars().count()
                )),
                "{tool}: {notice}"
            );
        }
        assert!(pieces > 1, "{tool}");
        assert_eq!(joined, whole, "{tool}");
    }
    let code = "() => 'x'.repeat(100000)";
    let value = done(&client, "eval", json!({"code": code})).await;
    assert_eq!(data(&value), "x".repeat(100_000));
    let picture = done(&client, "screenshot", json!({})).await;
    assert!(picture.len() < 45_000 && picture.contains("agent_observe lists every control"));
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; pieces of one reading come from one state of the page"]
async fn a_page_that_changes_between_pieces_does_not_mix_two_texts() {
    let client = connect(EokaServer::with(super::routes::Listing::parse("all"))).await;
    done(
        &client,
        "navigate",
        json!({"url": "data:text/html,<title>Feed</title><body></body>"}),
    )
    .await;
    done(&client, "exec", json!({"code": "() => { let added = 0; const add = (count) => { let rows = ''; for (let i = 0; i < count; i++) rows += '<p>Row ' + added++ + ' of the feed</p>'; document.body.insertAdjacentHTML('afterbegin', rows); }; add(6000); setInterval(() => add(1), 20); }"})).await;
    for tool in ["page_text", "read", "content", "snapshot"] {
        let mut joined = String::new();
        let mut totals = std::collections::BTreeSet::new();
        loop {
            let offset = joined.chars().count();
            let reply = call(&client, tool, json!({"offset": offset}))
                .await
                .unwrap();
            let shown = text(&reply);
            let Some((piece, _)) = shown.split_once("\n\n[cut at character ") else {
                joined.push_str(&shown);
                break;
            };
            joined.push_str(piece);
            totals.insert(
                serde_json::to_value(&reply).unwrap()["_meta"]["eoka/cut"]["total"]
                    .as_u64()
                    .unwrap(),
            );
        }
        assert_eq!(totals.len(), 1, "{tool}: {totals:?}");
        assert_eq!(
            totals.first().copied(),
            u64::try_from(joined.chars().count()).ok(),
            "{tool}"
        );
    }
    done(&client, "page_text", json!({})).await;
    done(
        &client,
        "exec",
        json!({"code": "() => { document.body.textContent = 'Short'; for (let i = 0; i < 99999; i++) clearInterval(i) }"}),
    )
    .await;
    let after = done(&client, "page_text", json!({"offset": 40_000})).await;
    assert!(after.contains("is past the end"), "{after}");
    finish(client).await;
}

#[tokio::test]
#[ignore = "requires Chrome; an idle page that keeps drawing rests until the next call"]
async fn a_server_rests_between_calls_and_wakes_for_the_next() {
    let mut server = EokaServer::listing(false);
    server.rest = eoka_server::rest::Rest::after(Duration::from_millis(100));
    let engine = server.engine.clone();
    let client = connect(server).await;
    let page = "data:text/html,<button id=b>Go</button><script>(function draw(){const until=performance.now()%2B3;while(performance.now()<until);b.style.opacity=Math.random();requestAnimationFrame(draw)})()</script>";
    done(&client, "navigate", json!({ "url": page })).await;
    let page = engine.lock().await.current_page().unwrap();
    tokio::time::timeout(Duration::from_mins(1), async {
        while page
            .eval::<String>("document.visibilityState")
            .await
            .unwrap()
            != "hidden"
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        page_value(&client, "document.visibilityState").await,
        "visible"
    );
    drop(page);
    finish(client).await;
}

const SIGN_IN: &str = "() => { const popup = `<title>popup</title><button id=allow onclick='window.close()'>Allow</button><button id=later onclick='setTimeout(window.close, 800)'>Later</button>`; document.title = 'app'; document.body.innerHTML = '<button id=signin>Sign in</button><button id=allow>Allow</button>'; window.hits = 0; document.querySelector('#allow').onclick = () => window.hits++; document.querySelector('#signin').onclick = () => { const child = window.open('about:blank'); child.document.write(popup); child.document.close() } }";

async fn sign_in_popup(client: &Client) {
    done(
        client,
        "click",
        json!({"target": "css:#signin",
            "expect": {"kind": "visible", "target": "css:#later"}}),
    )
    .await;
    assert_eq!(
        page_value(client, "() => document.title").await,
        "popup",
        "the session follows the popup"
    );
}

#[tokio::test]
#[ignore = "requires Chrome; a popup that closes itself gives the session back to its opener"]
async fn a_popup_that_closes_itself_is_named_and_no_input_reaches_its_opener() {
    let client = connect(EokaServer::listing(false)).await;
    done(&client, "navigate", json!({"url": "about:blank"})).await;
    done(&client, "exec", json!({"code": SIGN_IN})).await;

    sign_in_popup(&client).await;
    let closed = failed(
        &client,
        "click",
        json!({"target": "css:#allow", "expect": {"kind": "visible", "target": "text:Signed in"}}),
    )
    .await;
    assert!(
        closed.contains("target_closed") && closed.contains("\"app\""),
        "{closed}"
    );
    assert_eq!(page_value(&client, "() => window.hits").await, 0);

    for (tool, arguments) in [
        ("click", json!({"target": "css:#allow"})),
        ("page_text", json!({})),
        ("wait_for_text", json!({"text": "Allow"})),
        ("reload", json!({})),
    ] {
        sign_in_popup(&client).await;
        done(&client, "click", json!({"target": "css:#later"})).await;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
        while tab_entries(&done(&client, "list_tabs", json!({})).await)
            .iter()
            .any(|tab| tab.contains("popup"))
        {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the popup never closed"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let refused = failed(&client, tool, arguments).await;
        assert!(
            refused.contains("target_closed") && refused.contains("was not started"),
            "{tool}: {refused}"
        );
        assert_eq!(page_value(&client, "() => window.hits").await, 0, "{tool}");
    }
    let clicked = done(&client, "click", json!({"target": "css:#allow"})).await;
    assert!(clicked.starts_with("click: outcome_unknown"), "{clicked}");
    assert_eq!(page_value(&client, "() => window.hits").await, 1);
    finish(client).await;
}
