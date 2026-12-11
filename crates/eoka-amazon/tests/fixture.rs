#![expect(clippy::unwrap_used, reason = "tests fail loudly")]

use eoka_amazon::Amazon;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Shop {
    orders: Vec<(String, String, String)>,
    price_rise: bool,
    page_loads: usize,
}

const CABLE: &str = "B0TESTCAB1";
const TURBO: &str = "B0TURBOCHG";
const SIZED: &str = "B0OPTIONS1";

fn layout(signed_in: bool, title: &str, body: &str) -> String {
    let greeting = if signed_in {
        "Hello, Ada"
    } else {
        "Hello, sign in"
    };
    format!(
        "<!doctype html><html><head><title>{title}</title></head><body>\
         <a id=\"nav-link-accountList\" href=\"/gp/css/order-history\"><span id=\"nav-link-accountList-nav-line-1\">{greeting}</span></a>\
         {body}</body></html>"
    )
}

fn result(asin: &str, title: &str, price: &str, sponsored: bool) -> String {
    let prefix = if sponsored { "Sponsored Ad - " } else { "" };
    let label = if sponsored {
        "<span class=\"puis-sponsored-label-text\">Sponsored</span>"
    } else {
        ""
    };
    format!(
        "<div data-component-type=\"s-search-result\" data-asin=\"{asin}\">{label}\
         <h2 aria-label=\"{prefix}{title}\"><span>{title}</span></h2>\
         <span class=\"a-price\"><span class=\"a-offscreen\">{price}</span></span>\
         <i class=\"a-icon-star\"><span class=\"a-icon-alt\">4.6 out of 5 stars</span></i>\
         <i class=\"a-icon-prime\"></i></div>"
    )
}

fn product(asin: &str, title: &str, price: &str) -> String {
    let buy = match asin {
        CABLE => format!(
            "<form action=\"/gp/buy/spc/handlers/display.html\"><input type=\"hidden\" name=\"asin\" value=\"{asin}\">\
             <input id=\"buy-now-button\" type=\"submit\" value=\"Buy Now\"></form>"
        ),
        TURBO => format!(
            "<button id=\"buy-now-button\" onclick=\"setTimeout(() => {{ const f = document.createElement('iframe'); \
             f.id = 'turbo-checkout-iframe'; f.src = '/checkout/turbo?asin={asin}'; document.body.append(f); }}, 300)\">Buy Now</button>"
        ),
        _ => String::new(),
    };
    let availability = if asin == SIZED {
        "Select a size to see availability"
    } else {
        "In Stock"
    };
    format!(
        "<span id=\"productTitle\">{title}</span><div id=\"corePrice_feature_div\"><span class=\"a-offscreen\">{price}</span></div>\
         <div id=\"availability\">{availability}</div>{buy}"
    )
}

fn respond(
    shop: &Mutex<Shop>,
    method: &str,
    target: &str,
    signed_in: bool,
) -> (String, Vec<String>, String) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let param = |name: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
            .unwrap_or("")
            .to_owned()
    };
    let redirect = |to: &str| {
        (
            "302 Found".to_owned(),
            vec![format!("Location: {to}")],
            String::new(),
        )
    };
    let ok =
        |title: &str, body: String| ("200 OK".to_owned(), vec![], layout(signed_in, title, &body));
    let needs_sign_in = path.starts_with("/gp/");
    if needs_sign_in && !signed_in {
        return redirect("/ap/signin");
    }
    match (method, path) {
        ("POST", "/ap/signin") => (
            "302 Found".to_owned(),
            vec![
                "Set-Cookie: session-token=fixture; Max-Age=31536000; Path=/".to_owned(),
                "Location: /gp/css/order-history".to_owned(),
            ],
            String::new(),
        ),
        (_, "/ap/signin") => ok(
            "Amazon Sign-In",
            "<form method=\"post\" action=\"/ap/signin\"><input id=\"ap_email\" name=\"email\">\
             <input id=\"ap_password\" name=\"password\" type=\"password\"><input id=\"signInSubmit\" type=\"submit\"></form>"
                .to_owned(),
        ),
        (_, "/s") => ok(
            "Amazon.com : usb c cable",
            [
                result("B0SPONSOR1", "Sponsored Cable", "$19.99", true),
                result(CABLE, "USB-C Cable 6ft", "$12.99", true),
                result(CABLE, "USB-C Cable 6ft", "$12.99", false),
                result(TURBO, "USB-C Cable 3ft", "$5.00", false),
            ]
            .concat(),
        ),
        (_, "/dp/B0TESTCAB1") => ok("USB-C Cable 6ft", product(CABLE, "USB-C Cable 6ft", "$12.99")),
        (_, "/dp/B0TURBOCHG") => ok("USB-C Cable 3ft", product(TURBO, "USB-C Cable 3ft", "$5.00")),
        (_, "/dp/B0OPTIONS1") => ok("T-shirt", product(SIZED, "T-shirt", "$9.00")),
        (_, "/gp/buy/spc/handlers/display.html") => {
            let total = "$13.85";
            ok(
                "Place Your Order - Amazon Checkout",
                format!(
                    "<div>Delivering to Ada Lovelace, 1 Test St</div><div>Paying with Visa ending in 0000</div>\
                     <div>Arriving Friday</div><div>Items: $12.99</div><div>Order total: <span id=\"total\">{total}</span></div>\
                     <script>setInterval(async () => {{ total.textContent = await (await fetch('/checkout/total')).text(); }}, 100)</script>\
                     <form action=\"/gp/buy/thankyou/handlers/display.html\"><input type=\"hidden\" name=\"asin\" value=\"{}\">\
                     <input type=\"hidden\" name=\"total\" value=\"{total}\"><input name=\"placeYourOrder1\" type=\"submit\" value=\"Place your order\"></form>",
                    param("asin")
                ),
            )
        }
        (_, "/checkout/total") => {
            let total = if shop.lock().unwrap().price_rise { "$14.85" } else { "$13.85" };
            ("200 OK".to_owned(), vec![], total.to_owned())
        }
        (_, "/checkout/turbo") => ok(
            "Turbo checkout",
            format!(
                "<div>Deliver to Ada</div><div>Total $5.43</div><button id=\"turbo-checkout-pyo-button\" \
                 onclick=\"top.location = '/gp/buy/thankyou/handlers/display.html?asin={}&total=$5.43'\">Place your order</button>",
                param("asin")
            ),
        ),
        (_, "/gp/buy/thankyou/handlers/display.html") => {
            let mut shop = shop.lock().unwrap();
            let id = format!("111-{:07}-{:07}", shop.orders.len() + 1, 4242);
            shop.orders.push((id.clone(), param("asin"), param("total").replace("%24", "$")));
            ok("Thank you", format!("<h1>Order placed, thank you!</h1><div>Order # {id}</div>"))
        }
        (_, "/gp/css/order-history") => {
            let cards: String = shop
                .lock()
                .unwrap()
                .orders
                .iter()
                .rev()
                .map(|(id, asin, total)| {
                    format!(
                        "<div class=\"order-card\"><div>Order placed December 10, 2026</div><div>Total {total}</div>\
                         <div>Order # {id}</div><div class=\"delivery-box__primary-text\">Arriving Friday</div>\
                         <a class=\"yohtmlc-product-title\" href=\"/dp/{asin}\">Item {asin}</a></div>"
                    )
                })
                .collect();
            ok("Your Orders", cards)
        }
        _ => ("404 Not Found".to_owned(), vec![], "not found".to_owned()),
    }
}

fn handle(shop: &Mutex<Shop>, stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request_line = String::new();
    reader.read_line(&mut request_line).unwrap();
    let mut signed_in = false;
    let mut navigation = false;
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        signed_in |= lower.starts_with("cookie:") && lower.contains("session-token=fixture");
        navigation |= lower.starts_with("sec-fetch-mode: navigate");
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let mut parts = request_line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("GET"), parts.next().unwrap_or("/"));
    if navigation {
        shop.lock().unwrap().page_loads += 1;
    }
    let (status, headers, body) = respond(shop, method, target, signed_in);
    let mut response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n"
    );
    for header in headers {
        response.push_str(&header);
        response.push_str("\r\n");
    }
    response.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    let _ = (&stream).write_all(response.as_bytes());
}

fn serve() -> (String, Arc<Mutex<Shop>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let shop = Arc::new(Mutex::new(Shop::default()));
    let served = Arc::clone(&shop);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let shop = Arc::clone(&served);
            std::thread::spawn(move || handle(&shop, stream));
        }
    });
    (base, shop)
}

async fn sign_in_as_the_user_would(base: &str, profile: &std::path::Path) {
    let profile = profile.to_string_lossy().into_owned();
    let browser = eoka::Browser::launch_with(|config| config.user_data_dir = Some(profile))
        .await
        .unwrap();
    let page = browser
        .new_page(&format!("{base}/ap/signin"))
        .await
        .unwrap();
    page.fill("#ap_email", "ada@example.com").await.unwrap();
    page.fill("#ap_password", "hunter2").await.unwrap();
    page.click("#signInSubmit").await.unwrap();
    for _ in 0..100 {
        if page.url().await.unwrap().contains("order-history") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    browser.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome; search, sign-in persistence and the confirm-then-place order flow on a local fixture"]
async fn search_and_order_on_a_fixture_shop() {
    let (base, shop) = serve();
    let profile = tempfile::tempdir().unwrap();

    let signed_out = Amazon::new(&base, profile.path().to_owned(), true);
    let results = signed_out.search("usb c cable").await.unwrap();
    assert_eq!(results.len(), 3);
    assert!(results[0].sponsored && !results[1].sponsored && results[1].prime);
    assert_eq!(results[0].title.as_deref(), Some("Sponsored Cable"));
    assert_eq!(results[1].asin, CABLE);
    assert_eq!(results[1].price.as_deref(), Some("$12.99"));
    let loads = shop.lock().unwrap().page_loads;
    assert_eq!(signed_out.search("usb c cable").await.unwrap().len(), 3);
    assert_eq!(
        shop.lock().unwrap().page_loads,
        loads,
        "a second search fetches without loading a page"
    );
    let refused = signed_out
        .prepare_order(CABLE)
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("amazon_sign_in"), "{refused}");
    signed_out.close().await;

    sign_in_as_the_user_would(&base, profile.path()).await;

    let amazon = Amazon::new(&base, profile.path().to_owned(), true);
    let refused = amazon.prepare_order(SIZED).await.unwrap_err().to_string();
    assert!(refused.contains("Select a size"), "{refused}");
    assert!(amazon.prepare_order("not an asin").await.is_err());
    let refused = amazon
        .place_order(CABLE, "$13.85")
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("No order is prepared"), "{refused}");

    let prepared = amazon.prepare_order(CABLE).await.unwrap();
    assert_eq!(prepared.total, "$13.85");
    assert_eq!(prepared.price.as_deref(), Some("$12.99"));
    assert!(prepared.checkout.contains("Visa ending in 0000"));
    let refused = amazon
        .place_order(CABLE, "$12.99")
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("does not match"), "{refused}");
    shop.lock().unwrap().price_rise = true;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let refused = amazon
        .place_order(CABLE, "$13.85")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("changed from $13.85 to $14.85"),
        "{refused}"
    );
    shop.lock().unwrap().price_rise = false;
    assert!(shop.lock().unwrap().orders.is_empty());

    let prepared = amazon.prepare_order(CABLE).await.unwrap();
    let placed = amazon.place_order(CABLE, &prepared.total).await.unwrap();
    assert_eq!(placed.order.as_deref(), Some("111-0000001-0004242"));
    let refused = amazon
        .place_order(CABLE, &prepared.total)
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("No order is prepared"), "{refused}");

    let prepared = amazon.prepare_order(TURBO).await.unwrap();
    assert_eq!(prepared.total, "$5.43");
    amazon.place_order(TURBO, "$5.43").await.unwrap();

    let loads = shop.lock().unwrap().page_loads;
    let orders = amazon.orders().await.unwrap();
    assert_eq!(
        shop.lock().unwrap().page_loads,
        loads,
        "order history is fetched without loading a page"
    );
    assert_eq!(orders.len(), 2);
    assert_eq!(orders[1].id.as_deref(), Some("111-0000001-0004242"));
    assert_eq!(orders[1].total.as_deref(), Some("$13.85"));
    assert_eq!(orders[0].status.as_deref(), Some("Arriving Friday"));
    assert_eq!(orders[0].items, ["Item B0TURBOCHG"]);
    assert_eq!(shop.lock().unwrap().orders.len(), 2);
    amazon.close().await;
}

#[tokio::test]
#[ignore = "requires Chrome and a display; amazon_sign_in waits in a visible window until the user signs in"]
async fn sign_in_waits_for_the_user_and_keeps_the_login() {
    let (base, _shop) = serve();
    let profile = tempfile::tempdir().unwrap();
    let amazon = Arc::new(Amazon::new(&base, profile.path().to_owned(), true));
    let waiting = tokio::spawn({
        let amazon = Arc::clone(&amazon);
        async move { amazon.sign_in().await }
    });
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!waiting.is_finished());

    let user_data_dir = profile.path().to_string_lossy().into_owned();
    let user = eoka::Browser::launch_with(|config| {
        config.user_data_dir = Some(user_data_dir);
        config.sandbox = false;
        config.headless = false;
    })
    .await
    .unwrap();
    let tab = user
        .tabs()
        .await
        .unwrap()
        .into_iter()
        .find(|tab| tab.url.contains("/ap/signin"))
        .unwrap();
    let page = user.attach_page(&tab.id).await.unwrap();
    page.fill("#ap_email", "ada@example.com").await.unwrap();
    page.fill("#ap_password", "hunter2").await.unwrap();
    page.click("#signInSubmit").await.unwrap();
    user.disconnect().await.unwrap();

    let message = waiting.await.unwrap().unwrap();
    assert!(message.starts_with("Signed in"), "{message}");
    assert!(amazon.orders().await.unwrap().is_empty());
    amazon.close().await;
}
