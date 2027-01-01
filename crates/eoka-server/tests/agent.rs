#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{
    ActionOutcome, AgentAction, AgentMode, AgentObservation, AgentObserveArgs, AgentStepArgs,
};
use eoka_server::{
    agent::{AgentSession, AttachTab},
    eoka::{Browser, LocatorQuery, LocatorSpec},
    operations::OperationManager,
};
use tracing::instrument::WithSubscriber;

fn step(action: AgentAction) -> AgentStepArgs {
    serde_json::from_value(
        serde_json::json!({"action":action,"action_timeout_ms":5000,"timeout_ms":8000}),
    )
    .unwrap()
}

fn explore(action: AgentAction) -> AgentStepArgs {
    let mut request = step(action);
    request.mode = AgentMode::Explore;
    request
}

fn session() -> (tempfile::TempDir, OperationManager, AgentSession) {
    let directory = tempfile::tempdir().unwrap();
    let operations = OperationManager::in_directory(directory.path().into());
    let agent = AgentSession::in_directory(directory.path().into());
    (directory, operations, agent)
}

fn target_of(view: &AgentObservation, name: &str) -> String {
    let control = view.controls.iter().find(|control| control.name == name);
    control.unwrap().target.clone()
}

async fn serve<R>(respond: fn(u16, String) -> R) -> u16
where
    R: std::future::Future<Output = (&'static str, String)> + Send + 'static,
{
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut data = [0; 8192];
                let read = socket.read(&mut data).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..read]);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (kind, body) = respond(port, path.to_owned()).await;
                let response = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    port
}

async fn browser() -> Browser {
    Browser::launch().await.unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn observe_step_replay_and_verification_preserve_actual_page_effects() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<h1>Reports</h1><button id=go>Generate report</button><label>Name<input id=name></label><p role=status id=status>Ready</p>';window.hits=0;document.querySelector('#go').onclick=()=>{window.hits++;document.querySelector('#status').textContent='Generated'}").discard().await.unwrap();
    let (_directory, operations, agent) = session();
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
    let target = target_of(&view, "Generate report");
    let mut request = explore(AgentAction::Click {
        target,
        human: false,
    });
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
    let target = target_of(&view, "Name");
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
    let (_directory, operations, agent) = session();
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
    let (_directory, operations, agent) = session();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    assert!(view.controls[0].disabled);
    let mut request = explore(AgentAction::Click {
        target: view.controls[0].target.clone(),
        human: false,
    });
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
    let (_directory, operations, agent) = session();
    let missing: AgentStepArgs = serde_json::from_value(serde_json::json!({
        "action": {"kind":"hover","target":"text:Nowhere"},
        "timeout_ms": 5000
    }))
    .unwrap();
    assert_eq!(missing.action_timeout_ms, None);
    let started = std::time::Instant::now();
    let result = agent
        .step(&browser, &browser, &page, &operations, missing)
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_millis(5000));
    let error = result.operation_error.unwrap();
    assert_eq!(error.code, "action_timeout");
    assert!(
        error.message.contains("target not found (text:Nowhere)"),
        "{}",
        error.message
    );
    let present: AgentStepArgs = serde_json::from_value(serde_json::json!({
        "action": {"kind":"hover","target":"css:#go"},
        "timeout_ms": 6000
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
    let (_directory, operations, agent) = session();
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
    let result = agent
        .step(&browser, &browser, &page, &operations, pro)
        .await
        .unwrap();
    assert_eq!(result.operation_error.unwrap().code, "expectation_required");
    browser.close().await.unwrap();
}

async fn framed_page(port: u16, path: String) -> (&'static str, String) {
    let html = if path == "/pay" {
        "<h2>Secure payment</h2><label>Card number<input id=card></label><button onclick=\"document.body.dataset.paid='yes'\">Pay now</button><div id=badge></div><script>document.getElementById('badge').attachShadow({mode:'closed'}).innerHTML='<button onclick=\"document.body.dataset.badge=1\">Badge help</button>'</script>".to_string()
    } else {
        format!("<h1>Checkout</h1><button onclick=\"document.body.dataset.top='yes'\">Top action</button><iframe id=consent srcdoc=\"<p>We use cookies</p><button onclick=&quot;document.body.dataset.accepted='yes'&quot;>Accept cookies</button>\"></iframe><iframe id=pay src=\"http://localhost:{port}/pay\"></iframe><div id=open></div><div id=closed></div><script>document.getElementById('open').attachShadow({{mode:'open'}}).innerHTML='<p>Shadow banner</p><button onclick=\"document.body.dataset.open=1\">Open shadow</button>';document.getElementById('closed').attachShadow({{mode:'closed'}}).innerHTML='<button onclick=\"document.body.dataset.closed=1\">Closed shadow</button>'</script>")
    };
    ("text/html", html)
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
    let port = serve(framed_page).await;
    let browser = browser().await;
    let page = browser
        .new_page(&format!("http://127.0.0.1:{port}/"))
        .await
        .unwrap();
    let (_directory, operations, agent) = session();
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
    let pay_url = format!("http://localhost:{port}/pay");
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
        let request = explore(AgentAction::Click {
            target: control(name).target,
            human: false,
        });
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
        let request = explore(AgentAction::Click {
            target: format!("text:{name}"),
            human: false,
        });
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

async fn report_page(_: u16, path: String) -> (&'static str, String) {
    let html = if path == "/opened" {
        "<title>Opened</title><button>Inside</button>"
    } else {
        "<a href=/opened target=_blank>Open report</a>"
    };
    ("text/html", html.to_owned())
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_step_into_a_new_tab_attaches_it_once_through_the_callers_registry() {
    let origin = format!("http://127.0.0.1:{}", serve(report_page).await);
    let browser = browser().await;
    let page = browser.new_page(&format!("{origin}/")).await.unwrap();
    let (_directory, operations, agent) = session();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let target = target_of(&view, "Open report");
    let mut request = step(AgentAction::Click {
        target,
        human: false,
    });
    request.expect = Some(
        serde_json::from_value(serde_json::json!({"kind":"url","value":"/opened","contains":true}))
            .unwrap(),
    );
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
    let (_directory, operations, agent) = session();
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

async fn late_page(_: u16, path: String) -> (&'static str, String) {
    if path == "/data" {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        ("text/plain", "<input aria-label=Search oninput=\"if(!document.querySelector('[role=listbox]')){const l=document.createElement('div');l.setAttribute('role','listbox');for(const n of ['a','b','c']){const o=document.createElement('div');o.setAttribute('role','option');o.textContent=n;l.append(o)}this.after(l)}\"><a href=/docs>Docs\u{f35d}</a>".to_owned())
    } else {
        ("text/html", "<title>Late</title><script>fetch('/data').then(r=>r.text()).then(t=>{document.body.innerHTML=t})</script>".to_owned())
    }
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_page_that_renders_after_loading_is_observed_rendered_and_steps_report_changes() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    let origin = format!("http://127.0.0.1:{}", serve(late_page).await);
    page.goto(&origin).await.unwrap();
    let (_directory, operations, agent) = session();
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

async fn saving_page(_: u16, path: String) -> (&'static str, String) {
    match path.as_str() {
        "/save" => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
        "/unsaved" => {
            return (
                "text/html",
                "<button id=go onclick=\"fetch('/save').then(()=>{location='/other'})\">Save</button><script>onbeforeunload=event=>event.preventDefault()</script>".to_owned(),
            )
        }
        _ => {}
    }
    (
        "text/html",
        "<button id=go onclick=\"fetch('/save').then(()=>alert('Saved'))\">Save</button>"
            .to_owned(),
    )
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_dialog_that_opens_during_the_look_after_a_step_ends_the_look() {
    let browser = browser().await;
    let origin = format!("http://127.0.0.1:{}", serve(saving_page).await);
    let (_directory, operations, agent) = session();
    for (path, kind) in [("/", "alert"), ("/unsaved", "beforeunload")] {
        let page = browser.new_page(&format!("{origin}{path}")).await.unwrap();
        let view = agent
            .observe(&browser, &page, AgentObserveArgs::default())
            .await
            .unwrap();
        let result = agent
            .step(
                &browser,
                &browser,
                &page,
                &operations,
                AgentStepArgs {
                    timeout_ms: 60_000,
                    ..explore(AgentAction::Click {
                        target: target_of(&view, "Save"),
                        human: false,
                    })
                },
            )
            .await
            .unwrap();
        assert_eq!(
            result.operation.unwrap().outcome,
            ActionOutcome::OutcomeUnknown
        );
        assert!(result.observation.is_none());
        let error = result.observation_error.unwrap();
        assert!(error.starts_with("dialog_open: "), "{error}");
        assert!(error.contains(kind), "{error}");
    }
    browser.close().await.unwrap();
}

async fn polling_page(_: u16, path: String) -> (&'static str, String) {
    if path == "/poll" {
        std::future::pending::<()>().await;
    }
    if path == "/add" {
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    }
    (
        "text/html",
        "<p id=out>0</p><button onclick='show()'>Count</button><button onclick='fetch(`/add`).then(show)'>Add</button><script>let n=0;const show=()=>{document.querySelector('#out').textContent=`total ${++n}`};fetch('/poll')</script>".to_owned(),
    )
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_step_beside_a_long_poll_waits_only_for_its_own_request() {
    const IN_VAIN: std::time::Duration = std::time::Duration::from_millis(1500);
    let browser = browser().await;
    let origin = format!("http://127.0.0.1:{}", serve(polling_page).await);
    let page = browser.new_page(&origin).await.unwrap();
    let (_directory, operations, agent) = session();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let mut quickest = IN_VAIN;
    for (total, name) in ["Count", "Add", "Count", "Add", "Add", "Count"]
        .into_iter()
        .enumerate()
    {
        let click = explore(AgentAction::Click {
            target: target_of(&view, name),
            human: false,
        });
        let started = std::time::Instant::now();
        let result = agent
            .step(&browser, &browser, &page, &operations, click)
            .await
            .unwrap();
        quickest = quickest.min(started.elapsed());
        eprintln!("{name} {:?}", started.elapsed());
        let text = result.changes.unwrap().text.unwrap();
        assert!(text.ends_with(&(total + 1).to_string()), "{text}");
    }
    assert!(quickest < IN_VAIN, "every step waited for the poll");
    browser.close().await.unwrap();
}

async fn spare_locator_page(port: u16, path: String) -> (&'static str, String) {
    let body = match path.as_str() {
        "/frame" => {
            r#"<button id="framed" data-testid="pay">Pay now</button><button id="twice">Twice inside</button><p id="inner">Inner</p>"#
        }
        "/cross" => r#"<button id="cross" data-testid="other">Cross pay</button>"#,
        _ => {
            r#"<button id="plain" data-testid="save-order" name="save">Save order</button>
<button id="twice" class="first" data-testid="first">First</button><button id="twice" class="second">Second</button>
<button data-testid="twins">Twin</button><button data-testid="twins">Twin</button>
<input id="everything" data-testid="t" data-test="t2" data-qa="t3" data-cy="t4" name="everything">
<label>City <input id="city" name="city" placeholder="Where?"></label>
<label>Town <input class="town" placeholder="Where?"></label>
<button class="odd" data-testid="a&quot;b\c ]é☃&#10;d" name="odd:name">Odd ü one</button>
<input class="odd-input" data-qa="it's &lt;b&gt; {x} \" placeholder="&quot;Quoted&quot; \ ☃" name="q-1">
<a class="link" href="/a&quot;b?q">Queried</a><a class="path" href="/café/one'two">Path</a>
<div id="open"></div><div id="closed"></div>
<iframe src="/frame"></iframe><iframe src="http://localhost:PORT/cross"></iframe>
<script>
document.querySelector('#open').attachShadow({mode:'open'}).innerHTML='<button id="deep" data-testid="plain-deep">Deep</button><button id="twice">Shadow twice</button><div id="host"></div>';
document.querySelector('#open').shadowRoot.querySelector('#host').attachShadow({mode:'open'}).innerHTML='<input id="deeper" placeholder="Deeper">';
document.querySelector('#closed').attachShadow({mode:'closed'}).innerHTML='<button id="sealed" data-testid="sealed-one">Sealed</button>';
</script>"#
        }
    };
    (
        "text/html",
        format!("<!doctype html><meta charset=utf-8>{body}").replace("PORT", &port.to_string()),
    )
}

async fn pinned(page: &eoka_server::eoka::Page, target: &str) -> LocatorSpec {
    let element = page.locator(target).element().await.unwrap();
    *element.locator("*").specification().within.unwrap()
}

async fn spares(
    page: &eoka_server::eoka::Page,
    element: &LocatorSpec,
    primary: &str,
) -> Vec<String> {
    let primary: LocatorSpec = primary.parse().unwrap();
    let role = match &primary.query {
        LocatorQuery::Role {
            role,
            name: Some(name),
            ..
        } => Some((role.as_str(), name.as_str())),
        _ => None,
    };
    let Some(known) = eoka_server::script::known(page, element).await else {
        return Vec::new();
    };
    eoka_server::script::fallbacks(page, &known, &primary, role)
        .await
        .into_iter()
        .map(|spec| match &spec.frame_id {
            Some(_) => format!("framed {}", LocatorSpec::new(spec.query)),
            None => spec.to_string(),
        })
        .collect()
}

async fn spare_locator_tab(browser: &Browser) -> eoka_server::eoka::Page {
    let page = browser.new_blank_page().await.unwrap();
    let port = serve(spare_locator_page).await;
    page.goto(format!("http://127.0.0.1:{port}/"))
        .await
        .unwrap();
    for rendered in ["css:#inner", "css:#cross"] {
        page.wait_until(eoka_server::eoka::Expectation::visible(rendered))
            .await
            .unwrap();
    }
    page
}

#[tokio::test]
#[ignore = "requires Chrome; spare locator regression"]
async fn spare_locators_name_only_the_acted_on_element() {
    let browser = browser().await;
    let page = spare_locator_tab(&browser).await;
    let cases: &[(&str, &str, &str, Option<&str>)] = &[
        (
            "css:#plain",
            "role:button:Save order",
            r#"css:[data-testid="save-order"] | css:#plain | css:button[name="save"]"#,
            None,
        ),
        (
            "text:Save order",
            "text:Save order",
            r#"css:[data-testid="save-order"] | css:#plain | css:button[name="save"]"#,
            None,
        ),
        (
            "css:.first",
            "role:button:First",
            r#"css:[data-testid="first"] | text:First"#,
            None,
        ),
        ("css:.second", "role:button:Second", "text:Second", None),
        (
            "css:#twice",
            "css:#twice",
            "",
            Some(r#"css:[data-testid="first"]"#),
        ),
        ("css:[data-testid=twins]", "role:button:Twin", "", None),
        (
            "css:#everything",
            "css:#everything",
            r#"css:[data-testid="t"] | css:[data-test="t2"] | css:[data-qa="t3"]"#,
            None,
        ),
        (
            "placeholder:Where?",
            "placeholder:Where?",
            "",
            Some(r#"css:#city | css:input[name="city"]"#),
        ),
        (
            "css:#city",
            "role:textbox:City",
            r#"css:#city | css:input[name="city"] | label:City"#,
            None,
        ),
        (
            "label:City",
            "label:City",
            r#"css:#city | css:input[name="city"]"#,
            None,
        ),
        ("css:.town", "role:textbox:Town", "label:Town", None),
        ("css:.odd", "role:button:Odd ü one", "text:Odd ü one", None),
        (
            "css:.odd-input",
            "css:.odd-input",
            r#"css:[data-qa="it's <b> {x} \\"] | css:input[name="q-1"] | placeholder:"Quoted" \ ☃"#,
            None,
        ),
        ("css:.link", "role:link:Queried", "text:Queried", None),
        (
            "css:.path",
            "role:link:Path",
            r#"css:a[href="/café/one'two"] | text:Path"#,
            None,
        ),
        (
            "css:#deep",
            "role:button:Deep",
            r#"css:[data-testid="plain-deep"] | css:#deep | text:Deep"#,
            None,
        ),
        ("css:#deeper", "css:#deeper", "placeholder:Deeper", None),
        ("text:Shadow twice", "text:Shadow twice", "", None),
        (
            "css:#sealed",
            "role:button:Sealed",
            r#"css:[data-testid="sealed-one"] | css:#sealed | text:Sealed"#,
            None,
        ),
        (
            "css:#framed",
            "role:button:Pay now",
            r#"css:[data-testid="pay"] | css:#framed | text:Pay now"#,
            Some(r#"framed css:[data-testid="pay"] | framed css:#framed | framed text:Pay now"#),
        ),
        (
            "text:Pay now",
            "text:Pay now",
            r#"css:[data-testid="pay"] | css:#framed"#,
            Some(r#"framed css:[data-testid="pay"] | framed css:#framed"#),
        ),
        (
            "text:Twice inside",
            "text:Twice inside",
            "",
            Some("framed css:#twice"),
        ),
        (
            "css:#cross",
            "role:button:Cross pay",
            r#"css:[data-testid="other"] | css:#cross | text:Cross pay"#,
            Some(""),
        ),
        (
            "text:Cross pay",
            "text:Cross pay",
            r#"css:[data-testid="other"] | css:#cross"#,
            Some(""),
        ),
    ];
    let mut wrong = Vec::new();
    for (target, primary, live, viewed) in cases {
        let found = spares(&page, &target.parse().unwrap(), primary).await;
        if found.join(" | ") != *live {
            wrong.push(format!("{target}: {found:?}"));
        }
        let found = spares(&page, &pinned(&page, target).await, primary).await;
        if found.join(" | ") != viewed.unwrap_or(live) {
            wrong.push(format!("{target} from a view: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    for unusable in ["css:p ~", "css:#absent"] {
        assert!(spares(&page, &unusable.parse().unwrap(), "css:p")
            .await
            .is_empty());
    }
    browser.close().await.unwrap();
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

async fn commands_sent(work: impl std::future::Future<Output = Vec<String>>) -> usize {
    let _uncached_interest = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    assert!(!work.with_subscriber(subscriber).await.is_empty());
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    log.matches("Sent CDP command").count()
}

#[tokio::test]
#[ignore = "requires Chrome; spare locator regression"]
async fn spare_locators_cost_a_few_round_trips() {
    let browser = browser().await;
    let page = spare_locator_tab(&browser).await;
    let live: LocatorSpec = "css:#plain".parse().unwrap();
    let viewed = pinned(&page, "css:#plain").await;
    let named: LocatorSpec = "text:Save order".parse().unwrap();
    let mut sent = Vec::new();
    for element in [&live, &viewed, &named] {
        sent.push(commands_sent(spares(&page, element, "role:button:Save order")).await);
    }
    assert_eq!(sent[..2], [3, 4], "{sent:?}");
    assert!((5..=10).contains(&sent[2]), "{sent:?}");
    browser.close().await.unwrap();
}

async fn framed_towns(port: u16, path: String) -> (&'static str, String) {
    let body = if path == "/form" {
        let towns: String = (1..=30)
            .map(|n| format!("<option value=t{n}>Town {n}</option>"))
            .collect();
        format!("<label>Town<select id=town multiple>{towns}</select></label>")
    } else {
        format!("<iframe src=\"http://localhost:{port}/form\"></iframe>")
    };
    ("text/html", body)
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_wrong_option_in_a_cross_site_frame_names_the_closest_ones() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    let origin = format!("http://127.0.0.1:{}", serve(framed_towns).await);
    page.goto(&origin).await.unwrap();
    let (_directory, operations, agent) = session();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let town = view.controls.iter().find(|c| c.name == "Town").unwrap();
    assert_eq!(town.options.len(), 30);
    assert_eq!(town.value, None);
    let select = |value: &str| {
        step(AgentAction::Select {
            target: town.target.clone(),
            value: value.into(),
        })
    };
    let started = std::time::Instant::now();
    let refused = agent
        .step(&browser, &browser, &page, &operations, select("Tawn 27"))
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    let error = refused.operation_error.unwrap();
    assert_eq!(error.code, "target_unavailable");
    assert!(
        error
            .message
            .contains("; closest of 30 options: \"Town 27\""),
        "{}",
        error.message
    );
    let picked = agent
        .step(&browser, &browser, &page, &operations, select("Town 27"))
        .await
        .unwrap();
    let changed = &picked.changes.unwrap().changed;
    assert_eq!(changed[0].value.as_deref(), Some("Town 27"));
    assert_eq!(changed[0].options.len(), 30);
    browser.close().await.unwrap();
}

async fn write_page(page: &eoka_server::eoka::Page, html: &str) {
    let html = serde_json::to_string(html).unwrap();
    page.eval(&format!(
        "document.open();document.write({html});document.close()"
    ))
    .discard()
    .await
    .unwrap();
}

async fn view_of(browser: &Browser, html: &str, args: serde_json::Value) -> AgentObservation {
    let page = browser.new_blank_page().await.unwrap();
    write_page(&page, html).await;
    AgentSession::default()
        .observe(browser, &page, serde_json::from_value(args).unwrap())
        .await
        .unwrap()
}

fn rows_of(view: &AgentObservation) -> Vec<(&str, Option<&str>)> {
    view.controls
        .iter()
        .map(|control| (control.name.as_str(), control.row.as_deref()))
        .collect()
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn slotted_text_names_a_control_and_a_tree_item_leaves_out_its_children() {
    let browser = browser().await;
    let view = view_of(
        &browser,
        r#"<script>customElements.define("x-button", class extends HTMLElement {
            constructor() { super(); this.attachShadow({mode: "open"}).innerHTML = "<button><slot name=icon></slot><slot>Fallback</slot></button>"; }
        })</script>
        <x-button>Create <b>order</b></x-button><x-button></x-button>
        <ul role=tree><li role=treeitem aria-expanded=true>Europe<ul role=group><li role=treeitem>France</li></ul></li></ul>"#,
        serde_json::json!({}),
    )
    .await;
    let names: Vec<&str> = view.controls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Create order", "Fallback", "Europe", "France"]);
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn controls_that_look_alike_say_which_row_they_are_in() {
    let browser = browser().await;
    let row = |id: &str, name: &str| {
        format!("<tr><td>{id}</td><td>{name}</td><td><div class=act><button>Edit</button></div><div class=act><button><svg></svg></button></div></td></tr>")
    };
    let view = view_of(
        &browser,
        &format!(
            "<button>New</button><table>{}{}{}</table><div class=card><h3>A very long title that does not fit in the space</h3><button>Buy</button></div><div class=card><h3>Pen</h3><button>Buy</button></div><p>5 points | <a href=/a>hide</a></p><p>6 points | <a href=/b>hide</a></p><ul><li>Oak table <a href=/c>Change</a> <a href=/d>Drop</a></li><li>Elm chair <a href=/e>Change</a> <a href=/f>Drop</a></li><li>By <a href=/g>Ann</a> on Monday</li><li>By <a href=/h>Ann</a> on Friday</li></ul>",
            row("1", "Ava"),
            row("2", "Ben"),
            row("3", "Cy L")
        ),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(
        rows_of(&view),
        [
            ("New", None),
            ("Edit", Some("Ava")),
            ("", Some("Ava")),
            ("Edit", Some("Ben")),
            ("", Some("Ben")),
            ("Edit", Some("Cy L")),
            ("", Some("Cy L")),
            ("Buy", Some("A very long title that does not fit in…")),
            ("Buy", Some("Pen")),
            ("hide", None),
            ("hide", None),
            ("Change", Some("Oak table")),
            ("Drop", Some("Oak table")),
            ("Change", Some("Elm chair")),
            ("Drop", Some("Elm chair")),
            ("Ann", None),
            ("Ann", None),
        ]
    );
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn an_open_dialog_comes_first_only_when_the_page_does_not_fit() {
    let browser = browser().await;
    let page = |buttons: usize, layer: &str| {
        let words = "word ".repeat(600);
        let buttons: String = (0..buttons)
            .map(|n| format!("<button>B{n}</button>"))
            .collect();
        format!("<main>{buttons}<p>{words}</p></main>{layer}")
    };
    let dialog = "<div role=dialog style='position:fixed;top:0;left:0'><h2>New order</h2><button>Save</button></div>";
    let menu = "<div style='position:absolute;top:0'><ul role=menu><li role=menuitem>Archive</li></ul></div>";
    let popup = "<x-dialog><p>Slotted</p><button>Save</button></x-dialog><script>customElements.define('x-dialog',class extends HTMLElement{constructor(){super();this.attachShadow({mode:'open'}).innerHTML='<div role=dialog><slot></slot></div>'}})</script>";
    for (layer, first, said) in [
        (dialog, "Save", "New order"),
        (menu, "Archive", "Archive"),
        (popup, "Save", "Slotted"),
    ] {
        let view = view_of(&browser, &page(50, layer), serde_json::json!({})).await;
        assert_eq!(view.controls[0].name, first);
        assert_eq!(view.controls[1].name, "B0");
        assert!(view.truncated);
        let text = &view.page.as_ref().unwrap().text_excerpt;
        assert!(text.starts_with(said), "{text}");
        let small = view_of(&browser, &page(3, layer), serde_json::json!({})).await;
        assert_eq!(small.controls[0].name, "B0");
        assert_eq!(small.controls[3].name, first);
    }
    for closed in [
        "<div role=dialog style='position:fixed;left:-900px;width:300px;height:50px'><button>Drawer</button></div>",
        "<nav style='position:fixed;top:0'><ul role=menu><li role=menuitem>Home</li></ul></nav>",
        "<ul role=listbox><li role=option>Inline</li></ul>",
        "<div role=dialog hidden><button>Hidden</button></div>",
    ] {
        let view = view_of(&browser, &page(50, closed), serde_json::json!({})).await;
        assert_eq!(view.controls[0].name, "B0", "{closed}");
        let text = &view.page.as_ref().unwrap().text_excerpt;
        assert!(text.starts_with("B0"), "{closed}");
    }
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_dialog_on_a_crowded_page_is_reported_when_it_opens_and_when_it_closes() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    let buttons: String = (0..50).map(|n| format!("<button>B{n}</button>")).collect();
    write_page(&page, &format!("<button onclick='box.hidden=false'>Open</button>{buttons}<div id=box hidden role=dialog style='position:fixed;top:0;left:0'><button onclick='box.hidden=true'>Close</button><input aria-label=Name></div>")).await;
    let (_directory, operations, agent) = session();
    let view = agent
        .observe(&browser, &page, AgentObserveArgs::default())
        .await
        .unwrap();
    let click = |target: String| {
        explore(AgentAction::Click {
            target,
            human: false,
        })
    };
    let opened = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            click(target_of(&view, "Open")),
        )
        .await
        .unwrap();
    let changes = opened.changes.unwrap();
    let added: Vec<&str> = changes.added.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(added, ["Close", "Name"]);
    assert!(changes.removed.is_empty());
    let close = changes.added[0].target.clone();
    let closed = agent
        .step(&browser, &browser, &page, &operations, click(close))
        .await
        .unwrap();
    let changes = closed.changes.unwrap();
    assert!(changes.added.is_empty(), "{:?}", changes.added);
    assert_eq!(changes.removed.len(), 2);
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn a_step_reports_a_control_that_only_a_later_page_of_the_view_listed() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML=Array.from({length:60},(_,i)=>`<button onclick=\"this.textContent='Done ${i}'\">Pay ${i}</button>`).join('')+'<button onclick=\"document.querySelector(`button:nth-of-type(56)`).remove()\">Drop</button><button onclick=\"document.body.insertAdjacentHTML(`beforeend`,`<button>Extra</button>`)\">Add</button>'").discard().await.unwrap();
    let (_directory, operations, agent) = session();
    agent.snapshot(&page, false).await.unwrap();
    let view = agent.list(&page).await.unwrap();
    let target = |name: &str| target_of(&view, name);
    let click = |target: String| {
        agent.step(
            &browser,
            &browser,
            &page,
            &operations,
            explore(AgentAction::Click {
                target,
                human: false,
            }),
        )
    };
    let paid = click(target("Pay 50")).await.unwrap();
    assert_eq!(paid.observation.unwrap().controls.len(), 40);
    let changed = paid.changes.unwrap().changed;
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].name, "Done 50");
    assert_eq!(changed[0].target, target("Pay 50"));
    let dropped = click(target("Drop")).await.unwrap().changes.unwrap();
    assert_eq!(dropped.removed, [target("Pay 55")]);
    let added = click(target("Add")).await.unwrap().changes.unwrap().added;
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].name, "Extra");
}

#[tokio::test]
#[ignore = "requires Chrome; agent tool regression"]
async fn text_that_only_disappears_brings_the_whole_view() {
    let browser = browser().await;
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<button>Hide</button><p>Payment failed</p>';document.querySelector('button').onmousedown=(event)=>{event.preventDefault();document.querySelector('p').remove()}").discard().await.unwrap();
    let (_directory, operations, agent) = session();
    let view = agent.list(&page).await.unwrap();
    let hidden = agent
        .step(
            &browser,
            &browser,
            &page,
            &operations,
            explore(AgentAction::Click {
                target: target_of(&view, "Hide"),
                human: false,
            }),
        )
        .await
        .unwrap();
    assert!(hidden.changes.is_none());
    assert_eq!(
        hidden.observation.unwrap().page.unwrap().text_excerpt,
        "Hide"
    );
}
