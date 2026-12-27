#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{AgentObserveArgs, AgentStepArgs, OperationStatus};
use eoka_server::{
    agent::AgentSession,
    eoka::{Browser, BrowserConfig},
    operations::OperationManager,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;

#[tokio::test]
#[ignore = "requires Chrome; pagination and target identity"]
async fn pagination_filters_state_and_readers_preserve_scoped_targets() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<label>Name<input id=name required readonly aria-invalid=true></label>'+Array.from({length:250},(_,i)=>`<button id=b${i}>Button ${i}</button>`).join('');document.querySelector('#name').focus()").discard().await.unwrap();
    let agent = AgentSession::default();
    let first = agent
        .observe(
            &browser,
            &page,
            AgentObserveArgs {
                max_controls: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(first.total_controls, 251);
    let field = first.controls.iter().find(|c| c.name == "Name").unwrap();
    assert!(field.focused && field.readonly && field.required && field.invalid && !field.editable);
    let target = first
        .controls
        .iter()
        .find(|c| c.name == "Button 0")
        .unwrap()
        .target
        .clone();
    let mut controls = first.controls;
    let mut cursor = first.next_cursor;
    while cursor.is_some() {
        let view = agent
            .observe(
                &browser,
                &page,
                AgentObserveArgs {
                    cursor,
                    max_controls: 100,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        controls.extend(view.controls);
        cursor = view.next_cursor;
    }
    assert_eq!(controls.len(), 251);
    agent.snapshot(&page, false).await.unwrap();
    let filtered = agent
        .observe(
            &browser,
            &page,
            AgentObserveArgs {
                role: Some("button".into()),
                name: Some("Button 24".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(filtered.total_controls, 11);
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let args: AgentStepArgs =
        serde_json::from_value(json!({"action":{"kind":"hover","target":target}})).unwrap();
    let result = agent
        .step(&browser, &browser, &page, &operations, args.clone())
        .await
        .unwrap();
    assert_eq!(result.status, OperationStatus::VerifiedComplete);
    page.eval("document.querySelector('#b0').outerHTML='<button id=b0>Replacement</button>'")
        .discard()
        .await
        .unwrap();
    let mut args = args;
    args.action_timeout_ms = Some(100);
    let result = agent
        .step(&browser, &browser, &page, &operations, args)
        .await
        .unwrap();
    assert_eq!(result.status, OperationStatus::NotDispatched);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; honest action outcomes"]
async fn verify_is_default_and_timeout_preserves_diagnostics_without_input_values() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<button id=go>Save</button><label>Name<input disabled></label>';window.hits=0;document.querySelector('#go').onclick=()=>window.hits++").discard().await.unwrap();
    let agent = AgentSession::default();
    let view = agent
        .observe(&browser, &page, Default::default())
        .await
        .unwrap();
    let button = &view
        .controls
        .iter()
        .find(|c| c.name == "Save")
        .unwrap()
        .target;
    let field = &view
        .controls
        .iter()
        .find(|c| c.name == "Name")
        .unwrap()
        .target;
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let click = serde_json::from_value(json!({"action":{"kind":"click","target":button}})).unwrap();
    let result = agent
        .step(&browser, &browser, &page, &operations, click)
        .await
        .unwrap();
    assert_eq!(result.status, OperationStatus::NotDispatched);
    assert_eq!(page.eval::<u32>("hits").await.unwrap(), 0);
    let fill = serde_json::from_value(json!({"action":{"kind":"fill","target":field,"text":"sensitive-fixture"},"action_timeout_ms":150})).unwrap();
    let result = agent
        .step(&browser, &browser, &page, &operations, fill)
        .await
        .unwrap();
    assert_eq!(result.status, OperationStatus::NotDispatched);
    let error = result.operation_error.as_ref().unwrap();
    assert!(error.message.contains("disabled"), "{}", error.message);
    assert!(!serde_json::to_string(&result)
        .unwrap()
        .contains("sensitive-fixture"));
    let stored = operations.get(&result.operation_id).await.unwrap();
    assert_eq!(stored.error.unwrap().message, error.message);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; hidden tab capture recovery"]
async fn a_capture_stuck_on_a_hidden_tab_is_finished_by_the_next_server_capture() {
    let browser = Browser::launch()
        .config({
            let mut c = BrowserConfig::default();
            c.cdp_timeout = std::time::Duration::from_secs(3);
            c
        })
        .await
        .unwrap();
    let behind = browser
        .new_page("data:text/html,<h1>behind</h1>")
        .await
        .unwrap();
    behind
        .eval("document.body.insertAdjacentHTML('beforeend', '<a id=front target=_blank href=about:blank>front</a>')")
        .discard()
        .await
        .unwrap();
    behind.locator("#front").click().await.unwrap();
    let opened = browser
        .tabs()
        .await
        .unwrap()
        .into_iter()
        .find(|tab| tab.id != *behind.target_id())
        .unwrap();
    let front = browser.attach_page(&opened.id).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    if let Err(stuck) = behind.screenshot().await {
        assert!(
            stuck.to_string().contains("native completion is pending"),
            "{stuck}"
        );
        let waiting = behind.screenshot().await.unwrap_err();
        assert!(
            waiting
                .to_string()
                .contains("awaiting native command completion"),
            "{waiting}"
        );
    }
    for _ in 0..2 {
        let started = std::time::Instant::now();
        let png = eoka_server::capture::screenshot(&behind, &Default::default())
            .await
            .unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
    assert_eq!(
        behind
            .eval::<String>("document.visibilityState")
            .await
            .unwrap(),
        "hidden"
    );
    assert_eq!(
        front
            .eval::<String>("document.visibilityState")
            .await
            .unwrap(),
        "visible"
    );
    drop((behind, front));
    browser.close().await.unwrap();
}

#[derive(Clone, Debug, PartialEq)]
enum Traffic {
    Sent(String),
    Answered(String),
}

type Log = std::sync::Arc<std::sync::Mutex<Vec<Traffic>>>;
type Unpainted = std::sync::Arc<std::sync::atomic::AtomicBool>;

async fn distant(endpoint: String) -> (String, Log, Unpainted) {
    let log = Log::default();
    let unpainted = Unpainted::default();
    let holds_captures = unpainted.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}", listener.local_addr().unwrap());
    let seen = log.clone();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let client = tokio_tungstenite::accept_async(socket).await.unwrap();
        let (chrome, _) = tokio_tungstenite::connect_async(endpoint).await.unwrap();
        let (mut to_client, mut from_client) = client.split();
        let (mut to_chrome, mut from_chrome) = chrome.split();
        let (delayed, mut due) = tokio::sync::mpsc::unbounded_channel();
        let methods = std::sync::Mutex::new(std::collections::HashMap::new());
        let requests = async {
            let mut held = None;
            while let Some(Ok(message)) = from_client.next().await {
                let command = serde_json::from_slice::<Value>(&message.clone().into_data())
                    .unwrap_or_default();
                let method = command["method"].as_str().unwrap_or_default().to_owned();
                methods
                    .lock()
                    .unwrap()
                    .insert(command["id"].as_u64(), method.clone());
                seen.lock().unwrap().push(Traffic::Sent(method.clone()));
                if method == "Page.captureScreenshot" && holds_captures.load(Relaxed) {
                    held = Some(message);
                    continue;
                }
                to_chrome.send(message).await.unwrap();
                if method == "Page.startScreencast" {
                    if let Some(capture) = held.take() {
                        to_chrome.send(capture).await.unwrap();
                    }
                }
            }
        };
        let replies = async {
            while let Some(Ok(message)) = from_chrome.next().await {
                let arrives = tokio::time::Instant::now() + std::time::Duration::from_millis(100);
                let _ = delayed.send((arrives, message));
            }
        };
        let deliveries = async {
            while let Some((arrives, message)) = due.recv().await {
                tokio::time::sleep_until(arrives).await;
                let reply = serde_json::from_slice::<Value>(&message.clone().into_data())
                    .unwrap_or_default();
                if let Some(method) = methods.lock().unwrap().remove(&reply["id"].as_u64()) {
                    seen.lock().unwrap().push(Traffic::Answered(method));
                }
                if to_client.send(message).await.is_err() {
                    break;
                }
            }
        };
        tokio::join!(requests, replies, deliveries);
    });
    (address, log, unpainted)
}

async fn releases_its_session(log: &Log) {
    let detached = Traffic::Answered("Target.detachFromTarget".into());
    let freed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !log.lock().unwrap().contains(&detached) {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(freed.is_ok(), "{:?}", log.lock().unwrap());
}

#[tokio::test]
#[ignore = "requires Chrome; round trips of a capture"]
async fn a_distant_capture_waits_for_nothing_but_the_capture_itself() {
    use eoka::ScreenshotExtent::{FullPage, Viewport};
    let chrome = Browser::launch_with(|config| {
        config
            .launch
            .extra_args
            .push("--remote-debugging-port=0".into());
    })
    .await
    .unwrap();
    let (address, log, unpainted) = distant(chrome.endpoint().unwrap().to_owned()).await;
    let browser = Browser::connect(address).await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    for (extent, trips) in [(Viewport, 1), (FullPage, 2)] {
        log.lock().unwrap().clear();
        let options = eoka_protocol::sidecar::ScreenshotSettings {
            extent,
            ..Default::default()
        };
        let png = eoka_server::capture::screenshot(&page, &options)
            .await
            .unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        releases_its_session(&log).await;
        let traffic = log.lock().unwrap().clone();
        let own = |event: &&Traffic| {
            let (Traffic::Sent(method) | Traffic::Answered(method)) = event;
            method == "Page.captureScreenshot" || method == "Page.getLayoutMetrics"
        };
        let first_answer = traffic
            .iter()
            .position(|event| matches!(event, Traffic::Answered(_)))
            .unwrap();
        assert!(
            traffic[..first_answer].iter().any(|event| own(&event)),
            "the capture waited for another reply: {traffic:?}"
        );
        assert_eq!(traffic.iter().filter(own).count(), 2 * trips, "{traffic:?}");
    }

    log.lock().unwrap().clear();
    unpainted.store(true, Relaxed);
    eoka_server::capture::screenshot(&page, &Default::default())
        .await
        .unwrap();
    unpainted.store(false, Relaxed);
    releases_its_session(&log).await;

    log.lock().unwrap().clear();
    let abandoned = tokio::time::timeout(
        std::time::Duration::from_millis(30),
        eoka_server::capture::screenshot(&page, &Default::default()),
    )
    .await;
    assert!(abandoned.is_err());
    releases_its_session(&log).await;

    drop(page);
    browser.close().await.unwrap();
    chrome.close().await.unwrap();
}
