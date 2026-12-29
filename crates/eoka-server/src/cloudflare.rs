use std::future::IntoFuture as _;
use std::time::{Duration, Instant};

use eoka::Page;
use eoka_protocol::sidecar::ServerError;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

const CHALLENGE_FRAME: &str = "challenges.cloudflare.com";
const CHECKBOX: &str = r#"input[type="checkbox"]"#;
const CLICK_TIMEOUT: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_millis(500);

pub const DEFAULT_SOLVE_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_WATCH_INTERVAL: Duration = Duration::from_millis(500);

#[expect(clippy::string_slice, reason = "the index comes from find")]
pub fn is_challenge_title(title: &str) -> bool {
    let title = title.to_lowercase();
    [
        "just a moment",
        "attention required",
        "checking your browser",
        "verify you are human",
    ]
    .iter()
    .any(|phrase| title.contains(phrase))
        || title
            .find("please wait")
            .is_some_and(|start| title[start..].contains("cloudflare"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnstileReceipt {
    pub clicks: u32,
    pub elapsed: Duration,
}

pub async fn solve_turnstile(
    page: &Page,
    timeout: Duration,
) -> Result<TurnstileReceipt, ServerError> {
    let started = Instant::now();
    let deadline = started + timeout;
    let mut clicks = 0;
    let mut last_error = None;
    loop {
        match click_checkbox(page, deadline).await? {
            Some(Ok(())) => clicks += 1,
            Some(Err(error)) => last_error = Some(error),
            None => match page.title().await {
                Ok(title) if !is_challenge_title(&title) => {
                    return Ok(TurnstileReceipt {
                        clicks,
                        elapsed: started.elapsed(),
                    });
                }
                Ok(_) => {}
                Err(error) if error.is_retryable() || replaced_document(&error) => {}
                Err(error) => return Err(error.into()),
            },
        }
        if Instant::now() + RETRY_INTERVAL >= deadline {
            let cause = last_error.map_or_else(Default::default, |error| {
                format!("; last click failed: {error}")
            });
            return Err(ServerError::coded(
                eoka_protocol::DetailCode::Timeout,
                format!(
                    "Turnstile challenge did not resolve within {}ms after {clicks} clicks{cause}",
                    timeout.as_millis()
                ),
            ));
        }
        tokio::time::sleep(RETRY_INTERVAL).await;
    }
}

fn replaced_document(error: &eoka::Error) -> bool {
    let message = error.to_string();
    error.cdp_context().is_some()
        && [
            "Execution context was destroyed",
            "Cannot find context with specified id",
        ]
        .iter()
        .any(|gone| message.contains(gone))
}

pub async fn click_checkbox(
    page: &Page,
    deadline: Instant,
) -> eoka::Result<Option<eoka::Result<()>>> {
    let frame = page
        .frames()
        .await?
        .into_iter()
        .find(|frame| frame.info.url.contains(CHALLENGE_FRAME));
    let Some(frame) = frame else {
        return Ok(None);
    };
    let remaining = deadline.saturating_duration_since(Instant::now());
    let click = page
        .locator(eoka::LocatorSpec::css(CHECKBOX).in_frame(&frame.info.id))
        .click()
        .timeout(remaining.min(CLICK_TIMEOUT).max(Duration::from_millis(1)))
        .into_future();
    Ok(Some(crate::capture::painting(page, click).await.map(drop)))
}

pub struct CloudflareWatcher {
    pages: watch::Sender<Vec<(String, Page)>>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl CloudflareWatcher {
    pub fn start(interval: Duration, timeout: Duration) -> Self {
        let (pages, receiver) = watch::channel(Vec::new());
        let (stop, stopped) = watch::channel(false);
        let task = tokio::spawn(watch_pages(receiver, stopped, interval, timeout));
        Self { pages, stop, task }
    }

    pub fn set_pages<'a>(&self, pages: impl IntoIterator<Item = (&'a String, &'a Page)>) {
        self.pages.send_replace(
            pages
                .into_iter()
                .map(|(id, page)| (id.clone(), page.clone()))
                .collect(),
        );
    }

    pub async fn stop(mut self) {
        self.stop.send_replace(true);
        if tokio::time::timeout(Duration::from_secs(2), &mut self.task)
            .await
            .is_err()
        {
            tracing::warn!("Cloudflare watcher did not stop within 2s");
        }
    }
}

impl Drop for CloudflareWatcher {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn watch_pages(
    pages: watch::Receiver<Vec<(String, Page)>>,
    mut stopped: watch::Receiver<bool>,
    interval: Duration,
    timeout: Duration,
) {
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = stopped.changed() => return,
            _ = ticks.tick() => {}
        }
        let current = pages.borrow().clone();
        for (id, page) in current {
            let title = match page.title().await {
                Ok(title) => title,
                Err(error) => {
                    tracing::debug!(page_id = %id, %error, "Cloudflare watcher could not read title");
                    continue;
                }
            };
            if !is_challenge_title(&title) {
                continue;
            }
            tracing::info!(page_id = %id, %title, "Cloudflare challenge detected");
            tokio::select! {
                _ = stopped.changed() => return,
                result = solve_turnstile(&page, timeout) => match result {
                    Ok(receipt) => tracing::info!(page_id = %id, clicks = receipt.clicks, elapsed_ms = receipt.elapsed.as_millis() as u64, "Cloudflare challenge solved"),
                    Err(error) => tracing::warn!(page_id = %id, %error, "Cloudflare challenge was not solved"),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_challenge_title, replaced_document};

    #[test]
    fn challenge_titles_are_detected_case_insensitively() {
        for title in [
            "Just a moment...",
            "Attention Required! | Cloudflare",
            "Checking your browser before accessing example.com",
            "Verify you are human",
            "Please wait while Cloudflare checks your connection",
        ] {
            assert!(is_challenge_title(title), "{title}");
        }
    }

    #[test]
    fn only_a_document_replaced_mid_read_is_looked_at_again() {
        let evaluate = |message| eoka::testing::cdp_error("Runtime.evaluate", -32000, message);
        assert!(replaced_document(&evaluate(
            "Execution context was destroyed."
        )));
        assert!(!replaced_document(&evaluate("Not allowed")));
        assert!(!replaced_document(&eoka::testing::error(
            eoka::ErrorCode::Timeout,
            "x"
        )));
    }

    #[test]
    fn normal_pages_with_turnstile_widgets_are_ignored() {
        for title in [
            "Sign in",
            "Search Engine | example.com",
            "Cloudflare, please wait",
            "",
        ] {
            assert!(!is_challenge_title(title), "{title}");
        }
    }
}
