#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_server::eoka::{Browser, BrowserConfig, Page};
use eoka_server::{annotate, spa};

async fn open(html: &str) -> (Browser, Page) {
    let browser = Browser::launch()
        .config({
            let mut c = BrowserConfig::default();
            c.launch.headless = true;
            c
        })
        .await
        .unwrap();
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

#[tokio::test]
#[ignore = "requires Chrome"]
async fn annotated_screenshot_labels_controls_with_their_view_refs() {
    let (browser, page) = open(
        "<style>body{margin:0}</style><button style='position:absolute;left:10px;top:20px;width:80px;height:30px'>Click</button>",
    )
    .await;

    let session = page.session();
    let document: serde_json::Value = session
        .send("DOM.getDocument", &serde_json::json!({}))
        .await
        .unwrap();
    let found: serde_json::Value = session
        .send(
            "DOM.querySelector",
            &serde_json::json!({"nodeId": document["root"]["nodeId"], "selector": "button"}),
        )
        .await
        .unwrap();
    let described: serde_json::Value = session
        .send(
            "DOM.describeNode",
            &serde_json::json!({"nodeId": found["nodeId"]}),
        )
        .await
        .unwrap();
    let backend = described["node"]["backendNodeId"].as_i64().unwrap();
    let labels = [
        ((None, backend), "@e1".to_owned()),
        ((Some("child-frame".to_owned()), backend), "@e2".to_owned()),
    ]
    .into_iter()
    .collect();

    let boxes = annotate::boxes(&page, &labels).await;
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].label, "@e1");
    assert_eq!((boxes[0].x, boxes[0].y), (10.0, 20.0));
    assert_eq!((boxes[0].width, boxes[0].height), (80.0, 30.0));
    let png = annotate::annotated_screenshot(&page, &boxes).await.unwrap();
    assert!(png.starts_with(b"\x89PNG"), "not a PNG");

    browser.close().await.unwrap();
}
