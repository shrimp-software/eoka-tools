use crate::eoka::Page;
use eoka_protocol::sidecar::ServerError;

type Result<T> = std::result::Result<T, ServerError>;

use super::RouterType;

const NAVIGATE_JS: &str = include_str!("../js/spa_navigate.js");

#[derive(Debug, serde::Deserialize)]
struct NavResult {
    success: bool,
    error: Option<String>,
    #[serde(default)]
    new_path: Option<String>,
}

pub async fn spa_navigate(page: &Page, router_type: &RouterType, path: &str) -> Result<String> {
    let router_str = match router_type {
        RouterType::ReactRouter => "react-router",
        RouterType::NextJs => "nextjs",
        RouterType::VueRouter => "vue-router",
        RouterType::AngularRouter => "angular-router",
        RouterType::HistoryApi => "history-api",
        RouterType::Unknown => "history-api",
    };

    let js = format!(
        "{}({}, {})",
        NAVIGATE_JS,
        serde_json::Value::from(router_str),
        serde_json::Value::from(path)
    );

    let json: String = page.eval(&js).await?;
    let result: NavResult = serde_json::from_str(&json)
        .map_err(|e| ServerError::internal(format!("Failed to parse navigation result: {e}")))?;

    if result.success {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        Ok(result.new_path.unwrap_or_else(|| path.to_string()))
    } else {
        Err(ServerError::coded(
            eoka_protocol::DetailCode::NavigationFailed,
            format!(
                "SPA navigation failed: {}",
                result.error.unwrap_or_else(|| "unknown error".into())
            ),
        ))
    }
}
