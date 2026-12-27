use crate::controls::Controls;
use crate::eoka::{Page, Result};

const REMOVE_OVERLAY: &str = "document.getElementById('__eoka_overlay')?.remove()";

pub async fn annotated_screenshot(
    page: &Page,
    controls: &Controls,
    labels: &[(usize, String)],
) -> Result<Vec<u8>> {
    let drawn = controls.draw_labels(labels).await.unwrap_or_else(|error| {
        tracing::debug!(target_id = %page.target_id(), "Could not label the controls: {error:#}");
        false
    });
    let captured = crate::capture::screenshot(page, &Default::default()).await;
    if drawn {
        page.eval(REMOVE_OVERLAY).discard().await?;
    }
    captured
}
