use eoka_protocol::{AgentObserveArgs, AgentStepArgs, OperationStatus};
use eoka_server::{
    agent::AgentSession,
    eoka::{Browser, BrowserConfig},
    operations::OperationManager,
};
use serde_json::json;

#[tokio::test]
#[ignore = "requires Chrome; pagination and target identity"]
async fn pagination_filters_state_and_readers_preserve_scoped_targets() {
    let browser = Browser::launch()
        .config({
            let mut c = BrowserConfig::default();
            c.launch.headless = true;
            c
        })
        .await
        .unwrap();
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
    let browser = Browser::launch()
        .config({
            let mut c = BrowserConfig::default();
            c.launch.headless = true;
            c
        })
        .await
        .unwrap();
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
            c.launch.headless = true;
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
