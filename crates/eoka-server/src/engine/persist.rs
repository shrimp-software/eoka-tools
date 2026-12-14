use std::collections::HashMap;

use crate::saved_state::StorageRestoreReport;
use eoka::Page;
use serde::{Deserialize, Serialize};

use crate::tabs::Tab;

#[derive(Debug, Serialize, Deserialize)]
pub struct SavedState {
    pub url: String,
    pub cookies: Vec<SavedCookie>,
    pub local_storage: HashMap<String, String>,
    pub session_storage: HashMap<String, String>,
    pub user_agent: String,
    #[serde(default)]
    pub saved_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SavedCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: f64,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_key: Option<eoka::CookiePartitionKey>,
}

impl From<eoka::SessionCookie> for SavedCookie {
    fn from(c: eoka::SessionCookie) -> Self {
        Self {
            name: c.name,
            value: c.value,
            domain: c.domain,
            path: c.path,
            expires: c.expires.unwrap_or(0.0),
            http_only: c.http_only,
            secure: c.secure,
            same_site: c.same_site,
            partition_key: c.partition_key,
        }
    }
}

impl SavedCookie {
    fn to_session_cookie(&self) -> eoka::SessionCookie {
        {
            let mut built = eoka::SessionCookie::default();
            built.name = self.name.clone();
            built.value = self.value.clone();
            built.domain = self.domain.clone();
            built.path = self.path.clone();
            built.secure = self.secure;
            built.http_only = self.http_only;
            built.same_site = self.same_site.clone();
            built.expires = if self.expires > 0.0 {
                Some(self.expires)
            } else {
                None
            };
            built.partition_key = self.partition_key.clone();
            built
        }
    }
}

pub async fn capture_state(page: &Page) -> eoka::Result<SavedState> {
    let cookies: Vec<SavedCookie> = page
        .all_cookies()
        .await?
        .into_iter()
        .map(SavedCookie::from)
        .collect();

    const LOCAL_STORAGE: &str = "(() => { try { return Object.fromEntries(Object.entries(localStorage)) } catch(e) { return {} } })()";
    const SESSION_STORAGE: &str = "(() => { try { return Object.fromEntries(Object.entries(sessionStorage)) } catch(e) { return {} } })()";

    let local_storage: HashMap<String, String> = page.eval(LOCAL_STORAGE).no_await().await?;

    let session_storage: HashMap<String, String> = page.eval(SESSION_STORAGE).no_await().await?;

    let url: String = page.eval("location.href").no_await().await?;

    let user_agent: String = page.eval("navigator.userAgent").no_await().await?;

    let saved_at = {
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        format!("{}", d.as_secs())
    };

    Ok(SavedState {
        url,
        cookies,
        local_storage,
        session_storage,
        user_agent,
        saved_at,
    })
}

pub async fn restore_state(page: &Page, state: &SavedState) -> eoka::Result<StorageRestoreReport> {
    restore_cookies(page, state).await?;
    crate::saved_state::restore_storage(
        page,
        &state.url,
        &state.local_storage,
        &state.session_storage,
    )
    .await
}

pub async fn restore_cookies(page: &Page, state: &SavedState) -> eoka::Result<()> {
    crate::saved_state::clear_covered_cookies(
        page,
        &state.url,
        state.cookies.iter().map(|c| c.domain.as_str()),
    )
    .await?;
    let set_cookies: Vec<eoka::SessionCookie> = state
        .cookies
        .iter()
        .map(SavedCookie::to_session_cookie)
        .collect();
    if !set_cookies.is_empty() {
        page.set_cookies(set_cookies).await?;
    }
    Ok(())
}

pub async fn clone_state_from_source(source: &str) -> Result<SavedState, super::ServerError> {
    use super::Coded;
    use eoka_protocol::launch_spec::resolve_cdp_spec;
    use eoka_protocol::DetailCode;

    let ws_url = resolve_cdp_spec(source).coded(DetailCode::InvalidInput)?;
    let browser = eoka::Browser::connect(&ws_url).await?;

    let tabs = browser.tabs().await?;
    let target = tabs
        .iter()
        .find(|t| !t.url.starts_with("devtools://") && !t.url.starts_with("chrome-extension://"))
        .ok_or_else(|| {
            super::ServerError::coded(
                DetailCode::NoActiveTab,
                "No user-page tab found in the running Chrome",
            )
        })?;

    let page = browser.attach_page(&target.id).await?;

    let state = capture_state(&page).await?;
    if let Err(e) = browser.disconnect().await {
        eprintln!("[eoka] warning: failed to disconnect from cloned Chrome session: {e}");
    }
    Ok(state)
}

const CONSOLE_CAPTURE_JS: &str = include_str!("js/console_capture.js");

fn console_channel() -> &'static str {
    static CHANNEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| format!("x{}", uuid::Uuid::new_v4().simple()))
}

fn console_capture_script() -> String {
    CONSOLE_CAPTURE_JS.replace("__EOKA_CHANNEL__", console_channel())
}

pub async fn ensure_console_capture(tab: &Tab) -> eoka::Result<()> {
    if tab.console_injected() {
        return Ok(());
    }
    let script = console_capture_script();
    super::target::add_init_script(&tab.page, &script).await?;
    let _: Option<serde_json::Value> = tab.page.eval(&script).no_await().await.ok();
    tab.mark_console_injected();
    Ok(())
}

pub async fn read_console_capture(page: &Page, request: &str) -> eoka::Result<serde_json::Value> {
    let channel = serde_json::to_string(console_channel())?;
    let answer = serde_json::to_string(&format!("{}-answer", console_channel()))?;
    let request = serde_json::to_string(request)?;
    let expression = format!(
        "(()=>{{let out=null;const take=e=>{{out=e.detail}};document.addEventListener({answer},take);document.dispatchEvent(new CustomEvent({channel},{{detail:{request}}}));document.removeEventListener({answer},take);return out}})()"
    );
    let sessions = page.frames().await?;
    let Some(top) = sessions.iter().find(|frame| frame.info.parent_id.is_none()) else {
        return Ok(serde_json::json!([]));
    };
    let session = top.session();
    let world: serde_json::Value = session
        .send(
            "Page.createIsolatedWorld",
            &serde_json::json!({"frameId": top.info.id, "worldName": "eoka-console"}),
        )
        .await?;
    let reply: serde_json::Value = session
        .send(
            "Runtime.evaluate",
            &serde_json::json!({
                "expression": expression,
                "contextId": world["executionContextId"],
                "returnByValue": true,
            }),
        )
        .await?;
    Ok(reply["result"]["value"]
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| serde_json::json!([])))
}

#[cfg(test)]
mod tests {
    use super::{restore_cookies, SavedCookie, SavedState};
    use serde_json::{json, Value};
    use std::collections::HashMap;

    fn cookie(name: &str, value: &str, domain: &str) -> eoka::SessionCookie {
        {
            let mut built = eoka::SessionCookie::default();
            built.name = name.into();
            built.value = value.into();
            built.domain = domain.into();
            built.path = "/".into();
            built.secure = false;
            built.http_only = false;
            built.same_site = None;
            built.expires = None;
            built
        }
    }

    #[tokio::test]
    #[ignore = "requires Chrome"]
    async fn restore_replaces_covered_cookies_and_keeps_other_sites() {
        let browser = eoka::Browser::launch_with(|config| {
            config.launch.chrome_path = std::env::var_os("EOKA_TEST_CHROME_PATH").map(Into::into);
        })
        .await
        .unwrap();
        let page = browser.new_blank_page().await.unwrap();
        page.set_cookies(vec![
            cookie("session", "current", "app.test"),
            cookie("added_later", "1", "app.test"),
            cookie("other_account", "1", "auth.app.test"),
            cookie("sso", "keep-me", "sso.test"),
        ])
        .await
        .unwrap();

        let state = SavedState {
            url: "http://app.test/".into(),
            cookies: vec![SavedCookie {
                name: "session".into(),
                value: "saved".into(),
                domain: "app.test".into(),
                path: "/".into(),
                expires: 0.0,
                http_only: false,
                secure: false,
                same_site: None,
                partition_key: None,
            }],
            local_storage: HashMap::new(),
            session_storage: HashMap::new(),
            user_agent: String::new(),
            saved_at: String::new(),
        };
        restore_cookies(&page, &state).await.unwrap();

        let jar: Value = page
            .session()
            .send("Storage.getCookies", &json!({}))
            .await
            .unwrap();
        let mut cookies: Vec<_> = jar["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["name"].as_str().unwrap(), c["value"].as_str().unwrap()))
            .collect();
        cookies.sort_unstable();
        assert_eq!(cookies, [("session", "saved"), ("sso", "keep-me")]);

        let transport = page.session().transport();
        let context: Value = transport
            .send("Target.createBrowserContext", &json!({}))
            .await
            .unwrap();
        let target: Value = transport
            .send(
                "Target.createTarget",
                &json!({"url": "about:blank", "browserContextId": context["browserContextId"]}),
            )
            .await
            .unwrap();
        let isolated = browser
            .attach_page(&eoka::TargetId::from(target["targetId"].as_str().unwrap()))
            .await
            .unwrap();
        isolated
            .set_cookies(vec![cookie("session", "isolated", "app.test")])
            .await
            .unwrap();
        restore_cookies(&isolated, &state).await.unwrap();
        let jar: Value = transport
            .send(
                "Storage.getCookies",
                &json!({"browserContextId": context["browserContextId"]}),
            )
            .await
            .unwrap();
        assert_eq!(jar["cookies"].as_array().unwrap().len(), 1);
        assert_eq!(jar["cookies"][0]["value"], "saved");

        browser.close().await.unwrap();
    }

    #[test]
    fn loads_saved_state_shape() {
        let state: SavedState = serde_json::from_str(
            r#"{
                "url": "https://www.recreation.gov/cart",
                "cookies": [{
                    "name": "session", "value": "redacted", "domain": ".recreation.gov",
                    "path": "/", "expires": 0.0, "http_only": true,
                    "secure": true, "same_site": null
                }],
                "local_storage": {"recaccount": "value"},
                "session_storage": {"key": "value"},
                "user_agent": "Mozilla/5.0"
            }"#,
        )
        .expect("saved state should be accepted");

        assert_eq!(state.cookies[0].expires, 0.0);
        assert_eq!(state.local_storage["recaccount"], "value");
        assert_eq!(state.session_storage["key"], "value");
        assert_eq!(state.user_agent, "Mozilla/5.0");
        assert!(state.saved_at.is_empty());
        assert!(state.cookies[0].partition_key.is_none());
    }

    #[test]
    fn saved_cookie_keeps_chips_partition_key() {
        let partitioned = {
            let mut built = cookie("chips", "1", "embed.test");
            built.secure = true;
            built.same_site = Some("None".into());
            built.partition_key = Some({
                let mut built = eoka::CookiePartitionKey::new("https://top.test");
                built.has_cross_site_ancestor = true;
                built
            });
            built
        };
        let saved = SavedCookie::from(partitioned);
        let json = serde_json::to_value(&saved).unwrap();
        assert_eq!(
            json["partition_key"],
            json!({"top_level_site": "https://top.test", "has_cross_site_ancestor": true})
        );
        let loaded: SavedCookie = serde_json::from_value(json).unwrap();
        let restored = loaded.to_session_cookie();
        assert_eq!(
            restored.partition_key,
            Some({
                let mut built = eoka::CookiePartitionKey::new("https://top.test");
                built.has_cross_site_ancestor = true;
                built
            })
        );

        let plain = SavedCookie::from(cookie("plain", "1", "app.test"));
        let json = serde_json::to_value(&plain).unwrap();
        assert!(json.get("partition_key").is_none());
        assert!(serde_json::from_value::<SavedCookie>(json)
            .unwrap()
            .to_session_cookie()
            .partition_key
            .is_none());
    }
}
