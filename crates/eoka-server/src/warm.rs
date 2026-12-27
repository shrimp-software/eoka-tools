use std::future::IntoFuture as _;

use eoka::Browser;
use eoka_protocol::sidecar::LaunchParams;
use tokio::{sync::Mutex, task::JoinHandle};

pub const WARM_BROWSERS_ENV: &str = eoka_protocol::env::WARM_BROWSERS;

type Launching = JoinHandle<eoka::Result<Browser>>;

static WARM: Mutex<Option<Launching>> = Mutex::const_new(None);

fn enabled() -> bool {
    std::env::var(WARM_BROWSERS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .is_some_and(|browsers| browsers > 0)
}

#[expect(clippy::expect_used, reason = "empty launch params always deserialize")]
fn default_params() -> LaunchParams {
    serde_json::from_value(serde_json::json!({})).expect("empty launch params deserialize")
}

pub fn uses_default_launch(params: &LaunchParams) -> bool {
    let mut params = params.clone();
    params.auto_solve_cloudflare = None;
    serde_json::to_value(params).ok() == serde_json::to_value(default_params()).ok()
}

pub async fn start() {
    if !enabled() {
        return;
    }
    match crate::methods::browser::stealth_config(default_params()) {
        Ok(config) => {
            let launch = Browser::launch().config(config);
            *WARM.lock().await = Some(tokio::spawn(launch.into_future()));
        }
        Err(error) => tracing::warn!("{WARM_BROWSERS_ENV} ignored: {}", error.message),
    }
}

async fn ready(launch: Launching) -> Option<Browser> {
    match launch.await {
        Ok(Ok(browser)) => Some(browser),
        Ok(Err(error)) => {
            tracing::warn!("warm browser unavailable: {error}");
            None
        }
        Err(error) => {
            tracing::warn!("warm browser unavailable: {error}");
            None
        }
    }
}

pub async fn take_for(params: &LaunchParams) -> Option<Browser> {
    if !uses_default_launch(params) {
        return None;
    }
    let launch = WARM.lock().await.take()?;
    let browser = ready(launch).await?;
    browser.version().await.is_ok().then_some(browser)
}

pub async fn discard() {
    let mut warm = WARM.lock().await;
    let Some(launch) = warm.take() else {
        return;
    };
    if let Some(browser) = ready(launch).await {
        if let Err(error) = browser.close().await {
            tracing::warn!("closing the warm browser failed: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(value: serde_json::Value) -> LaunchParams {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn only_default_launches_use_warm_browsers() {
        assert!(uses_default_launch(&params(serde_json::json!({}))));
        assert!(uses_default_launch(&params(
            serde_json::json!({"headless": true, "sandbox": true})
        )));
        assert!(uses_default_launch(&params(
            serde_json::json!({"autoSolveCloudflare": {}})
        )));
        assert!(!uses_default_launch(&params(
            serde_json::json!({"headless": false})
        )));
        assert!(!uses_default_launch(&params(
            serde_json::json!({"userDataDir": "/tmp/profile"})
        )));
        assert!(!uses_default_launch(&params(
            serde_json::json!({"proxy": {"server": "http://127.0.0.1:8080"}})
        )));
    }
}
