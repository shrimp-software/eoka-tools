use eoka::Page;
use serde_json::{json, Value};

pub async fn click_once(page: &Page, target: &str) -> Result<String, String> {
    let target = crate::operations::commands::live_locator(target).map_err(|e| e.to_string())?;
    let click = page.explore(
        eoka::Action::Click {
            target,
            human: false,
            double: false,
        },
        Default::default(),
    );
    let receipt = crate::capture::painting(page, click)
        .await
        .map_err(|e| e.to_string())?;
    Ok(match receipt.effect.as_deref() {
        Some(effect) => format!("Click dispatched; observed effect: {effect}"),
        None => "Click dispatched".into(),
    })
}

pub async fn wait_for_stable(page: &Page) -> Result<(), String> {
    page.wait_for_expectation(
        &eoka::Expectation::DocumentReady,
        std::time::Duration::from_secs(10),
    )
    .await
    .map_err(|e| e.to_string())
}

pub async fn title_nonblocking(page: &Page) -> String {
    page.eval("document.title || ''")
        .no_await()
        .await
        .unwrap_or_default()
}

pub fn json_str(s: &str) -> String {
    serde_json::to_string(s).expect("string serialization is infallible")
}

pub async fn add_init_script(page: &Page, source: &str) -> eoka::Result<Value> {
    page.session()
        .send(
            "Page.addScriptToEvaluateOnNewDocument",
            &json!({ "source": source }),
        )
        .await
}
