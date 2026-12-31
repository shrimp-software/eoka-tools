#![expect(clippy::unwrap_used, reason = "tests and examples fail loudly")]

use eoka_protocol::{ExtractArgs, ReadArgs};
use eoka_server::eoka::{Browser, Page};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PRICES: &str = "<table><caption>Plans</caption><tr><th>Plan</th><th>Price</th></tr><tr><td><a href=/basic>Basic</a></td><td>$5</td></tr><tr><td><a href=/pro>Pro</a></td><td>$15</td></tr><tr><td><a href=/team>Team</a></td><td>$40</td></tr></table>";

const WRAPPED: &str = "<title>Wrapped</title><main><h1>Store</h1><div style=display:contents><p>A paragraph inside a display contents wrapper, as design systems write them.</p><a href=/more>More details</a></div><ul style=display:contents><li>alpha item</li><li>beta item</li><li>gamma item</li></ul><x-card><span slot=title>Slotted title</span><p>Light child paragraph.</p></x-card><table><tr><th>Name</th><th>Note</th></tr><tr><td>Alpha</td><td>first</td></tr><tr><td colspan=100>Full-width row</td></tr><tr><td>Beta</td><td>second</td></tr></table></main><script>customElements.define('x-card', class extends HTMLElement { constructor() { super(); this.attachShadow({mode: 'open'}).innerHTML = '<h2><slot name=title></slot></h2><slot></slot><p>Shadow paragraph.</p>'; } })</script>";

const STATE: &str = r#"<title>Deals</title><main><h2>Deals</h2><ul class=deals><li><a href=/d/1>Solar lamp</a> <span>$12.50</span></li><li><a href=/d/2>Rain jacket</a> <span>$80.00</span></li><li><a href=/d/3>Trail mix</a> <span>$4.25</span></li></ul></main><script id=__NEXT_DATA__ type=application/json>{"props":{"pageProps":{"deals":[{"id":1,"title":"Solar lamp","price":{"amount":12.5,"formatted":"$12.50"},"inStock":true},{"id":2,"title":"Rain jacket","price":{"amount":80,"formatted":"$80.00"},"inStock":false},{"id":3,"title":"Trail mix","price":{"amount":4.25,"formatted":"$4.25"},"inStock":true},{"id":4,"title":"Camp stove","price":{"amount":45,"formatted":"$45.00"},"inStock":true}],"previous":[{"title":"Gone kettle","sku":"K1"},{"title":"Gone toaster","sku":"T1"}]}}}</script><script>window.__STATE__ = JSON.parse('{"cart":{"items":[{"name":"Old cart item","qty":1},{"name":"Other cart item","qty":2}]}}')</script>"#;

const ENTITIES: &str = r"const cache = {};
for (let i = 0; i < 6; i++) {
    cache[`Lamp:${i}`] = {__typename: 'Lamp', name: `Solar lamp ${i}`, price: 10.5 + i, sku: `L-${i}`};
    cache[`Shop:${i}`] = {__typename: 'Shop', name: `Corner shop ${i}`, city: `Town ${i}`, phone: `555-${i}`};
}
const list = (type) => `<ul>${Object.values(cache).filter((item) => item.__typename === type).map((item) => `<li><b>${item.name}</b> <span>${item.price || item.city}</span></li>`).join('')}</ul>`;
document.body.innerHTML = `<main>${list('Lamp')}${list('Shop')}</main><script>window.__APOLLO_STATE__=${JSON.stringify(cache)}<\/script>`;";

const PRODUCT: &str = "<title>Arc lamp | Acme Home</title><main><h1>Arc lamp</h1><table><tr><th>Price</th><td>\u{a3}51.77</td></tr><tr><th>Availability</th><td>In stock (22 available)</td></tr></table></main>";

const CODE: &str = "<title>Code</title><main><h1>Markdown help</h1><p>Wrap code in backticks, as in <code>`print(1)`</code> or <code>a``b</code>, and keep reading after it.</p><pre><code class=language-md>Fence a block like this:\n```py\nprint(1)\n```</code></pre><p>The end of the guide for writing code.</p></main>";

const FRAMES: &str =
    "<title>Frames</title><frameset cols=50%,50%><frame src=/plans><frame src=/wrapped></frameset>";

fn top(port: u16) -> String {
    let cards = (1..=4)
        .map(|n| format!("<li class=card><h3><a href=/item/{n}>Gadget {n}</a></h3><span class=price>${n}9.00</span></li>"))
        .collect::<String>();
    format!(
        "<title>Shop</title><nav><a href=/a>Home</a> <a href=/b>About</a> <a href=/c>Help</a></nav><main><h1>Spring catalogue</h1><p>Our spring catalogue has new gadgets, fresh prices, and the same free shipping.</p><iframe srcdoc=\"<p>Same-origin frame note.</p>\"></iframe><iframe id=plans src=\"http://localhost:{port}/plans\"></iframe><div id=open></div><shop-list id=closed></shop-list><p>Shipping is free over $50.</p></main><footer>Copyright footer text</footer><script>document.getElementById('open').attachShadow({{mode:'open'}}).innerHTML='<p>Open shadow paragraph.</p>';document.getElementById('closed').attachShadow({{mode:'closed'}}).innerHTML='<ul>{cards}</ul>'</script>"
    )
}

async fn site() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut data = [0; 8192];
                let read = socket.read(&mut data).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..read]);
                let html = if request.starts_with("GET /plans ") {
                    PRICES.to_owned()
                } else if request.starts_with("GET /wrapped ") {
                    WRAPPED.to_owned()
                } else if request.starts_with("GET /state ") {
                    STATE.to_owned()
                } else if request.starts_with("GET /product ") {
                    PRODUCT.to_owned()
                } else if request.starts_with("GET /code ") {
                    CODE.to_owned()
                } else if request.starts_with("GET /frames ") {
                    FRAMES.to_owned()
                } else {
                    top(port)
                };
                let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len());
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    port
}

async fn open(path: &str) -> (Browser, Page) {
    let port = site().await;
    let browser = Browser::launch().await.unwrap();
    let page = browser
        .new_page(&format!("http://127.0.0.1:{port}{path}"))
        .await
        .unwrap();
    (browser, page)
}

async fn settled(page: &Page) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let frames = page.frames().await.unwrap();
            if frames.len() >= 3 && frames.iter().all(|frame| frame.info.url != "about:blank") {
                break;
            }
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
    let (_browser, page) = open("/").await;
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
    let (_browser, page) = open("/").await;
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

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn read_keeps_display_contents_wrappers_slotted_content_and_framesets() {
    let (_browser, page) = open("/wrapped").await;
    let text = eoka_server::extract::read(
        &page,
        ReadArgs {
            full: true,
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap()
    .text;
    let order = [
        "# Store",
        "A paragraph inside a display contents wrapper",
        "[More details](/more)",
        "- alpha item\n- beta item\n- gamma item",
        "## Slotted title",
        "Light child paragraph.",
        "Shadow paragraph.",
        "| Alpha | first |",
    ]
    .map(|needle| position(&text, needle));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    let article = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap()
        .text;
    position(&article, "A paragraph inside a display contents wrapper");

    page.eval("location.href='/frames'")
        .discard()
        .await
        .unwrap();
    settled(&page).await;
    let text = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap()
        .text;
    assert!(
        position(&text, "| [Pro](/pro) | $15 |") < position(&text, "# Store"),
        "{text}"
    );
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn extract_keeps_every_column_of_a_table_with_a_full_width_row() {
    let (_browser, page) = open("/wrapped").await;
    let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap();
    let table = extracted
        .groups
        .iter()
        .find(|group| group.kind == "table")
        .unwrap();
    assert_eq!(table.columns, ["Name", "Note"]);
    assert_eq!(table.rows[0], ["Alpha", "first"]);
    assert_eq!(table.rows[2], ["Beta", "second"]);
    let list = extracted
        .groups
        .iter()
        .find(|group| group.kind == "list")
        .unwrap();
    assert_eq!(
        list.rows.concat(),
        ["alpha item", "beta item", "gamma item"]
    );
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn extract_reads_the_records_a_page_embeds_and_shows() {
    let (_browser, page) = open("/state").await;
    let schema = serde_json::json!({"type": "array", "items": {"type": "object", "properties": {"title": {"type": "string"}, "price": {"type": "number"}, "in_stock": {"type": "boolean"}, "url": {"type": "string"}}}});
    let extracted = eoka_server::extract::extract(
        &page,
        serde_json::from_value(serde_json::json!({ "schema": schema })).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(extracted.groups.len(), 1, "{:?}", extracted.groups);
    let deals = &extracted.groups[0];
    assert_eq!(deals.kind, "state");
    assert_eq!(deals.name, "Deals");
    assert_eq!(deals.selector, "body > main > ul.deals");
    assert_eq!(deals.count, 4);
    assert_eq!(deals.rows[3][0], "Camp stove");
    let data = extracted.data.unwrap();
    assert_eq!(
        data[1],
        serde_json::json!({"title": "Rain jacket", "price": 80.0, "in_stock": false, "url": "/d/2"})
    );
    assert_eq!(data[3]["title"], "Camp stove");
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_schema_names_the_item_by_its_only_heading() {
    let (_browser, page) = open("/product").await;
    let schema = serde_json::json!({"type": "object", "properties": {"name": {"type": "string"}, "price": {"type": "number"}}});
    let extracted = eoka_server::extract::extract(
        &page,
        serde_json::from_value(serde_json::json!({ "schema": schema })).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        extracted.data,
        Some(serde_json::json!({"name": "Arc lamp", "price": 51.77}))
    );
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_selector_that_is_not_css_is_invalid_input() {
    let (_browser, page) = open("/wrapped").await;
    let read = eoka_server::extract::read(
        &page,
        ReadArgs {
            selector: Some("p[".into()),
            ..ReadArgs::default()
        },
    )
    .await
    .err()
    .unwrap();
    let extract = eoka_server::extract::extract(
        &page,
        serde_json::from_value(serde_json::json!({"selector": "p["})).unwrap(),
    )
    .await
    .err()
    .unwrap();
    for error in [read, extract] {
        let detail = error.data.and_then(|data| data.detail).unwrap();
        assert_eq!(detail.code, "invalid_input");
        assert_eq!(detail.message, "p[ is not a valid CSS selector");
    }
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn read_keeps_backticks_inside_code() {
    let (_browser, page) = open("/code").await;
    let text = eoka_server::extract::read(
        &page,
        ReadArgs {
            full: true,
            ..ReadArgs::default()
        },
    )
    .await
    .unwrap()
    .text;
    position(&text, "as in `` `print(1)` `` or ```a``b```, and");
    position(
        &text,
        "````md\nFence a block like this:\n```py\nprint(1)\n```\n````",
    );
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn extract_groups_cached_entities_by_type_in_page_order() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval(ENTITIES).discard().await.unwrap();
    let groups = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap()
        .groups;
    let names = |kind: &str| -> Vec<String> {
        let name = format!("__APOLLO_STATE__.{kind}:*");
        groups
            .iter()
            .filter(|group| group.name == name)
            .flat_map(|group| group.rows.iter().map(|row| row[0].clone()))
            .collect()
    };
    let expected =
        |label: &str| -> Vec<String> { (0..6).map(|i| format!("{label} {i}")).collect() };
    assert_eq!(names("Lamp"), expected("Solar lamp"));
    assert_eq!(names("Shop"), expected("Corner shop"));
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn extract_reads_records_after_a_script_of_unclosed_braces() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let unclosed = "const unclosed = document.createElement('script'); unclosed.textContent = Array.from({length: 40000}, (_, i) => `var a${i} = { x: 1;\\n`).join(''); document.body.prepend(unclosed);";
    page.eval(&format!("{ENTITIES}{unclosed}"))
        .discard()
        .await
        .unwrap();
    let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap();
    assert!(
        extracted
            .groups
            .iter()
            .any(|group| group.name == "__APOLLO_STATE__.Lamp:*"),
        "{:?}",
        extracted.groups
    );
}

const SHOP: &str = r"
const towns = ['Oslo', 'Lima', 'Rome'];
const records = Array.from({ length: 90 }, (_, i) => ({ id: i + 1, title: `Lamp ${i + 1}`, price: `$${i + 11}.00`, town: towns[i % 3] }));
const draw = (shown) => { document.querySelector('.grid').innerHTML = shown.map((item) => `<div class=card><h3>${item.title}</h3><span class=price>${item.price}</span> <span class=town>${item.town}</span></div>`).join(''); };
document.body.innerHTML = '<main><h1>Lamps</h1><div class=grid></div></main>';
const data = document.createElement('script');
data.id = '__NEXT_DATA__';
data.type = 'application/json';
data.textContent = JSON.stringify({ props: { pageProps: { items: records } } });
document.body.append(data);
window.shop = {
    first: () => draw(records.slice(0, 20)),
    filter: () => draw(records.filter((item) => item.town === 'Oslo')),
    search: () => draw(records.filter((item) => item.title === 'Lamp 4' || item.title === 'Lamp 8')),
    sort: () => draw([...records].reverse()),
    more: () => draw([...records, { title: 'Lamp 91', price: '$101.00', town: 'Oslo' }]),
    sale: () => draw(records.map((item) => ({ ...item, price: '$1.23' }))),
};";

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn embedded_records_give_way_once_the_page_shows_something_else() {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    page.eval(SHOP).discard().await.unwrap();
    let price = serde_json::json!({"type": "array", "items": {"type": "object", "properties": {"title": {"type": "string"}, "price": {"type": "number"}}}});
    for (step, kind, count, first, cost) in [
        ("first", "state", 90, "Lamp 1", 11.0),
        ("filter", "list", 30, "Lamp 1", 11.0),
        ("search", "state", 2, "Lamp 4", 14.0),
        ("sort", "list", 90, "Lamp 90", 100.0),
        ("more", "list", 91, "Lamp 1", 11.0),
    ] {
        page.eval(&format!("shop.{step}()"))
            .discard()
            .await
            .unwrap();
        let extracted = eoka_server::extract::extract(
            &page,
            serde_json::from_value(serde_json::json!({ "schema": price })).unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(extracted.groups.len(), 1, "{step}: {:?}", extracted.groups);
        let list = &extracted.groups[0];
        assert_eq!((list.kind.as_str(), list.count), (kind, count), "{step}");
        assert_eq!(list.rows[0][0], first, "{step}");
        assert_eq!(
            extracted.data.unwrap()[0],
            serde_json::json!({"title": first, "price": cost}),
            "{step}"
        );
    }
    page.eval("shop.sale()").discard().await.unwrap();
    let sale = eoka_server::extract::extract(
        &page,
        serde_json::from_value(serde_json::json!({ "schema": price })).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(sale.groups[0].kind, "list");
    let data = sale.data.unwrap();
    assert_eq!(data[0]["title"], "Lamp 1");
    assert!(data[0].get("price").is_none_or(|price| *price != 11.0));
}

async fn shown_page(html: &str) -> (Browser, Page) {
    let browser = Browser::launch().await.unwrap();
    let page = browser.new_blank_page().await.unwrap();
    let html = serde_json::to_string(html).unwrap();
    page.eval(&format!("document.body.innerHTML = {html}"))
        .discard()
        .await
        .unwrap();
    (browser, page)
}

fn standings(group: &str, extra: &str) -> String {
    let rows: String = (1..=3)
        .map(|n| {
            format!(
                "<tr><td>Team {group}{n}{extra}</td><td>{n}</td><td>{}</td></tr>",
                n * 3
            )
        })
        .collect();
    format!("<h2>Group {group}</h2><table class=\"group {group}\"><thead><tr><th>Team</th><th>Won</th><th>Points</th></tr></thead><tbody>{rows}</tbody></table>")
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn tables_side_by_side_stay_tables() {
    let sections: String = ["A", "B", "C", "D"]
        .iter()
        .map(|group| format!("<section>{}</section>", standings(group, "")))
        .collect();
    let siblings: String = ["A", "B", "C", "D"]
        .iter()
        .map(|group| {
            standings(group, "")
                .replace("<thead>", "")
                .replace("</thead>", "")
        })
        .collect();
    for html in [sections, siblings] {
        let (_browser, page) = shown_page(&html).await;
        let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
            .await
            .unwrap();
        assert_eq!(extracted.groups.len(), 4, "{:?}", extracted.groups);
        assert_eq!(extracted.groups[1].name, "Group B");
        assert_eq!(extracted.groups[1].columns, ["Team", "Won", "Points"]);
        assert_eq!(extracted.groups[1].rows[2], ["Team B3", "3", "9"]);
    }
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_field_of_few_cards_or_of_equal_numbers_is_kept() {
    let cards: String = (0..10)
        .map(|n| {
            let badge = if n % 5 == 0 { "<b class=badge>Sold out</b>" } else { "" };
            let was = if n == 5 { "<s class=was>$80</s>" } else { "" };
            format!("<li class=card><h3>Lamp {n}</h3><span class=price>$5</span>{badge}{was}<button>Buy</button></li>")
        })
        .collect();
    let (_browser, page) = shown_page(&format!("<ul>{cards}</ul>")).await;
    let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap();
    let list = &extracted.groups[0];
    assert_eq!(list.columns, ["title", "price", "other"]);
    assert_eq!(list.rows[0], ["Lamp 0", "$5", "Sold out"]);
    assert_eq!(list.rows[1], ["Lamp 1", "$5", ""]);
    assert_eq!(list.rows[5], ["Lamp 5", "$5", "Sold out | $80"]);
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn a_list_stays_when_its_tables_do_not_tell_all_of_it() {
    let cards: String = (0..4)
        .map(|n| format!("<div class=card><h3>Lamp {n}</h3><b class=price>${n}5</b><table><thead><tr><th>Part</th><th>Size</th></tr></thead><tbody><tr><td>Foot {n}</td><td>{n}</td></tr><tr><td>Shade {n}</td><td>1{n}</td></tr></tbody></table></div>"))
        .collect();
    let days: String = (0..12)
        .map(|n| format!("<section>{}</section>", standings(&format!("D{n}"), "")))
        .collect();
    for (html, wanted) in [(cards, "$35"), (days, "Team D112")] {
        let (_browser, page) = shown_page(&html).await;
        let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
            .await
            .unwrap();
        let rows = extracted.groups.iter().flat_map(|group| &group.rows);
        assert!(
            rows.flatten().any(|cell| cell.contains(wanted)),
            "{wanted}: {:?}",
            extracted.groups
        );
    }
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn rare_long_texts_do_not_swell_a_list() {
    let long = "A paragraph that only one of the stories has, and that goes on. ".repeat(4);
    let stories: String = (0..10)
        .map(|n| {
            let extra: String = (0..n % 7)
                .map(|p| format!("<p class=\"part{p}{n}\">{long}</p>"))
                .collect();
            let badge = if n == 3 { "<b class=badge>New</b>" } else { "" };
            format!(
                "<article class=story><h3>Story {n}</h3>{badge}<p>Lead {n}</p>{extra}</article>"
            )
        })
        .collect();
    let (_browser, page) = shown_page(&stories).await;
    let extracted = eoka_server::extract::extract(&page, ExtractArgs::default())
        .await
        .unwrap();
    let list = &extracted.groups[0];
    let other = list
        .columns
        .iter()
        .position(|name| name == "other")
        .unwrap();
    assert_eq!(list.rows[3][other], "New");
    assert!(list.rows.iter().all(|row| row[other].len() <= 220));
}

#[tokio::test]
#[ignore = "requires Chrome; read and extract regression"]
async fn read_keeps_whole_tables_with_long_cells_and_links_on_their_own_line() {
    let extra = " from the northern harbour town";
    let (_browser, page) = shown_page(&format!(
        "<h1>Cup</h1>{}{}",
        standings("A", extra),
        standings("B", extra)
    ))
    .await;
    let read = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap();
    let mut lines = read.text.lines();
    for part in [
        "## Group A",
        "| Team | Won | Points |",
        "| Team A3 from the northern harbour town | 3 | 9 |",
        "## Group B",
        "| Team | Won | Points |",
        "| Team B1 from the northern harbour town | 1 | 3 |",
    ] {
        assert!(lines.any(|line| line == part), "{part:?} in {}", read.text);
    }
    let paragraph = "<p>The council looked at the plan for the bridge, which opens in spring, and asked for numbers on noise, cost and traffic.</p>".repeat(4);
    let (_browser, page) = shown_page(&format!(
        "<article>{paragraph}<div><a href=/report.pdf>Download the report</a></div>{paragraph}</article>"
    ))
    .await;
    let read = eoka_server::extract::read(&page, ReadArgs::default())
        .await
        .unwrap();
    position(&read.text, "Download the report");
}
