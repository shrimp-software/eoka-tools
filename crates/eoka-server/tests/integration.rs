#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use eoka_server::agent::AgentSession;
use eoka_server::eoka::{Browser, Page};
use eoka_server::{annotate, spa};
use futures_util::StreamExt;
use tokio_tungstenite::{accept_async, connect_async};

async fn open(html: &str) -> (Browser, Page) {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.goto(format!("data:text/html,{html}")).await.unwrap();
    (browser, page)
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn detect_router_falls_back_to_the_history_api() {
    let (browser, page) = open("<button>Hello</button>").await;

    assert!(spa::detect_router(&page).await.unwrap().can_navigate);

    browser.close().await.unwrap();
}

fn session() -> (tempfile::TempDir, AgentSession) {
    let directory = tempfile::tempdir().unwrap();
    let agent = AgentSession::in_directory(directory.path().into());
    (directory, agent)
}

const PLACES: &str = r#"
<style>body{margin:0;height:4000px}button{position:absolute;width:80px;height:30px}</style>
<button style="left:10px;top:20px">Above</button>
<button style="left:10px;top:1020px">Plain</button>
<button style="left:100px;top:520px;zoom:2">Zoomed</button>
<button style="left:300px;top:1100px;transform:rotate(30deg) scale(1.5)">Turned</button>
<div id="host" style="position:absolute;left:10px;top:1200px;width:80px;height:30px"></div>
<iframe style="position:absolute;left:10px;top:1300px" srcdoc="<button>Framed</button>"></iframe>
<button style="left:10px;top:3000px">Below</button>
"#;

const FILL_PLACES: &str = "() => {
    window.targets = {};
    const root = document.getElementById('host').attachShadow({mode: 'closed'});
    root.innerHTML = '<button style=\"width:80px;height:30px\">Closed</button>';
    const all = [...document.querySelectorAll('button'), root.firstChild];
    for (const button of all) window.targets[button.textContent] = button;
    document.documentElement.style.zoom = 1.25;
    document.body.style.transform = 'translateY(5px)';
    scrollTo(0, 1250);
    const policy = document.createElement('meta');
    policy.httpEquiv = 'Content-Security-Policy';
    policy.content = \"style-src 'none'\";
    document.head.append(policy);
}";

async fn places(browser: &Browser) -> Page {
    let page = browser.new_blank_page().await.unwrap();
    let html = serde_json::to_string(PLACES).unwrap();
    page.eval(&format!(
        "document.body.innerHTML = {html}; ({FILL_PLACES})()"
    ))
    .discard()
    .await
    .unwrap();
    page
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn labels_sit_on_the_visible_controls_and_the_list_keeps_every_control() {
    let browser = Browser::launch().await.unwrap();
    let page = places(&browser).await;
    let (_directory, agent) = session();

    let (controls, labels, observation) = agent.labelled(&page).await.unwrap();
    let target = |name: &str| {
        let control = observation.controls.iter().find(|c| c.name == name);
        control.unwrap().target.clone()
    };
    for name in [
        "Above", "Plain", "Zoomed", "Turned", "Closed", "Framed", "Below",
    ] {
        assert!(target(name).starts_with("@e"), "{name} has no ref");
    }
    assert!(controls.draw_labels(&labels).await.unwrap());
    let mut drawn: Vec<String> = page
        .eval("[...document.querySelectorAll('.__eoka_label')].map(label => label.textContent)")
        .await
        .unwrap();
    drawn.sort();
    let mut visible = ["Plain", "Zoomed", "Turned", "Closed"].map(target);
    visible.sort();
    assert_eq!(drawn, visible);
    for name in ["Plain", "Zoomed", "Turned", "Closed"] {
        let label = serde_json::to_string(&target(name)).unwrap();
        let offset: f64 = page
            .eval(&format!(
                "(() => {{
                    const at = [...document.querySelectorAll('.__eoka_label')]
                        .find(label => label.textContent === {label})
                        .previousElementSibling.getBoundingClientRect();
                    const wanted = window.targets['{name}'].getBoundingClientRect();
                    return Math.max(Math.abs(at.left - wanted.left), Math.abs(at.top - wanted.top));
                }})()"
            ))
            .await
            .unwrap();
        assert!(offset <= 1.0, "{name} is labelled {offset}px away");
    }

    browser.close().await.unwrap();
}

async fn overlay_pixels(viewer: &Page, png: &[u8]) -> u32 {
    let bytes = serde_json::to_string(png).unwrap();
    viewer
        .eval(&format!(
            "(async () => {{
                const image = await createImageBitmap(new Blob([new Uint8Array({bytes})]));
                const canvas = new OffscreenCanvas(image.width, image.height);
                const context = canvas.getContext('2d');
                context.drawImage(image, 0, 0);
                const data = context.getImageData(0, 0, image.width, image.height).data;
                let red = 0;
                for (let i = 0; i < data.length; i += 4) {{
                    if (data[i] > 200 && data[i + 1] < 100 && data[i + 2] < 100) red++;
                }}
                return red;
            }})()"
        ))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn every_annotated_capture_holds_its_labels_and_removes_them_even_after_an_interrupted_one() {
    let browser = Browser::launch().await.unwrap();
    let page = places(&browser).await;
    let (_directory, agent) = session();
    let (controls, labels, _) = agent.labelled(&page).await.unwrap();
    let viewer = browser.new_blank_page().await.unwrap();
    assert!(controls.draw_labels(&labels).await.unwrap());

    for front in [&page, &viewer] {
        browser.activate_tab(front.target_id()).await.unwrap();
        for attempt in 0..5 {
            let png = annotate::annotated_screenshot(&page, &controls, &labels)
                .await
                .unwrap();
            let red = overlay_pixels(&viewer, &png).await;
            assert!(red > 500, "capture {attempt} has {red} label pixels");
            assert!(page
                .eval::<bool>("!document.getElementById('__eoka_overlay')")
                .await
                .unwrap());
        }
    }

    browser.close().await.unwrap();
}

async fn counted(endpoint: String) -> (String, Arc<AtomicUsize>) {
    let sent = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}", listener.local_addr().unwrap());
    let count = sent.clone();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (to_client, from_client) = accept_async(socket).await.unwrap().split();
        let (to_chrome, from_chrome) = connect_async(endpoint).await.unwrap().0.split();
        let requests = from_client.inspect(|_| {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let _ = tokio::join!(requests.forward(to_chrome), from_chrome.forward(to_client));
    });
    (address, sent)
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn an_annotated_capture_costs_the_same_messages_on_any_size_of_page() {
    let chrome = Browser::launch_with(|config| {
        config
            .launch
            .extra_args
            .push("--remote-debugging-port=0".into());
    })
    .await
    .unwrap();
    let (address, sent) = counted(chrome.endpoint().unwrap().to_owned()).await;
    let browser = Browser::connect(address).await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let (_directory, agent) = session();
    let mut costs = Vec::new();
    for count in [5, 3000, 10] {
        page.eval(&format!(
            "document.body.innerHTML = Array.from({{length: {count}}}, (_, i) => `<button>Buy ${{i}}</button>`).join('')"
        ))
        .discard()
        .await
        .unwrap();
        let before = sent.load(Ordering::Relaxed);
        let (controls, labels, observation) = agent.labelled(&page).await.unwrap();
        annotate::annotated_screenshot(&page, &controls, &labels)
            .await
            .unwrap();
        costs.push(sent.load(Ordering::Relaxed) - before);
        assert_eq!(observation.controls.len(), count);
        assert_eq!(labels.len(), count);
    }
    assert!(
        costs.iter().all(|cost| *cost <= 40),
        "messages per capture: {costs:?}"
    );

    browser.close().await.unwrap();
    chrome.close().await.unwrap();
}
