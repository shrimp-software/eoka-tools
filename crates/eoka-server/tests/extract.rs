#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{ExtractArgs, ReadArgs};
use eoka_server::eoka::{Browser, StealthConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Site {
    port: u16,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Site {
    fn drop(&mut self) {
        self.task.abort();
    }
}

const PRICES: &str = "<table><caption>Plans</caption><tr><th>Plan</th><th>Price</th></tr><tr><td><a href=/basic>Basic</a></td><td>$5</td></tr><tr><td><a href=/pro>Pro</a></td><td>$15</td></tr><tr><td><a href=/team>Team</a></td><td>$40</td></tr></table>";

fn top(port: u16) -> String {
    let cards = (1..=4)
        .map(|n| format!("<li class=card><h3><a href=/item/{n}>Gadget {n}</a></h3><span class=price>${n}9.00</span></li>"))
        .collect::<String>();
    format!(
        "<title>Shop</title><nav><a href=/a>Home</a> <a href=/b>About</a> <a href=/c>Help</a></nav><main><h1>Spring catalogue</h1><p>Our spring catalogue has new gadgets, fresh prices, and the same free shipping.</p><iframe srcdoc=\"<p>Same-origin frame note.</p>\"></iframe><iframe id=plans src=\"http://localhost:{port}/plans\"></iframe><div id=open></div><shop-list id=closed></shop-list><p>Shipping is free over $50.</p></main><footer>Copyright footer text</footer><script>document.getElementById('open').attachShadow({{mode:'open'}}).innerHTML='<p>Open shadow paragraph.</p>';document.getElementById('closed').attachShadow({{mode:'closed'}}).innerHTML='<ul>{cards}</ul>'</script>"
    )
}

async fn site() -> Site {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut data = [0; 8192];
                let read = socket.read(&mut data).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..read]);
                let html = if request.starts_with("GET /plans ") {
                    PRICES.to_owned()
                } else {
                    top(port)
                };
                let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len());
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    Site { port, task }
}

async fn browser() -> Browser {
    Browser::launch_with_config({
        let mut config = StealthConfig::default();
        config.headless = true;
        config.geo_align = false;
        config
    })
    .await
    .unwrap()
}

async fn settled(page: &eoka_server::eoka::Page) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while page.frame_sessions().await.unwrap().len() < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

fn position(text: &str, needle: &str) -> usize {
    assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
    text.find(needle).unwrap()
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn read_covers_iframes_and_shadow_roots_in_document_order() {
    let site = site().await;
    let browser = browser().await;
    let page = browser
        .new_page(&format!("http://127.0.0.1:{}/", site.port))
        .await
        .unwrap();
    settled(&page).await;
    let read = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap();
    let text = &read.text;
    let order = [
        "# Spring catalogue",
        "free shipping.",
        "Same-origin frame note.",
        "| Plan | Price |",
        "| [Pro](/pro) | $15 |",
        "Open shadow paragraph.",
        "[Gadget 3](/item/3)",
        "Shipping is free over $50.",
    ]
    .map(|needle| position(text, needle));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    assert!(!text.contains("About"), "navigation stays out: {text}");
    assert!(!text.contains("Copyright"), "footer stays out: {text}");
    assert!(!read.truncated);

    let full = eoka_server::extract::read(
        &page,
        ReadArgs {
            full: true,
            no_links: true,
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap();
    assert!(full.text.contains("About") && full.text.contains("Copyright"));
    assert!(!full.text.contains("](/"));

    let cut = eoka_server::extract::read(
        &page,
        ReadArgs {
            max_chars: 20,
            offset: 2,
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(cut.next_offset, Some(22));
    assert!(cut.text.starts_with("Spring catalogue\n"), "{}", cut.text);

    let scoped = eoka_server::extract::read(
        &page,
        ReadArgs {
            selector: Some("table".into()),
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap();
    assert!(scoped.text.starts_with("Plans"), "{}", scoped.text);
    let missing = eoka_server::extract::read(
        &page,
        ReadArgs {
            selector: Some("#absent".into()),
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap_err();
    assert!(
        missing.message.contains("no element matches #absent"),
        "{}",
        missing.message
    );
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn extract_finds_tables_in_iframes_and_lists_in_closed_shadow_roots() {
    let site = site().await;
    let browser = browser().await;
    let page = browser
        .new_page(&format!("http://127.0.0.1:{}/", site.port))
        .await
        .unwrap();
    settled(&page).await;
    let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap();
    let cards = extracted
        .groups
        .iter()
        .find(|group| group.kind == "list")
        .unwrap();
    assert_eq!(cards.columns, ["title", "title_url", "price"]);
    assert_eq!(cards.rows[1], ["Gadget 2", "/item/2", "$29.00"]);
    assert_eq!(cards.count, 4);
    let plans = extracted
        .groups
        .iter()
        .find(|group| group.kind == "table")
        .unwrap();
    assert_eq!(plans.name, "Plans");
    assert_eq!(plans.columns, ["Plan", "Plan url", "Price"]);
    assert_eq!(plans.rows[2], ["Team", "/team", "$40"]);
    assert!(plans.frame.as_deref().unwrap().ends_with("/plans"));

    let filled = eoka_server::extract::extract(
        &page,
        serde_json::from_value(serde_json::json!({"schema": {"type": "array", "items": {"type": "object", "properties": {"name": {"type": "string"}, "price": {"type": "number"}, "link": {"type": "string"}, "rating": {"type": "number"}}}}}))
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        filled.data.unwrap()[0],
        serde_json::json!({"name": "Gadget 1", "price": 19.0, "link": "/item/1"})
    );
    assert_eq!(filled.missing, ["[].rating"]);
}
