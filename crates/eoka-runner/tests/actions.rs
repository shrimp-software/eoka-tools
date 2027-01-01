#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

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
                if request.starts_with(b"GET /slow") {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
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

#[derive(Clone, Default)]
struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

async fn clicks_tried(
    runner: &mut Runner,
    html: &str,
    step: serde_json::Value,
) -> (usize, Result<(), String>) {
    let config = Config::parse(
        &json!({
            "name": "Cookie banner",
            "browser": {"headless": true},
            "target": {"url": format!("data:text/html,{html}")},
            "actions": [{"try_click_any": step}]
        })
        .to_string(),
    )
    .unwrap();
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let result = runner.run(&config).await;
    drop(guard);
    let lines = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    (
        lines.matches("Trying durable click candidate").count(),
        match result {
            Ok(result) if result.success => Ok(()),
            Ok(result) => Err(format!("{result:?}")),
            Err(error) => Err(error.to_string()),
        },
    )
}

const BANNER: &str = "<body><p id=clicked></p><script>const banner=(label,root=document.body)=>{const b=document.createElement('button');b.textContent=label;b.onclick=()=>clicked.textContent=label;root.append(b);return b}</script>";

fn clicked(label: &str) -> serde_json::Value {
    json!({"kind": "text", "target": "css:#clicked", "value": label})
}

#[tokio::test]
#[ignore = "requires Chrome; try_click_any runs an action only for a candidate on the page"]
async fn a_banner_step_tries_only_the_candidates_on_the_page() {
    let config = Config::parse("name: host\ntarget: { url: 'about:blank' }\n").unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let texts = [
        "Accept",
        "Accept All",
        "OK",
        "Got it",
        "I agree",
        "Allow all",
        "Agree",
        "Continue",
        "Close",
        "Dismiss",
        "Fine",
    ];
    let absent = json!({"selectors": ["#cookies"], "texts": texts, "expect": clicked("Accept")});
    let (tried, result) = clicks_tried(&mut runner, BANNER, absent).await;
    assert_eq!((tried, result), (0, Ok(())));

    let gone = json!({"texts": texts, "expect": {"kind": "hidden", "target": "css:#cookies"}});
    let (tried, result) = clicks_tried(&mut runner, BANNER, gone.clone()).await;
    assert_eq!((tried, result), (0, Ok(())));
    let html = format!("{BANNER}<button>OK</button>");
    let (tried, result) = clicks_tried(&mut runner, &html, gone).await;
    assert_eq!(tried, 1);
    assert!(result.unwrap_err().contains("proves a new result"));

    let places = [
        "banner('Accept All cookies')",
        "banner('Accept All cookies').innerHTML='<b>Accept</b><br>All cookies'",
        "banner('Accept All cookies',document.body.appendChild(document.createElement('div')).attachShadow({mode:'open'}))",
        "banner('Accept All cookies',document.body.appendChild(document.createElement('div')).attachShadow({mode:'closed'}))",
        "const f=document.body.appendChild(document.createElement('iframe'));banner('Accept All cookies',f.contentDocument.body)",
    ];
    for place in places {
        let html = format!("{BANNER}<script>{place}</script><button hidden>Reject</button><button id=off style='display:none'>x</button>");
        let step = json!({
            "selectors": ["#none", "#off"],
            "texts": ["Reject", "Nothing", "accept all", "cookies"],
            "expect": clicked("Accept All cookies")
        });
        let (tried, result) = clicks_tried(&mut runner, &html, step).await;
        assert_eq!((tried, result), (2, Ok(())), "{place}");
    }
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; try_click_any keeps the click's own order and refusals"]
async fn a_banner_step_looks_again_after_a_failed_try_and_stops_at_an_ambiguous_one() {
    let config = Config::parse("name: host\ntarget: { url: 'about:blank' }\n").unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let both = format!("{BANNER}<script>banner('Second');banner('First')</script>");
    let step = json!({"texts": ["First", "Second"], "expect": clicked("First")});
    assert_eq!(clicks_tried(&mut runner, &both, step).await, (1, Ok(())));

    let late = format!("{BANNER}<div style='height:3000px'></div><button id=covered>Covered</button><div style='position:fixed;inset:0'></div><script>addEventListener('scroll',()=>banner('Late').style='position:fixed;top:0;left:0;z-index:9',{{once:true}})</script>");
    let step =
        json!({"selectors": ["#covered"], "texts": ["None", "Late"], "expect": clicked("Late")});
    assert_eq!(clicks_tried(&mut runner, &late, step).await, (2, Ok(())));

    let twice = format!("{BANNER}<script>banner('Accept');banner('Accept')</script>");
    let step = json!({"texts": ["None", "Accept", "OK"], "expect": clicked("Accept")});
    let (tried, result) = clicks_tried(&mut runner, &twice, step).await;
    assert_eq!(tried, 1);
    assert!(result.unwrap_err().contains("matched 2 elements"));

    let step = json!({"selectors": ["#none", "##"], "expect": clicked("Accept")});
    let (tried, result) = clicks_tried(&mut runner, BANNER, step).await;
    assert_eq!(tried, 1);
    assert!(result.unwrap_err().contains("invalid CSS selector"));

    let asking = format!("{BANNER}<script>setTimeout(()=>alert('hi'))</script>");
    let step = json!({"texts": ["Accept", "OK"], "expect": clicked("Accept")});
    let (_, result) = clicks_tried(&mut runner, &asking, step).await;
    assert!(result.unwrap_err().contains("dialog"));
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; a step with a row acts in that row or not at all"]
async fn a_step_with_a_row_acts_only_in_that_row() {
    let run = |names: &[&str]| {
        let rows: String = names
            .iter()
            .map(|name| format!("<tr><td>{name}</td><td><button onclick=done.textContent=this.closest('tr').cells[0].textContent>Delete</button></td></tr>"))
            .collect();
        let config = json!({
            "name": "rows",
            "target": {"url": format!("data:text/html,<table>{rows}</table><p id=done></p>")},
            "actions": [{"perform": {
                "action": {"kind": "click", "target": "role:button:Delete"},
                "row": ["Lamp 3"],
                "options": {
                    "missing_target_ms": 300,
                    "expect": {"kind": "text", "target": "css:#done", "value": "Lamp 3"}
                }
            }}]
        });
        Config::parse(&config.to_string()).unwrap()
    };
    let config = run(&["Newest 0", "Chair 2", "Lamp 3"]);
    let mut runner = Runner::new(&config.browser).await.unwrap();
    assert!(runner.run(&config).await.unwrap().success);
    for names in [&["Chair 2", "Lamp 30"][..], &["Lamp 3", "Lamp 3"][..]] {
        let refused = match runner.run(&run(names)).await {
            Ok(result) => {
                assert!(!result.success, "{result:?}");
                format!("{result:?}")
            }
            Err(error) => error.to_string(),
        };
        assert!(refused.contains("Lamp 3"), "{refused}");
    }
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; waits for an answer and follows the tab a perform step opens"]
async fn a_recorded_step_waits_for_its_answer_and_follows_the_tab_it_opens() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let start = format!("http://{}/requests", listener.local_addr().unwrap());
    let page = r#"<!doctype html><button id=ok>Approve</button><a href="/receipt" target=_blank>Receipt</a><p id=log></p><script>
const waiting = ["Ava", "Bob"], done = [];
if (location.pathname === "/receipt") { ok.onclick = () => { log.textContent = "Receipt approved"; }; }
else ok.onclick = async () => {
  const name = waiting[0];
  await fetch("/slow");
  done.push(name);
  waiting.shift();
  log.textContent = done.join(", ");
};
</script>"#;
    serve(listener, page.into());
    let approve = json!({"perform": {
        "action": {"kind": "click", "target": "role:button:Approve"}, "exploratory": true
    }});
    let text = |value: &str| json!({"kind": "text", "target": "css:#log", "value": value});
    let config = Config::parse(
        &json!({
            "name": "approvals",
            "target": {"url": start},
            "actions": [
                approve,
                approve,
                {"perform": {
                    "action": {"kind": "click", "target": "role:link:Receipt"},
                    "options": {
                        "destination": "new_tab",
                        "expect": {"kind": "url", "value": "/receipt", "contains": true}
                    }
                }},
                {"perform": {
                    "action": {"kind": "click", "target": "role:button:Approve"},
                    "options": {"expect": text("Receipt approved")}
                }}
            ],
            "success": {"all": [{"text_contains": "Receipt approved"}]}
        })
        .to_string(),
    )
    .unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let first = runner.page().clone();
    let result = runner.run(&config).await.unwrap();
    assert!(result.success, "{result:?}");
    let log: String = first.eval("log.textContent").await.unwrap();
    assert_eq!(log, "Ava, Bob");
    runner.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; a named step inside repeat acts on every turn"]
async fn a_repeated_step_with_an_operation_id_acts_on_every_turn() {
    let html = "<button onclick=\"this.textContent=++window.hits\">0</button><button id='tried' onclick=\"this.textContent=++window.tries\">0</button><script>window.hits=0;window.tries=0</script>";
    let click = |kind: &str, selector: &str| {
        json!({kind: {
            "selector": selector, "operation_id": uuid::Uuid::new_v4().to_string(),
            "expect": {"kind": "focused", "target": {"query": {"kind": "css", "selector": selector}}}
        }})
    };
    let mut tried = click("try_click", "#tried");
    let any = tried["try_click"].as_object_mut().unwrap();
    any.remove("selector");
    any.insert("selectors".into(), json!(["#tried"]));
    let tried = json!({"try_click_any": any});
    let blur = json!({"execute": {"js": "document.activeElement.blur()"}});
    let config = Config::parse(
        &json!({
            "name": "Named steps in a loop",
            "browser": {"headless": true},
            "target": {"url": format!("data:text/html,{html}")},
            "actions": [{"repeat": {"times": 2, "actions": [
                {"repeat": {"times": 2, "actions": [click("click", "button:first-of-type"), blur, tried, blur]}}
            ]}}]
        })
        .to_string(),
    )
    .unwrap();
    let mut runner = Runner::new(&config.browser).await.unwrap();
    let result = runner.run(&config).await.unwrap();
    assert!(result.success, "{result:?}");
    let counts: (u32, u32) = runner.page().eval("[hits, tries]").await.unwrap();
    assert_eq!(counts, (4, 4));
    runner.close().await.unwrap();
}

fn serve_list_in_two_parts(listener: std::net::TcpListener) {
    use std::io::{Read, Write};
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            std::thread::spawn(move || {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nconnection: close\r\n\r\n",
                );
                let second = request.starts_with(b"GET /second");
                let (start, end) = if second {
                    (
                        "<!doctype html><h1>Second</h1><p>one</p>",
                        "<p>two</p><button>More</button>",
                    )
                } else {
                    ("<!doctype html><a href=/second>Next</a>", "")
                };
                let _ = stream.write_all(start.as_bytes());
                let _ = stream.flush();
                if second {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                }
                let _ = stream.write_all(end.as_bytes());
            });
        }
    });
}

#[tokio::test]
#[ignore = "requires Chrome; steps that read a page wait until all of it has arrived"]
async fn steps_that_read_a_page_see_all_of_it() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let start = format!("http://{}/", listener.local_addr().unwrap());
    serve_list_in_two_parts(listener);
    let set = |name: &str| json!([{"execute": {"js": format!("window.{name} = true")}}]);
    for (read, saw) in [
        (
            json!({"execute": {"js": "window.saw = document.querySelectorAll('p').length === 2"}}),
            "window.saw === true",
        ),
        (
            json!({"if_selector_exists": {"selector": "button", "then": set("saw")}}),
            "window.saw === true",
        ),
        (
            json!({"if_text_exists": {"text": "two", "then": set("saw")}}),
            "window.saw === true",
        ),
        (json!({"assert_text": {"text": "two"}}), "true"),
        (
            json!({"try_click": {"selector": "button", "expect": {"kind": "focused", "target": {"query": {"kind": "css", "selector": "button"}}}}}),
            "document.activeElement.localName === 'button'",
        ),
    ] {
        let config = Config::parse(
            &json!({
                "name": "A page that arrives in two parts",
                "browser": {"headless": true},
                "target": {"url": start},
                "actions": [
                    {"click": {"selector": "a", "expect": {"kind": "visible", "target": {"query": {"kind": "css", "selector": "h1"}}}}},
                    read
                ]
            })
            .to_string(),
        )
        .unwrap();
        let mut runner = Runner::new(&config.browser).await.unwrap();
        let result = runner.run(&config).await.unwrap();
        assert!(result.success, "{read}: {result:?}");
        let saw: bool = runner.page().eval(saw).await.unwrap();
        assert!(saw, "{read}");
        runner.close().await.unwrap();
    }
}
