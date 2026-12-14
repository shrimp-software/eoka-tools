#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{ActionOutcome, AgentAction, AgentMode, AgentObserveArgs, AgentStepArgs};
use eoka_server::{
    agent::{AgentSession, AttachTab},
    eoka::{Browser, BrowserConfig},
    operations::OperationManager,
};

fn step(action: AgentAction) -> AgentStepArgs {
    serde_json::from_value(
        serde_json::json!({"action":action,"action_timeout_ms":1000,"timeout_ms":2000}),
    )
    .unwrap()
}

fn explore(action: AgentAction) -> AgentStepArgs {
    let mut request = step(action);
    request.mode = AgentMode::Explore;
    request
}

async fn browser() -> Browser {
    Browser::launch()
        .config({
            let mut c = BrowserConfig::default();
            c.launch.headless = true;
            c
        })
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn observe_step_replay_and_verification_preserve_actual_page_effects() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<h1>Reports</h1><button id=go>Generate report</button><label>Name<input id=name></label><p role=status id=status>Ready</p>';window.hits=0;document.querySelector('#go').onclick=()=>{window.hits++;document.querySelector('#status').textContent='Generated'}").discard().await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert!(view
        .page
        .as_ref()
        .unwrap()
        .headings
        .iter()
        .any(|text| text == "Reports"));
    assert!(view
        .tabs
        .iter()
        .any(|tab| tab.selected && tab.id == page.target_id()));
    let target = view
        .controls
        .iter()
        .find(|c| c.name == "Generate report")
        .unwrap()
        .target
        .clone();
    let mut request = step(AgentAction::Click {
        target,
        human: false,
    });
    request.mode = AgentMode::Explore;
    request.operation_id = Some(uuid::Uuid::new_v4().to_string());
    let result = agent
        .step(&browser, &browser, &page, &operations, request.clone())
        .await
        .unwrap();
    assert!(
        result.operation_error.is_none(),
        "{:?}",
        result.operation_error
    );
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::OutcomeUnknown
    );
    assert!(result
        .observation
        .unwrap()
        .page
        .unwrap()
        .text_excerpt
        .contains("Generated"));
    page.eval("document.querySelector('#go').remove()")
        .discard()
        .await
        .unwrap();
    let result = agent
        .step(&browser, &browser, &page, &operations, request.clone())
        .await
        .unwrap();
    assert!(result.operation_error.is_none());
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 1);
    request.action = AgentAction::PressKey {
        key: "Enter".into(),
    };
    let result = agent
        .step(&browser, &browser, &page, &operations, request)
        .await
        .unwrap();
    assert!(result
        .operation_error
        .unwrap()
        .message
        .contains("operation_id_conflict"));
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 1);
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let target = view
        .controls
        .iter()
        .find(|c| c.name == "Name")
        .unwrap()
        .target
        .clone();
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Fill {
                input_mode: Default::default(),
                target,
                value: "Ada".into(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::VerifiedComplete
    );
    assert_eq!(
        page.eval::<String>("document.querySelector('#name').value")
            .await
            .unwrap(),
        "Ada"
    );
    page.eval("document.body.innerHTML='<label>Checked<input type=checkbox checked></label><label>Unchecked<input type=checkbox></label><label>Mixed<input id=mixed type=checkbox></label>';document.querySelector('#mixed').indeterminate=true").discard().await.unwrap();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    for (name, expected) in [
        ("Checked", Some(true)),
        ("Unchecked", Some(false)),
        ("Mixed", None),
    ] {
        assert_eq!(
            view.controls
                .iter()
                .find(|control| control.name == name)
                .unwrap()
                .checked,
            expected,
            "checkbox state for {name}"
        );
    }
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn stale_replaced_and_wrong_tab_references_never_click_another_control() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval(
        "document.body.innerHTML='<button id=go onclick=window.hits++>Go</button>';window.hits=0",
    )
    .discard()
    .await
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let old = view.controls[0].target.clone();
    let unchanged = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert_eq!(unchanged.controls[0].target, old);
    page.eval(
        "document.querySelector('#go').outerHTML='<button id=go onclick=window.hits++>Go</button>'",
    )
    .discard()
    .await
    .unwrap();
    agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Click {
                target: old,
                human: false,
            }),
        )
        .await
        .unwrap();
    assert!(result
        .operation_error
        .unwrap()
        .message
        .contains("stale_reference"));
    let current = result.observation.unwrap().controls[0].target.clone();
    let other = browser.new_blank_page().await.unwrap();
    let result = agent
        .step(
            &browser,
            &browser,
            &other,
            &operations,
            step(AgentAction::Click {
                target: current.clone(),
                human: false,
            }),
        )
        .await
        .unwrap();
    assert!(result
        .operation_error
        .unwrap()
        .message
        .contains("stale_reference"));
    page.eval(
        "document.querySelector('#go').outerHTML='<button id=go onclick=window.hits++>Go</button>'",
    )
    .discard()
    .await
    .unwrap();
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Click {
                target: current,
                human: false,
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::NotDispatched
    );
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 0);
    let target = result.observation.unwrap().controls[0].target.clone();
    let mut request = step(AgentAction::Click {
        target,
        human: false,
    });
    request.mode = AgentMode::Verify;
    let result = agent
        .step(&browser, &browser, &page, &operations, request)
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::NotDispatched
    );
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 0);
    let old_document_target = result.observation.unwrap().controls[0].target.clone();
    page.act(eoka_server::eoka::Action::reload()).await.unwrap();
    page.eval("document.body.innerHTML='<button onclick=window.hits++>Go</button>';window.hits=0")
        .discard()
        .await
        .unwrap();
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Click {
                target: old_document_target,
                human: false,
            }),
        )
        .await
        .unwrap();
    assert!(result
        .operation_error
        .unwrap()
        .message
        .contains("document navigated"));
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 0);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn short_response_budget_keeps_operation_inspectable_without_replay() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<button id=go disabled>Go</button>';window.hits=0;document.querySelector('#go').onclick=()=>window.hits++").discard().await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert!(view.controls[0].disabled);
    let mut request = step(AgentAction::Click {
        target: view.controls[0].target.clone(),
        human: false,
    });
    request.mode = AgentMode::Explore;
    request.timeout_ms = 500;
    request.action_timeout_ms = Some(3000);
    operations.list(Default::default()).await.unwrap();
    let started = std::time::Instant::now();
    let result = agent
        .step(&browser, &browser, &page, &operations, request)
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_millis(1000));
    page.eval("document.querySelector('#go').disabled=false")
        .discard()
        .await
        .unwrap();
    let operation = operations.wait(&result.operation_id, 2000).await.unwrap();
    assert_eq!(operation.outcome, ActionOutcome::OutcomeUnknown);
    assert!(operation.receipt.is_some());
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 1);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_missing_target_fails_within_the_response_budget_and_frees_the_tab() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<button id=go>Go</button>'")
        .discard()
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let missing: AgentStepArgs = serde_json::from_value(serde_json::json!({
        "action": {"kind":"hover","target":"text:Nowhere"},
        "timeout_ms": 1500
    }))
    .unwrap();
    assert_eq!(missing.action_timeout_ms, None);
    let started = std::time::Instant::now();
    let result = agent
        .step(&browser, &browser, &page, &operations, missing)
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_millis(1500));
    let error = result.operation_error.unwrap();
    assert_eq!(error.code, "action_timeout");
    assert!(
        error.message.contains("target not found (text:Nowhere)"),
        "{}",
        error.message
    );
    let present: AgentStepArgs = serde_json::from_value(serde_json::json!({
        "action": {"kind":"hover","target":"css:#go"},
        "timeout_ms": 1500
    }))
    .unwrap();
    let result = agent
        .step(&browser, &browser, &page, &operations, present)
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::VerifiedComplete
    );
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn checkbox_and_radio_clicks_verify_their_new_state_and_date_fields_are_listed() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<label><input type=checkbox id=terms> I accept</label><label><input type=radio name=plan> Basic</label><label><input type=radio name=plan> Pro</label><label>Start <input type=date id=start></label>'")
        .discard()
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let control = |name: &str| {
        view.controls
            .iter()
            .find(|control| control.name == name)
            .unwrap_or_else(|| panic!("{name} missing from {:?}", view.controls))
    };
    assert_eq!(control("Start").role, "textbox");
    let terms = control("I accept").target.clone();
    let checked = |selector: &'static str| {
        let page = page.clone();
        async move {
            page.eval::<bool>(&format!("document.querySelector('{selector}').checked"))
                .await
                .unwrap()
        }
    };
    for expected in [true, false] {
        let result = agent
            .step(
                &browser,
                &browser,
                &page,
                &operations,
                step(AgentAction::Click {
                    target: terms.clone(),
                    human: false,
                }),
            )
            .await
            .unwrap();
        assert_eq!(
            result.operation.unwrap().outcome,
            ActionOutcome::VerifiedComplete
        );
        assert_eq!(checked("#terms").await, expected);
    }
    let pro = step(AgentAction::Click {
        target: "label:Pro".into(),
        human: false,
    });
    let result = agent
        .step(&browser, &browser, &page, &operations, pro.clone())
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::VerifiedComplete
    );
    let mut again = pro;
    again.operation_id = None;
    let result = agent
        .step(&browser, &browser, &page, &operations, again)
        .await
        .unwrap();
    assert_eq!(result.operation_error.unwrap().code, "expectation_required");
    browser.close().await.unwrap();
}

struct FramedSite {
    port: u16,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FramedSite {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn framed_site() -> FramedSite {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut data = [0; 8192];
                let read = socket.read(&mut data).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..read]);
                let html = if request.starts_with("GET /pay ") {
                    "<h2>Secure payment</h2><label>Card number<input id=card></label><button onclick=\"document.body.dataset.paid='yes'\">Pay now</button><div id=badge></div><script>document.getElementById('badge').attachShadow({mode:'closed'}).innerHTML='<button onclick=\"document.body.dataset.badge=1\">Badge help</button>'</script>".to_string()
                } else {
                    format!("<h1>Checkout</h1><button onclick=\"document.body.dataset.top='yes'\">Top action</button><iframe id=consent srcdoc=\"<p>We use cookies</p><button onclick=&quot;document.body.dataset.accepted='yes'&quot;>Accept cookies</button>\"></iframe><iframe id=pay src=\"http://localhost:{port}/pay\"></iframe><div id=open></div><div id=closed></div><script>document.getElementById('open').attachShadow({{mode:'open'}}).innerHTML='<p>Shadow banner</p><button onclick=\"document.body.dataset.open=1\">Open shadow</button>';document.getElementById('closed').attachShadow({{mode:'closed'}}).innerHTML='<button onclick=\"document.body.dataset.closed=1\">Closed shadow</button>'</script>")
                };
                let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len());
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    FramedSite { port, task }
}

async fn frame_value(
    page: &eoka_server::eoka::Page,
    frame_id: &eoka_server::eoka::FrameId,
    expression: &str,
) -> String {
    page.eval::<String>(expression)
        .frame(eoka_server::eoka::Frame::Id(frame_id.clone()))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn observe_and_step_reach_iframes_and_shadow_roots() {
    let site = framed_site().await;
    let browser = browser().await;
    let page = browser
        .new_page(&format!("http://127.0.0.1:{}/", site.port))
        .await
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let wanted = [
        "Top action",
        "Accept cookies",
        "Card number",
        "Pay now",
        "Badge help",
        "Open shadow",
        "Closed shadow",
    ];
    let view = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let view = agent
                .observe(&browser, &page, AgentObserveArgs::default())
                .await
                .unwrap();
            let frames_read = view
                .page
                .as_ref()
                .is_some_and(|page| page.frames.len() == 2);
            if frames_read
                && wanted
                    .iter()
                    .all(|name| view.controls.iter().any(|c| c.name == *name))
            {
                break view;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("controls in every frame and shadow root");
    let control = |name: &str| {
        view.controls
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .clone()
    };
    assert_eq!(control("Top action").frame, None);
    assert_eq!(control("Open shadow").frame, None);
    assert_eq!(control("Closed shadow").frame, None);
    assert_eq!(
        control("Accept cookies").frame.as_deref(),
        Some("about:srcdoc")
    );
    let pay_url = format!("http://localhost:{}/pay", site.port);
    assert_eq!(control("Pay now").frame.as_deref(), Some(pay_url.as_str()));
    assert_eq!(
        control("Badge help").frame.as_deref(),
        Some(pay_url.as_str())
    );
    let targets: std::collections::HashSet<_> =
        view.controls.iter().map(|c| c.target.clone()).collect();
    assert_eq!(targets.len(), view.controls.len());
    assert!(!view.warnings.iter().any(|w| w.contains("unreadable")));
    let context = view.page.as_ref().unwrap();
    assert!(context.text_excerpt.contains("Shadow banner"));
    let consent_text = context
        .frames
        .iter()
        .find(|frame| frame.url == "about:srcdoc")
        .unwrap();
    assert!(consent_text.text_excerpt.contains("We use cookies"));
    let pay_text = context
        .frames
        .iter()
        .find(|frame| frame.url.ends_with("/pay"))
        .unwrap();
    assert_eq!(pay_text.headings, ["Secure payment"]);
    let rendered = eoka_server::page_context::format(context);
    assert!(rendered.contains("Frame: about:srcdoc"));
    assert!(rendered.contains("  Heading: Secure payment"));

    let frames = page.frames().await.unwrap();
    let consent = frames
        .iter()
        .find(|f| f.info.url == "about:srcdoc")
        .unwrap()
        .info
        .id
        .clone();
    let pay = frames
        .iter()
        .find(|f| f.info.url == pay_url)
        .unwrap()
        .info
        .id
        .clone();
    for name in [
        "Top action",
        "Open shadow",
        "Closed shadow",
        "Accept cookies",
        "Pay now",
        "Badge help",
    ] {
        let mut request = step(AgentAction::Click {
            target: control(name).target,
            human: false,
        });
        request.mode = AgentMode::Explore;
        let result = agent
            .step(&browser, &browser, &page, &operations, request)
            .await
            .unwrap();
        assert!(
            result.operation_error.is_none(),
            "{name}: {:?}",
            result.operation_error
        );
        assert!(result
            .observation
            .unwrap()
            .controls
            .iter()
            .any(|c| c.name == "Pay now"));
    }
    let top = eoka_server::eoka::FrameId::from(page.target_id().as_str());
    assert_eq!(
        frame_value(&page, &top, "JSON.stringify(document.body.dataset)").await,
        r#"{"top":"yes","open":"1","closed":"1"}"#
    );
    assert_eq!(
        frame_value(&page, &consent, "document.body.dataset.accepted").await,
        "yes"
    );
    assert_eq!(
        frame_value(&page, &pay, "JSON.stringify(document.body.dataset)").await,
        r#"{"paid":"yes","badge":"1"}"#
    );

    for name in ["Closed shadow", "Accept cookies", "Pay now", "Badge help"] {
        let mut request = step(AgentAction::Click {
            target: format!("text:{name}"),
            human: false,
        });
        request.mode = AgentMode::Explore;
        let result = agent
            .step(&browser, &browser, &page, &operations, request)
            .await
            .unwrap();
        assert!(
            result.operation_error.is_none(),
            "text:{name}: {:?}",
            result.operation_error
        );
    }
    page.wait_until(eoka_server::eoka::Expectation::Visible {
        target: "text:Secure payment".parse().unwrap(),
    })
    .timeout(std::time::Duration::from_secs(2))
    .await
    .unwrap();

    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Fill {
                input_mode: Default::default(),
                target: "Card number".into(),
                value: "4242".into(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::VerifiedComplete
    );
    assert_eq!(
        frame_value(&page, &pay, "document.querySelector('#card').value").await,
        "4242"
    );
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn shadow_controls_are_observed_and_clicked_by_reference() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("window.hits=0;const host=document.createElement('div');document.body.append(host);host.attachShadow({mode:'open'}).innerHTML='<button>Shadow go</button>';host.addEventListener('click',()=>window.hits++);const closed=document.createElement('div');document.body.append(closed);closed.attachShadow({mode:'closed'}).innerHTML='<button>Closed go</button>'").discard().await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let target = view
        .controls
        .iter()
        .find(|control| control.name == "Shadow go")
        .unwrap()
        .target
        .clone();
    assert!(view
        .controls
        .iter()
        .any(|control| control.name == "Closed go"));
    let mut request = step(AgentAction::Click {
        target,
        human: false,
    });
    request.mode = AgentMode::Explore;
    let result = agent
        .step(&browser, &browser, &page, &operations, request)
        .await
        .unwrap();
    assert!(
        result.operation_error.is_none(),
        "{:?}",
        result.operation_error
    );
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 1);
    browser.close().await.unwrap();
}

struct CountingTabs<'a> {
    browser: &'a Browser,
    attached: std::sync::Mutex<Vec<String>>,
}

impl AttachTab for CountingTabs<'_> {
    async fn attach_tab(&self, id: &str) -> anyhow::Result<eoka_server::eoka::Page> {
        self.attached.lock().unwrap().push(id.to_owned());
        Ok(self
            .browser
            .attach_page(&eoka_server::eoka::TargetId::from(id))
            .await?)
    }
}

async fn serve_pages() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut request = [0; 4096];
                let read = socket.read(&mut request).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..read]);
                let body = if request.starts_with("GET /opened") {
                    "<title>Opened</title><button>Inside</button>"
                } else {
                    "<a href=/opened target=_blank>Open report</a>"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    origin
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_step_into_a_new_tab_attaches_it_once_through_the_callers_registry() {
    let origin = serve_pages().await;
    let browser = browser().await;
    let page = browser.new_page(&format!("{origin}/")).await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let target = view
        .controls
        .iter()
        .find(|control| control.name == "Open report")
        .unwrap()
        .target
        .clone();
    let mut request = step(AgentAction::Click {
        target,
        human: false,
    });
    request.expect = Some(
        serde_json::from_value(serde_json::json!({"kind":"url","value":"/opened","contains":true}))
            .unwrap(),
    );
    request.action_timeout_ms = Some(5000);
    request.timeout_ms = 10000;
    let tabs = CountingTabs {
        browser: &browser,
        attached: Default::default(),
    };
    let result = agent
        .step(&browser, &tabs, &page, &operations, request)
        .await
        .unwrap();
    assert_eq!(
        result.operation.as_ref().unwrap().outcome,
        ActionOutcome::VerifiedComplete,
        "{:?}",
        result.operation_error
    );
    let observation = result.observation.unwrap();
    assert_ne!(observation.tab_id, page.target_id());
    assert!(observation
        .controls
        .iter()
        .any(|control| control.name == "Inside"));
    assert_eq!(
        *tabs.attached.lock().unwrap(),
        vec![observation.tab_id.clone()]
    );
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn controls_are_named_as_assistive_technology_names_them() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval(r#"document.body.innerHTML = `
        <style>.star::before{content:"\\2605"}.sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}</style>
        <button aria-label="Close dialog"><svg aria-hidden="true"></svg></button>
        <button><svg><title>Settings</title></svg></button>
        <a href="/home"><img alt="Home logo"></a>
        <a href="/cart">Cart <span class="sr">(3 items)</span></a>
        <button class="star" title="Favorite"></button>
        <span id="a">Search</span><span id="b">products</span><input aria-labelledby="a b">
        <label for="user">User name</label><input id="user" required>
        <label>Agree <input type="checkbox" checked></label>
        <label>Notes <textarea readonly></textarea></label>
        <input type="submit">
        <select aria-label="Size"><option>Small</option><option selected>Large</option></select>
        <div hidden><select aria-label="Sort"><option>Newest</option></select></div>
        <fieldset disabled><button>Inside disabled</button></fieldset>
        <div role="switch" aria-checked="true">Wifi</div>
        <button aria-expanded="false">Menu</button>
        <button style="display:none">Display none</button>
        <div aria-hidden="true"><button>Aria hidden</button></div>
        <div inert><button>Inert</button></div>
        <input list="suggestions" aria-label="With list"><datalist id="suggestions"><option value="x"></datalist>
        <div contenteditable aria-label="Editor"><p>Body <b>bold</b></p></div>
    `"#).discard().await.unwrap();
    let agent = AgentSession::default();
    let view = agent
        .observe(
            &browser,
            &page,
            serde_json::from_value(serde_json::json!({"max_controls": 200})).unwrap(),
        )
        .await
        .unwrap();
    let seen: Vec<String> = view
        .controls
        .iter()
        .map(|control| {
            let mut flags = Vec::new();
            for (on, flag) in [
                (control.disabled, "disabled"),
                (control.required, "required"),
                (control.readonly, "readonly"),
                (control.checked == Some(true), "checked"),
                (control.checked == Some(false), "unchecked"),
                (control.expanded == Some(false), "collapsed"),
            ] {
                if on {
                    flags.push(flag);
                }
            }
            format!("{} {:?} {}", control.role, control.name, flags.join(","))
                .trim_end()
                .to_owned()
        })
        .collect();
    assert_eq!(
        seen,
        [
            "button \"Close dialog\"",
            "button \"Settings\"",
            "link \"Home logo\"",
            "link \"Cart (3 items)\"",
            "button \"\u{2605}\"",
            "textbox \"Search products\"",
            "textbox \"User name\" required",
            "checkbox \"Agree\" checked",
            "textbox \"Notes\" readonly",
            "button \"Submit\"",
            "combobox \"Size\" collapsed",
            "button \"Inside disabled\" disabled",
            "switch \"Wifi\" checked",
            "button \"Menu\" collapsed",
            "combobox \"With list\"",
            "textbox \"Editor\"",
        ]
    );
    let size = view
        .controls
        .iter()
        .find(|control| control.name == "Size")
        .unwrap();
    assert_eq!(size.value.as_deref(), Some("Large"));
    assert_eq!(size.options, ["Small", "Large"]);
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_page_with_thousands_of_controls_is_observed_within_a_second() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML = Array.from({length: 3000}, (_, i) => `<div><div><span>Product ${i}</span><p>About product ${i}</p><a href='#p${i}'>View ${i}</a><button aria-label='Add product ${i}'>+</button><input placeholder='Qty ${i}'></div></div>`).join('')").discard().await.unwrap();
    let agent = AgentSession::default();
    let started = std::time::Instant::now();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(view.total_controls, 9000);
    assert_eq!(view.controls[1].name, "Add product 0");
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "observing 9,000 controls took {elapsed:?}"
    );
    let cursor = view.next_cursor.clone().unwrap();
    let next = agent
        .observe(
            &browser,
            &page,
            serde_json::from_value(serde_json::json!({"cursor": cursor})).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(next.controls[0].name, "Add product 13");
    assert!(next
        .controls
        .iter()
        .all(|control| !control.target.is_empty()));
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_step_reports_only_what_changed_with_short_stable_refs() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<label>Gift<input type=checkbox id=gift></label><button id=apply>Apply</button><p id=out></p><a href=#x>Old</a>';document.querySelector('#apply').onclick=()=>{document.querySelector('#out').textContent='Coupon applied';document.querySelector('a').remove();const b=document.createElement('button');b.textContent='Remove coupon';document.body.append(b)}").discard().await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let targets: Vec<&str> = view.controls.iter().map(|c| c.target.as_str()).collect();
    assert!(targets.iter().all(|t| t
        .strip_prefix("@e")
        .is_some_and(|n| n.parse::<u64>().is_ok())));
    let (gift, apply, link) = (targets[0], targets[1], targets[2]);
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            explore(AgentAction::Click {
                target: apply.to_owned(),
                human: false,
            }),
        )
        .await
        .unwrap();
    let changes = result.changes.unwrap();
    assert_eq!(
        changes.text.as_deref(),
        Some("Coupon applied Remove coupon")
    );
    assert_eq!(changes.removed, vec![link.to_owned()]);
    assert_eq!(changes.added.len(), 1);
    assert_eq!(changes.added[0].name, "Remove coupon");
    assert!(changes.changed.iter().all(|c| c.target != gift));
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            explore(AgentAction::Click {
                target: gift.to_owned(),
                human: false,
            }),
        )
        .await
        .unwrap();
    let changes = result.changes.unwrap();
    assert!(changes
        .changed
        .iter()
        .any(|c| c.target == gift && c.checked == Some(true)));
    let tree = agent.snapshot(&page, false).await.unwrap();
    assert!(tree.contains(&format!("{gift} checkbox \"Gift\"")));
    page.act(eoka_server::eoka::Action::reload()).await.unwrap();
    page.eval("document.body.innerHTML='<button>Fresh</button>'")
        .discard()
        .await
        .unwrap();
    let fresh = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert!(fresh
        .controls
        .iter()
        .all(|c| ![gift, apply, link].contains(&c.target.as_str())));
    browser.close().await.unwrap();
}

async fn serve_late_render() -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut request = [0; 4096];
                let read = socket.read(&mut request).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..read]);
                let (kind, body) = if request.starts_with("GET /data") {
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                    ("text/plain", "<input aria-label=Search oninput=\"if(!document.querySelector('[role=listbox]')){const l=document.createElement('div');l.setAttribute('role','listbox');for(const n of ['a','b','c']){const o=document.createElement('div');o.setAttribute('role','option');o.textContent=n;l.append(o)}this.after(l)}\"><a href=/docs>Docs\u{f35d}</a>")
                } else {
                    ("text/html", "<title>Late</title><script>fetch('/data').then(r=>r.text()).then(t=>{document.body.innerHTML=t})</script>")
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    origin
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_page_that_renders_after_loading_is_observed_rendered_and_steps_report_changes() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    let origin = serve_late_render().await;
    page.goto(&origin).await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let names: Vec<&str> = view.controls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Search", "Docs"]);
    let filtered = agent
        .observe(
            &browser,
            &page,
            AgentObserveArgs {
                role: Some("textbox".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let search = filtered.controls[0].target.clone();
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            step(AgentAction::Fill {
                target: search,
                value: "x".into(),
                input_mode: Default::default(),
            }),
        )
        .await
        .unwrap();
    let changes = result.changes.unwrap();
    assert_eq!(changes.added.len(), 4, "{changes:?}");
    let result = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            explore(AgentAction::Click {
                target: String::new(),
                human: false,
            }),
        )
        .await
        .unwrap();
    assert!(result
        .operation_error
        .unwrap()
        .message
        .contains("target is blank"));
    browser.close().await.unwrap();
}
