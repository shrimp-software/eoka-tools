use eoka_runner::{Config, Runner};
use serde_json::json;

#[tokio::test]
#[ignore = "requires Chrome; runner action routing and Unicode logging"]
async fn durable_workflow_handles_unicode_debug_logs_and_large_scrolls() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_test_writer()
        .try_init()
        .unwrap();
    let unicode = "😀".repeat(20);
    let html = "<input id='name'><select id='choice'><option value='a'>First</option><option value='b'>Second</option></select><button id='save' onclick=\"window.hits=(window.hits||0)+1;document.getElementById('status').textContent='Saved'\">Save</button><p id='status'>Pending</p>";
    let config = Config::parse(&json!({
        "name": "Durable runner regression",
        "browser": {"headless": true},
        "target": {"url": format!("data:text/html,{html}")},
        "actions": [
            {"fill": {"selector": "#name", "value": "Ada"}},
            {"type": {"selector": "#name", "value": " Lovelace", "expect": {
                "kind": "value", "target": {"query": {"kind": "css", "selector": "#name"}}, "value": "Ada Lovelace"
            }}},
            {"select": {"selector": "#choice", "value": "Second"}},
            {"hover": {"selector": "#save"}},
            {"click": {"selector": "#save", "expect": {
                "kind": "text", "target": {"query": {"kind": "css", "selector": "#status"}}, "value": "Saved"
            }}},
            {"execute": {"js": format!("window.note='{unicode}'")}},
            {"scroll": {"direction": "down", "amount": i32::MAX}},
            {"scroll_to": {"selector": "#save"}}
        ],
        "success": {"all": [{"text_contains": "Saved"}]}
    }).to_string()).unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let result = runner.run(&config).await.unwrap();
    assert!(result.success, "{result:?}");
    assert_eq!(result.actions_executed, 8);
    assert_eq!(result.retries, 0);
    let state: serde_json::Value = runner.page().eval("({name:document.getElementById('name').value,choice:document.getElementById('choice').value,hits:window.hits,note:window.note})").await.unwrap();
    assert_eq!(state["name"], "Ada Lovelace");
    assert_eq!(state["choice"], "b");
    assert_eq!(state["hits"], 1);
    assert_eq!(state["note"], unicode);
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; disabled retry behavior"]
async fn retry_settings_cannot_replay_a_workflow() {
    let config = Config::parse(
        &json!({
            "name": "Retry policy regression",
            "browser": {"headless": true},
            "target": {"url": "data:text/html,unexpected navigation"},
            "on_failure": {"retry": {"attempts": 2, "delay_ms": 1}}
        })
        .to_string(),
    )
    .unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    assert!(runner
        .run(&config)
        .await
        .unwrap_err()
        .to_string()
        .contains("Whole-workflow retries are disabled"));
    assert_eq!(runner.page().url().await.unwrap(), "about:blank");
    runner.close().await.unwrap();
}

fn serve(listener: std::net::TcpListener, body: String) {
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let body = body.clone();
            std::thread::spawn(move || {
                let mut request = [0u8; 4096];
                let _ = std::io::Read::read(&mut stream, &mut request);
                let _ = std::io::Write::write_all(
                    &mut stream,
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
            });
        }
    });
}

#[tokio::test]
#[ignore = "requires Chrome; a perform step finds its cross-site iframe by address"]
async fn a_perform_step_acts_inside_the_iframe_its_frame_address_names() {
    let shop = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let auth = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let login = format!(
        "http://localhost:{}/login",
        auth.local_addr().unwrap().port()
    );
    let start = format!("http://127.0.0.1:{}/", shop.local_addr().unwrap().port());
    serve(
        auth,
        "<!doctype html><label>Email <input id=email></label><button onclick=\"parent.postMessage(document.getElementById('email').value, '*')\">Sign in</button>".into(),
    );
    serve(
        shop,
        format!("<!doctype html><p id=result></p><iframe src='{login}?state=1'></iframe><script>addEventListener('message', event => {{ document.getElementById('result').textContent = event.data; }});</script>"),
    );
    let email = json!({"query": {"kind": "label", "text": "Email"}, "frame_id": "@frame"});
    let config = Config::parse(
        &json!({
            "name": "Framed login",
            "browser": {"headless": true},
            "target": {"url": start},
            "actions": [
                {"perform": {"frame": {"url": login}, "action": {"kind": "fill", "target": email, "value": "ada@x.test"}}},
                {"perform": {"frame": {"url": login}, "action": {"kind": "click", "target": {"query": {"kind": "role", "role": "button", "name": "Sign in"}, "frame_id": "@frame"}},
                    "options": {"expect": {"kind": "text", "target": {"query": {"kind": "css", "selector": "#result"}}, "value": "ada@x.test"}}}}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let result = runner.run(&config).await.unwrap();
    assert!(result.success, "{result:?}");
    assert_eq!(result.actions_executed, 2);
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; an exploratory perform step is sent without an expectation"]
async fn an_exploratory_perform_step_needs_only_to_be_sent() {
    let html = "<button onclick=\"window.hits=(window.hits||0)+1\">More</button>";
    let more = json!({"kind": "click", "target": {"query": {"kind": "text", "text": "More"}}});
    let parse = |exploratory: bool| {
        Config::parse(
            &json!({
                "name": "Exploratory click",
                "browser": {"headless": true},
                "target": {"url": format!("data:text/html,{html}")},
                "actions": [{"perform": {"action": more, "exploratory": exploratory}}]
            })
            .to_string(),
        )
        .unwrap()
    };
    let mut runner = Runner::new(&parse(true).browser).await.unwrap();
    let result = runner.run(&parse(true)).await.unwrap();
    assert!(result.success, "{result:?}");
    assert_eq!(result.actions_executed, 1);
    let hits: u64 = runner.page().eval("window.hits").await.unwrap();
    assert_eq!(hits, 1);
    let strict = runner.run(&parse(false)).await;
    assert!(
        strict.is_err() || !strict.as_ref().unwrap().success,
        "{strict:?}"
    );
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; runner YAML through script run"]
async fn runner_yaml_runs_on_a_session_page_and_names_the_failed_step() {
    use eoka_protocol::{OperationStatus, Reply, ScriptRunArgs};
    let config = Config::parse("name: host\ntarget: { url: 'about:blank' }\n").unwrap();
    let runner = Runner::new(&config.browser).await.unwrap();
    let run = |yaml: &str| ScriptRunArgs {
        yaml: yaml.to_owned(),
        name: None,
        params: [("who".to_owned(), "Ada".to_owned())].into(),
        fast: false,
        timeout_ms: 60_000,
        base_dir: None,
    };
    let page =
        "data:text/html,<input id=name><button id=go onclick=s.textContent=this.id>Go</button><p id=s>wait</p>";
    let passing = format!("name: session\nparams: {{ who: {{ required: true }} }}\ntarget: {{ url: '{page}' }}\nactions:\n  - fill: {{ selector: '#name', value: '${{who}}' }}\n  - wait: {{ ms: 10 }}\n  - click: {{ selector: '#go', expect: {{ kind: text, target: 'css:#s', value: go }} }}\nsuccess: {{ all: [ {{ text_contains: Go }} ] }}\n");
    let hook = eoka_runner::in_session();
    let answer = hook(runner.page().clone(), run(&passing)).await;
    let Ok(Reply::Script(result, None)) = answer else {
        panic!("the runner YAML did not run: {answer:?}");
    };
    assert_eq!((result.total, result.completed), (4, 4));
    assert_eq!(result.status, OperationStatus::VerifiedComplete);
    let value: String = runner
        .page()
        .eval("document.getElementById('name').value")
        .await
        .unwrap();
    assert_eq!(value, "Ada");

    let failing = passing
        .replace("'#go'", "'#missing'")
        .replace("expect:", "timeout_ms: 500, expect:");
    let Ok(Reply::Script(result, Some(detail))) = hook(runner.page().clone(), run(&failing)).await
    else {
        panic!("a failing step must still answer with a script result");
    };
    assert_eq!(detail.code, "script_step_failed");
    let failed = result.failed_step.unwrap();
    assert_eq!(
        (failed.step.index, failed.step.action.as_str()),
        (4, "click")
    );
    assert_eq!(failed.status, OperationStatus::NotDispatched);
    assert!(failed.operation_id.is_some());
    assert_eq!(result.completed, 3);
    assert!(result.remaining.is_empty());

    let debounced = "data:text/html,<input id=name><button id=go>Go</button><p id=s>wait</p><script>let kept='',t,moves=0;onmousemove=()=>moves++;document.getElementById('name').oninput=e=>{clearTimeout(t);t=setTimeout(()=>kept=e.target.value,300)};go.onclick=()=>s.textContent='saw '+kept</script>".replace('\'', "\"");
    let yaml = format!("name: debounced\nparams: {{ who: {{ required: true }} }}\ntarget: {{ url: '{debounced}' }}\nactions:\n  - if_selector_exists: {{ selector: '#name', then: [ {{ fill: {{ selector: '#name', value: '${{who}}' }} }} ] }}\n  - click: {{ selector: '#go', expect: {{ kind: text, target: 'css:#s', value: saw Ada }} }}\n");
    let fast = ScriptRunArgs {
        fast: true,
        ..run(&yaml)
    };
    let answer = hook(runner.page().clone(), fast).await;
    assert!(matches!(answer, Ok(Reply::Script(_, None))), "{answer:?}");
    let moves: u64 = runner.page().eval("moves").await.unwrap();
    assert!(moves <= 2, "{moves} pointer moves");
    runner.close().await.unwrap();
}
