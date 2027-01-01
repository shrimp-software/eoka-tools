#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use eoka_protocol::{HandoffArgs, HandoffState, HandoffWaitArgs};
use eoka_server::eoka::Browser;
use eoka_server::live::Live;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(url: &str, origin: Option<&str>) -> Result<Socket, String> {
    let (base, token) = url.split_once("/#").unwrap();
    let address = format!("{}/ws?token={token}", base.replace("http://", "ws://"));
    let mut request = address.into_client_request().unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("Origin", origin.parse().unwrap());
    }
    tokio_tungstenite::connect_async(request)
        .await
        .map(|(socket, _)| socket)
        .map_err(|error| error.to_string())
}

async fn next_of(socket: &mut Socket, kind: &str) -> Value {
    next_where(socket, kind, |_| true).await
}

async fn next_where(socket: &mut Socket, kind: &str, wanted: impl Fn(&Value) -> bool) -> Value {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(Ok(Message::Text(text))) = socket.next().await {
                let message: Value = serde_json::from_str(text.as_str()).unwrap();
                if message["t"] == kind && wanted(&message) {
                    return message;
                }
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {kind} message"))
}

async fn send(socket: &mut Socket, message: Value) {
    socket
        .send(Message::text(message.to_string()))
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; live view streaming, trusted input and handoff"]
async fn a_person_watches_types_and_hands_back_through_the_live_view() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval("document.body.innerHTML='<input id=code style=\"position:fixed;left:0;top:0;width:200px;height:40px\">';window.__events=[];for(const t of ['mousedown','keydown','input'])document.addEventListener(t,e=>window.__events.push(t+':'+e.isTrusted),true)")
        .discard()
        .await
        .unwrap();
    let live = Live::default();

    let view = live.start(&page, Some(false)).await.unwrap();
    assert!(view.url.starts_with("http://127.0.0.1:"));
    assert!(!view.control);
    assert!(connect(&view.url, Some("https://evil.example"))
        .await
        .is_err());
    assert!(connect(&view.url.replace('#', "#x"), None).await.is_err());

    let mut viewer = connect(&view.url, None).await.unwrap();
    assert_eq!(next_of(&mut viewer, "status").await["control"], false);
    let frame = next_of(&mut viewer, "frame").await;
    assert!(frame["data"].as_str().is_some_and(|data| data.len() > 100));
    assert!(frame["w"].as_f64().unwrap() > 0.0);

    send(&mut viewer, json!({"t":"mouse","type":"mousePressed","x":20,"y":20,"button":"left","buttons":1,"clickCount":1})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let ignored: Vec<String> = page.eval("window.__events").await.unwrap();
    assert!(
        ignored.is_empty(),
        "watch-only input reached the page: {ignored:?}"
    );

    let handoff = live
        .handoff(
            &page,
            &HandoffArgs {
                reason: "Type the code".into(),
            },
        )
        .await
        .unwrap();
    assert!(handoff.control);
    assert_eq!(handoff.handoff.unwrap().state, HandoffState::WithHuman);
    let status = next_where(&mut viewer, "status", |status| status["control"] == true).await;
    assert_eq!(status["handoff"]["reason"], "Type the code");

    for (kind, button, buttons) in [("mousePressed", "left", 1), ("mouseReleased", "left", 0)] {
        send(&mut viewer, json!({"t":"mouse","type":kind,"x":20,"y":20,"button":button,"buttons":buttons,"clickCount":1})).await;
    }
    for ch in ["4", "2"] {
        send(
            &mut viewer,
            json!({"t":"key","type":"down","key":ch,"code":format!("Digit{ch}"),"keyCode":48}),
        )
        .await;
        send(
            &mut viewer,
            json!({"t":"key","type":"up","key":ch,"code":format!("Digit{ch}"),"keyCode":48}),
        )
        .await;
    }
    send(&mut viewer, json!({"t":"text","text":"17"})).await;

    let early = live
        .wait(&HandoffWaitArgs { timeout_ms: 200 })
        .await
        .unwrap();
    assert_eq!(early.handoff.unwrap().state, HandoffState::WithHuman);

    send(&mut viewer, json!({"t":"handback","note":"  entered it  "})).await;
    let returned = live
        .wait(&HandoffWaitArgs { timeout_ms: 10_000 })
        .await
        .unwrap();
    let handoff = returned.handoff.unwrap();
    assert_eq!(handoff.state, HandoffState::Returned);
    assert_eq!(handoff.note.as_deref(), Some("entered it"));
    assert!(!returned.control);

    let value: String = page
        .eval("document.getElementById('code').value")
        .await
        .unwrap();
    assert_eq!(value, "4217");
    let events: Vec<String> = page.eval("window.__events").await.unwrap();
    assert!(!events.is_empty());
    assert!(
        events.iter().all(|event| event.ends_with(":true")),
        "{events:?}"
    );

    let stopped = live.stop().await;
    assert!(stopped.stopped);
    assert!(connect(&view.url, None).await.is_err());
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; stopping cancels a handoff a caller is waiting on"]
async fn stopping_the_live_view_cancels_an_open_handoff() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let live = Live::default();
    live.handoff(
        &page,
        &HandoffArgs {
            reason: "Solve the captcha".into(),
        },
    )
    .await
    .unwrap();
    let waiter = {
        let live = live.clone();
        tokio::spawn(async move { live.wait(&HandoffWaitArgs { timeout_ms: 10_000 }).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    let stopped = live.stop().await;
    assert_eq!(stopped.handoff.unwrap().state, HandoffState::Cancelled);
    let waited = waiter.await.unwrap().unwrap();
    assert_eq!(waited.handoff.unwrap().state, HandoffState::Cancelled);
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; the live view names the page it shows"]
async fn the_live_view_names_a_page_opened_right_after_another() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let live = Live::default();
    let view = live.start(&page, Some(false)).await.unwrap();
    let mut viewer = connect(&view.url, None).await.unwrap();
    next_of(&mut viewer, "frame").await;

    for title in ["first", "second", "third"] {
        page.goto(format!("data:text/html,<title>{title}</title><h1>{title}"))
            .await
            .unwrap();
        next_of(&mut viewer, "frame").await;
    }
    next_where(&mut viewer, "status", |status| status["title"] == "third").await;

    live.stop().await;
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; the viewer page says which pictures it has seen and keeps getting new ones"]
async fn the_viewer_page_keeps_getting_pictures() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let live = Live::default();
    let view = live.start(&page, Some(false)).await.unwrap();
    let person = Browser::launch().await.unwrap();
    let viewer = person.new_page(&view.url).await.unwrap();

    for color in ["rgb(200,0,0)", "rgb(0,200,0)", "rgb(0,0,200)"] {
        page.eval(&format!("document.body.style.background='{color}'"))
            .discard()
            .await
            .unwrap();
        let shown = format!(
            "(async()=>{{const wanted='{color}'.match(/\\d+/g).map(Number);const c=document.createElement('canvas');c.width=c.height=1;const g=c.getContext('2d');for(let i=0;i<100;i++){{const s=document.getElementById('screen');if(s.naturalWidth){{g.drawImage(s,0,0,1,1);const p=g.getImageData(0,0,1,1).data;if(wanted.every((w,i)=>Math.abs(w-p[i])<20))return true}}await new Promise(r=>setTimeout(r,50))}}return false}})()"
        );
        let pictured: bool = viewer.eval(&shown).await.unwrap();
        assert!(pictured, "{color}");
    }

    live.stop().await;
    person.close().await.unwrap();
    browser.close().await.unwrap();
}
