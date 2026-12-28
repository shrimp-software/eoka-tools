#![expect(clippy::unwrap_used, reason = "tests fail loudly")]

use std::sync::{Arc, Mutex};

use eoka_server::eoka::{Browser, Mode, Page, SessionCookie};
use eoka_server::saved_state::replace_covered_cookies;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

const URL: &str = "https://app.test/";
const REPLACED_TOGETHER: [&str; 4] = [
    "Target.getTargetInfo",
    "Storage.getCookies",
    "Network.setCookies",
    "Storage.getCookies",
];

type Commands = Arc<Mutex<Vec<String>>>;

async fn relay(upstream: String, commands: Commands) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let client = tokio_tungstenite::accept_async(socket).await.unwrap();
        let (chrome, _) = tokio_tungstenite::connect_async(upstream).await.unwrap();
        let (mut to_client, mut from_client) = client.split();
        let (mut to_chrome, mut from_chrome) = chrome.split();
        tokio::spawn(async move {
            while let Some(Ok(message)) = from_client.next().await {
                if let Message::Text(text) = &message {
                    let command: Value = serde_json::from_str(text).unwrap();
                    commands
                        .lock()
                        .unwrap()
                        .push(command["method"].as_str().unwrap().to_owned());
                }
                if to_chrome.send(message).await.is_err() {
                    break;
                }
            }
        });
        while let Some(Ok(message)) = from_chrome.next().await {
            if to_client.send(message).await.is_err() {
                break;
            }
        }
    });
    format!("ws://{address}")
}

struct Remote {
    chrome: Browser,
    page: Page,
    commands: Commands,
}

impl Remote {
    async fn start() -> Self {
        let chrome = Browser::launch_with(|config| config.mode = Mode::Plain)
            .await
            .unwrap();
        let commands = Commands::default();
        let relay = relay(chrome.endpoint().unwrap().to_owned(), commands.clone()).await;
        let browser = Browser::connect(relay).await.unwrap();
        let page = browser.new_blank_page().await.unwrap();
        Self {
            chrome,
            page,
            commands,
        }
    }

    async fn set(&self, cookies: &[Value]) {
        self.page
            .session()
            .send::<_, Value>("Network.setCookies", &json!({"cookies": cookies}))
            .await
            .unwrap();
    }

    async fn jar(&self) -> Vec<Value> {
        let jar: Value = self
            .page
            .session()
            .send("Storage.getCookies", &json!({}))
            .await
            .unwrap();
        jar["cookies"].as_array().unwrap().clone()
    }

    async fn load(&self, url: &str, saved: Vec<SessionCookie>) -> Vec<String> {
        self.commands.lock().unwrap().clear();
        replace_covered_cookies(&self.page, url, saved)
            .await
            .unwrap();
        std::mem::take(&mut *self.commands.lock().unwrap())
    }
}

fn names(jar: &[Value]) -> Vec<&str> {
    let mut names: Vec<_> = jar.iter().map(|c| c["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    names
}

fn cookie(name: &str, overrides: Value) -> Value {
    let mut cookie = json!({"name": name, "value": "old", "domain": "app.test", "path": "/"});
    cookie
        .as_object_mut()
        .unwrap()
        .extend(overrides.as_object().unwrap().clone());
    cookie
}

fn unusual_cookies() -> Vec<Value> {
    let partition = |site: &str, ancestor: bool| json!({"topLevelSite": site, "hasCrossSiteAncestor": ancestor});
    vec![
        cookie("host_only", json!({})),
        cookie("same_name", json!({})),
        cookie("same_name", json!({"domain": ".app.test"})),
        cookie("same_name", json!({"domain": "www.app.test"})),
        cookie("same_name", json!({"path": "/deep/er"})),
        cookie("lasting", json!({"expires": 4_000_000_000_u64})),
        cookie("script_hidden", json!({"httpOnly": true})),
        cookie("strict", json!({"sameSite": "Strict"})),
        cookie("cross_site", json!({"sameSite": "None", "secure": true})),
        cookie(
            "secure_parent",
            json!({"domain": ".app.test", "secure": true}),
        ),
        cookie("__Host-id", json!({"secure": true})),
        cookie(
            "__Secure-id",
            json!({"domain": ".app.test", "secure": true}),
        ),
        cookie("__Http-id", json!({"secure": true, "httpOnly": true})),
        cookie("__Host-Http-id", json!({"secure": true, "httpOnly": true})),
        cookie(
            "chips",
            json!({"secure": true, "sameSite": "None", "partitionKey": partition("https://top.test", true)}),
        ),
        cookie(
            "chips",
            json!({"secure": true, "sameSite": "None", "partitionKey": partition("https://app.test", false)}),
        ),
        cookie(
            "__Host-chips",
            json!({"secure": true, "sameSite": "None", "partitionKey": partition("https://top.test", true)}),
        ),
        cookie("", json!({"value": "nameless"})),
        cookie("empty", json!({"value": ""})),
        cookie("näme日", json!({"value": "wert é"})),
        cookie("odd ()<>@[]", json!({"value": "\"a b, c\"=="})),
        cookie(
            "other_port",
            json!({"sourceScheme": "NonSecure", "sourcePort": 8080}),
        ),
    ]
}

fn seeded() -> Vec<Value> {
    unusual_cookies()
        .into_iter()
        .chain((0..100).map(|i| cookie(&format!("many{i}"), json!({}))))
        .chain([cookie("unrelated", json!({"domain": "other.test"}))])
        .collect()
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn covered_cookies_of_every_kind_are_cleared_in_a_fixed_number_of_commands() {
    let remote = Remote::start().await;
    let seeded = seeded();
    remote.set(&seeded).await;
    assert_eq!(remote.jar().await.len(), seeded.len());

    let commands = remote.load(URL, Vec::new()).await;

    assert_eq!(names(&remote.jar().await), ["unrelated"]);
    assert_eq!(commands, REPLACED_TOGETHER);
    remote.chrome.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn reloading_every_kind_of_cookie_restores_it_in_a_fixed_number_of_commands() {
    let remote = Remote::start().await;
    remote.set(&seeded()).await;
    let saved = remote.page.all_cookies().await.unwrap();
    let before = remote.jar().await;
    remote
        .set(&[
            cookie("host_only", json!({"value": "newer"})),
            cookie("stale", json!({"domain": "www.app.test"})),
        ])
        .await;

    let commands = remote.load(URL, saved).await;

    let identities = |jar: &[Value]| {
        let mut kept: Vec<_> = jar
            .iter()
            .map(|c| {
                [
                    "name",
                    "value",
                    "domain",
                    "path",
                    "expires",
                    "httpOnly",
                    "secure",
                    "sameSite",
                    "partitionKey",
                ]
                .map(|field| c[field].to_string())
            })
            .collect();
        kept.sort_unstable();
        kept
    };
    assert_eq!(identities(&remote.jar().await), identities(&before));
    assert_eq!(commands, REPLACED_TOGETHER);
    remote.chrome.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_cookie_chrome_will_not_expire_is_deleted_singly() {
    let remote = Remote::start().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = [0; 4096];
            let length = socket.read(&mut request).await.unwrap_or(0);
            if !request[..length].starts_with(b"GET / ") {
                let _ = socket
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
                continue;
            }
            let _ = socket
                .write_all("HTTP/1.1 200 OK\r\nSet-Cookie: raw_path=1; Path=/café\r\nSet-Cookie: a=1\r\nSet-Cookie: b=1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".as_bytes())
                .await;
        }
    });
    let url = format!("http://{address}/");
    remote.page.goto(&url).await.unwrap();
    assert_eq!(names(&remote.jar().await), ["a", "b", "raw_path"]);

    let commands = remote
        .load(&url, vec![SessionCookie::new("b", "saved", "127.0.0.1")])
        .await;

    let jar = remote.jar().await;
    assert_eq!(names(&jar), ["b"]);
    assert_eq!(jar[0]["value"], "saved");
    let deletes = commands
        .iter()
        .filter(|method| *method == "Network.deleteCookies")
        .count();
    assert_eq!(deletes, 1);
    remote.chrome.close().await.unwrap();
}

#[tokio::test]
#[ignore = "requires Chrome"]
async fn a_saved_cookie_chrome_refuses_still_clears_the_old_ones() {
    let remote = Remote::start().await;
    remote
        .set(&[
            cookie("a", json!({})),
            cookie("b", json!({})),
            cookie("unrelated", json!({"domain": "other.test"})),
        ])
        .await;

    let refused = replace_covered_cookies(
        &remote.page,
        URL,
        vec![SessionCookie::new("__Host-insecure", "saved", "app.test")],
    )
    .await;

    assert!(refused.is_err());
    assert_eq!(names(&remote.jar().await), ["unrelated"]);
    remote.chrome.close().await.unwrap();
}
