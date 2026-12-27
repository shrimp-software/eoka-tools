use crate::agent::document_identity;
use crate::engine::blockers;
use crate::page_context::evaluate_in_world;
use crate::settle;
use eoka::cdp::CdpEvent;
use eoka::{Expectation, Page};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::{error::RecvError, Receiver};

const WORLD: &str = "eoka-download";
const ANSWER: &str = "({
    status: performance.getEntriesByType('navigation')[0]?.responseStatus ?? 0,
    replaced_by_chrome: location.protocol === 'chrome-error:',
    html: document.contentType === 'text/html',
})";
const QUIET: Duration = Duration::from_millis(500);

pub(super) struct Loads {
    page: Page,
    events: Receiver<Arc<CdpEvent>>,
}

impl Loads {
    pub async fn watch(page: &Page) -> Self {
        blockers::watch(page);
        let _ = settle::witness(page).await;
        Self {
            page: page.clone(),
            events: page.session().transport().subscribe(),
        }
    }

    pub async fn refused(mut self, budget: Duration) -> u64 {
        loop {
            self.finished().await;
            if let Some(status) = final_error_status(&self.page, budget).await {
                return status;
            }
        }
    }

    async fn finished(&mut self) {
        loop {
            match self.events.recv().await {
                Ok(event) if !self.ends_load(&event) => {}
                Ok(_) | Err(RecvError::Lagged(_)) => return,
                Err(RecvError::Closed) => std::future::pending().await,
            }
        }
    }

    fn ends_load(&self, event: &CdpEvent) -> bool {
        event.method == "Page.frameStoppedLoading"
            && event.session_id.as_ref() == Some(self.page.session().session_id())
            && event.params["frameId"] == self.page.target_id().as_str()
    }
}

async fn final_error_status(page: &Page, budget: Duration) -> Option<u64> {
    let document = document_identity(page).await.ok()?;
    let answer = evaluate_in_world(page.session(), page.target_id().as_str(), WORLD, ANSWER)
        .await
        .ok()?;
    let status = answer["status"].as_u64().filter(|status| *status >= 400)?;
    if answer["replaced_by_chrome"] == true {
        return Some(status);
    }
    page.wait_until(Expectation::network_idle(QUIET))
        .timeout(budget)
        .await
        .ok()?;
    let may_be_bot_check = answer["html"] == true && matches!(status, 403 | 429 | 503);
    let stays = !blockers::leaving(page)
        && document == document_identity(page).await.ok()?
        && (!may_be_bot_check || settle::proven_settled(page).await.unwrap_or(false));
    stays.then_some(status)
}
