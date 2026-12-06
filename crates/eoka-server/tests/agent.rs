use eoka_protocol::{ActionOutcome, AgentAction, AgentMode, AgentObserveArgs, AgentStepArgs};
use eoka_server::{
    agent::{AgentSession, AttachTab},
    eoka::{Browser, StealthConfig},
    operations::OperationManager,
};

fn step(action: AgentAction) -> AgentStepArgs {
    serde_json::from_value(
        serde_json::json!({"action":action,"action_timeout_ms":1000,"timeout_ms":2000}),
    )
    .unwrap()
}

async fn browser() -> Browser {
    Browser::launch_with_config(StealthConfig {
        headless: true,
        geo_align: false,
        ..Default::default()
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
    let mut agent = AgentSession::default();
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
    let mut request = step(AgentAction::Click { target });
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
                text: "Ada".into(),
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
    let mut agent = AgentSession::default();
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
            step(AgentAction::Click { target: old }),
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
            step(AgentAction::Click { target: current }),
        )
        .await
        .unwrap();
    assert_eq!(
        result.operation.unwrap().outcome,
        ActionOutcome::NotDispatched
    );
    assert_eq!(page.eval::<u32>("window.hits").await.unwrap(), 0);
    let target = result.observation.unwrap().controls[0].target.clone();
    let mut request = step(AgentAction::Click { target });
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
    page.reload().await.unwrap();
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
    let mut agent = AgentSession::default();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert!(view.controls[0].disabled);
    let mut request = step(AgentAction::Click {
        target: view.controls[0].target.clone(),
    });
    request.mode = AgentMode::Explore;
    request.timeout_ms = 500;
    request.action_timeout_ms = 3000;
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
async fn shadow_controls_are_observed_and_clicked_by_reference() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("window.hits=0;const host=document.createElement('div');document.body.append(host);host.attachShadow({mode:'open'}).innerHTML='<button>Shadow go</button>';host.addEventListener('click',()=>window.hits++);const closed=document.createElement('div');document.body.append(closed);closed.attachShadow({mode:'closed'}).innerHTML='<button>Closed go</button>'").discard().await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let mut agent = AgentSession::default();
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
    let mut request = step(AgentAction::Click { target });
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
        Ok(self.browser.attach_page(id).await?)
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
    let mut agent = AgentSession::default();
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
    let mut request = step(AgentAction::Click { target });
    request.expect = Some(
        serde_json::from_value(serde_json::json!({"kind":"url","value":"/opened","contains":true}))
            .unwrap(),
    );
    request.action_timeout_ms = 5000;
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
