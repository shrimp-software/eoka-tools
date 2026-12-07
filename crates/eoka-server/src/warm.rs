use eoka::{Browser, BrowserPool};
use eoka_protocol::sidecar::LaunchParams;
use tokio::sync::Mutex;

pub const WARM_BROWSERS_ENV: &str = eoka_protocol::env::WARM_BROWSERS;

static POOL: Mutex<Option<BrowserPool>> = Mutex::const_new(None);

pub fn configured_size() -> usize {
    std::env::var(WARM_BROWSERS_ENV)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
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
    let size = configured_size();
    if size == 0 {
        return;
    }
    let config = match crate::methods::browser::stealth_config(default_params()) {
        Ok(config) => config,
        Err(error) => {
            tracing::warn!("{WARM_BROWSERS_ENV} ignored: {}", error.message);
            return;
        }
    };
    let mut slot = POOL.lock().await;
    match BrowserPool::new(config, size).await {
        Ok(pool) => *slot = Some(pool),
        Err(error) => tracing::warn!("{WARM_BROWSERS_ENV}={size} could not start: {error}"),
    }
}

pub async fn acquire_for(params: &LaunchParams) -> Option<Browser> {
    if !uses_default_launch(params) {
        return None;
    }
    let guard = POOL.lock().await;
    let pool = guard.as_ref()?;
    match pool.acquire().await {
        Ok(browser) => Some(browser),
        Err(error) => {
            tracing::warn!("warm browser unavailable, launching directly: {error}");
            None
        }
    }
}

pub async fn shutdown() {
    if let Some(pool) = POOL.lock().await.take() {
        if let Err(error) = pool.close().await {
            tracing::warn!("closing warm browsers failed: {error}");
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
