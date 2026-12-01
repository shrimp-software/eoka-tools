use crate::tabs::Tab;
use eoka::Page;

pub async fn click_once(tab: &Tab, target: &str, _viewport_only: bool) -> Result<String, String> {
    let target = crate::operations::commands::live_locator(target).map_err(|e| e.to_string())?;
    let click = tab.page.act(
        eoka::Action::Click {
            target,
            human: false,
            double: false,
        },
        Default::default(),
    );
    crate::capture::painting(&tab.page, click)
        .await
        .map_err(|e| e.to_string())?;
    Ok("Click dispatched".into())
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
