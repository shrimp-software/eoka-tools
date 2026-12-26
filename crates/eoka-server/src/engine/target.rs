use eoka::Page;
use serde_json::{json, Value};
use std::future::IntoFuture;

pub async fn click_once(page: &Page, target: &str) -> Result<String, super::ServerError> {
    let target = crate::operations::commands::live_locator(target).map_err(|error| {
        super::ServerError::coded(eoka_protocol::DetailCode::InvalidInput, error.to_string())
    })?;
    let click = page
        .act(eoka::Action::click(target))
        .options(Default::default())
        .into_future();
    let receipt = crate::capture::painting(page, click).await?;
    Ok(match receipt.effect {
        Some(effect) => format!("Click dispatched; observed effect: {effect}"),
        None => "Click dispatched".into(),
    })
}

pub async fn wait_for_stable(page: &Page) -> eoka::Result<()> {
    page.wait_until(eoka::Expectation::DocumentReady)
        .timeout(std::time::Duration::from_secs(10))
        .await
}

pub async fn title_nonblocking(page: &Page) -> String {
    page.eval("document.title || ''")
        .no_await()
        .await
        .unwrap_or_default()
}

pub fn json_str(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

pub async fn add_init_script(page: &Page, source: &str) -> eoka::Result<Value> {
    let request = json!({ "source": source });
    let (added, noted) = tokio::join!(
        page.session()
            .send("Page.addScriptToEvaluateOnNewDocument", &request),
        crate::settle::note_injected_script(page),
    );
    noted?;
    added
}
