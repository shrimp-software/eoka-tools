use std::collections::HashSet;
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka::{Browser, Page, TabInfo};
use futures_util::stream::{FuturesUnordered, StreamExt};
use tokio::time::Instant;

use eoka_protocol::sidecar::ServerError;

use crate::sync::lock;

#[cfg(test)]
mod attach_tests;
mod attaching;

const ATTACHES_AT_ONCE: usize = 16;
const ATTACH_PATIENCE: Duration = Duration::from_secs(2);
const ATTACH_ROUND_TRIPS: u32 = 12;
const ENGINE_SESSION: &str = "sidecar";

pub(crate) fn attach_patience(round_trip: Duration) -> Duration {
    ATTACH_PATIENCE + round_trip * ATTACH_ROUND_TRIPS
}

pub fn catalog_result(
    answer: eoka_protocol::Answer,
    page: Option<&Page>,
) -> Result<serde_json::Value, ServerError> {
    let error = match answer {
        Ok(reply) => return Ok(reply.into_value()?),
        Err(error) => error,
    };
    let result = error.data.as_ref().and_then(|data| data.result.clone());
    if let Some(result) = result.as_ref().filter(|result| is_record(result)) {
        return Ok(result.clone());
    }
    let detail = error.detail();
    let mut error = error.explained();
    if let Some(code) = eoka_protocol::sidecar::ErrorCode::for_blocker_detail(&detail.code) {
        error.code = code;
        error.data.get_or_insert_with(Default::default).blocker = page
            .and_then(crate::engine::blockers::current)
            .filter(|blocker| blocker.code() == detail.code)
            .map(|blocker| crate::methods::blocked::page_blocker(&blocker));
    }
    let operation_id = result.as_ref().and_then(|data| {
        data["operation_id"]
            .as_str()
            .or_else(|| data["id"].as_str())
    });
    if let Some(id) = operation_id {
        error.data.get_or_insert_with(Default::default).operation_id = Some(id.to_owned());
    }
    Err(error)
}

fn is_record(result: &serde_json::Value) -> bool {
    (result.get("id").is_some_and(serde_json::Value::is_string) && result.get("state").is_some())
        || serde_json::from_value::<eoka_protocol::ScriptRunResult>(result.clone()).is_ok()
}

#[derive(Clone, Default)]
pub struct AppState {
    pub agent: crate::agent::SharedAgentSession,
    pub operations: crate::operations::OperationManager,
    pub recordings: crate::recordings::RecordingManager,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    browser: Mutex<Option<Arc<Browser>>>,
    tabs: crate::tabs::Tabs,
    attachments: attaching::Attachments,
    engine: tokio::sync::Mutex<Option<crate::engine::Engine>>,
    topology: tokio::sync::RwLock<()>,
    shutdown: AtomicBool,
    may_rest: AtomicBool,
    rest: crate::rest::Rest,
}

pub struct ListedTab {
    pub info: TabInfo,
    pub unresponsive: bool,
}

impl crate::agent::AttachTab for AppState {
    async fn attach_tab(&self, id: &str) -> anyhow::Result<Page> {
        self.attach_page(id)
            .await
            .map_err(|error| anyhow::anyhow!(error.message))
    }
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_browser(&self, browser: Browser) {
        *lock(&self.shared.browser) = Some(Arc::new(browser));
    }

    #[cfg(test)]
    pub(crate) fn resting_after(after: Duration) -> Self {
        let shared = Shared {
            rest: crate::rest::Rest::after(after),
            ..Default::default()
        };
        Self {
            shared: Arc::new(shared),
            ..Default::default()
        }
    }

    pub fn let_rest(&self, may_rest: bool) {
        self.shared.may_rest.store(may_rest, Ordering::Release);
    }

    pub async fn wake(&self) -> crate::rest::Awake {
        self.shared.rest.wake().await
    }

    pub async fn rest_when_idle(self) {
        let rest = self.shared.rest.clone();
        rest.park_when_due(|| Some(self.pages_to_rest())).await;
    }

    async fn pages_to_rest(&self) -> Vec<Page> {
        let engine = self.shared.engine.lock().await;
        let watched = match engine.as_ref() {
            Some(engine) => engine.is_watched().await,
            None => self.recordings.is_active() || self.operations.is_active(),
        };
        if watched
            || !self.shared.may_rest.load(Ordering::Acquire)
            || self.shared.tabs.watches_cloudflare()
        {
            return Vec::new();
        }
        self.pages()
    }

    pub async fn take_browser(&self) -> Option<Arc<Browser>> {
        *self.shared.engine.lock().await = None;
        lock(&self.shared.browser).take()
    }

    fn abandon_browser(&self) {
        if let Ok(mut engine) = self.shared.engine.try_lock() {
            *engine = None;
        }
        lock(&self.shared.browser).take();
    }

    pub fn is_launched(&self) -> bool {
        lock(&self.shared.browser).is_some()
    }

    pub fn browser(&self) -> Result<Arc<Browser>, ServerError> {
        lock(&self.shared.browser).clone().ok_or_else(|| {
            ServerError::internal(
                "browser not connected; call browser.launch or browser.connect first",
            )
        })
    }

    pub async fn open_page(&self) -> Result<Page, ServerError> {
        let browser = self.browser()?;
        let _topology = self.shared.topology.read().await;
        let page = browser.new_blank_page().await?;
        self.shared.tabs.insert(page.target_id(), page.clone());
        Ok(page)
    }

    pub async fn attach_page(&self, id: &str) -> Result<Page, ServerError> {
        let browser = self.browser()?;
        if let Ok(page) = self.page(id) {
            return Ok(page);
        }
        let attachment = {
            let _topology = self.shared.topology.write().await;
            if let Ok(page) = self.page(id) {
                return Ok(page);
            }
            self.shared
                .attachments
                .running_or_new(&browser, &self.shared.tabs, id)
        };
        drop(browser);
        match attachment.attached.await {
            Ok(()) => self.page(id),
            Err(error) if attaching::unanswered(&error) => Err(attaching::not_answering(id)),
            Err(error) => Err(error),
        }
    }

    pub fn is_unattached(&self, id: &str) -> bool {
        !self.shared.tabs.contains(id) && self.shared.attachments.contains(id)
    }

    pub async fn catalog(
        &self,
        page_id: &str,
        request: eoka_protocol::Request,
        turn: crate::runtime::Turn,
    ) -> Result<serde_json::Value, ServerError> {
        let page = self.page(page_id)?;
        let response = if crate::engine::PageScope::serves(&request) {
            let tab = self
                .shared
                .tabs
                .get(page_id)
                .ok_or_else(|| ServerError::invalid_page(page_id))?;
            let scope = crate::engine::PageScope::on_tab(
                tab,
                self.browser()?,
                self.agent.clone(),
                self.operations.clone(),
                ENGINE_SESSION,
                None,
            )
            .taking(turn);
            Box::pin(scope.handle(request, crate::engine::Prepared::Nothing)).await
        } else {
            let waits = matches!(
                request,
                eoka_protocol::Request::NetworkWait(_) | eoka_protocol::Request::DownloadWait(_)
            );
            let begun = self.begin(page_id, request).await?;
            if waits {
                turn.leave();
            }
            begun.await
        };
        catalog_result(response, Some(&page))
    }

    async fn begin(
        &self,
        page_id: &str,
        request: eoka_protocol::Request,
    ) -> Result<crate::engine::Begun, ServerError> {
        let browser = self.browser()?;
        let mut engine = self.shared.engine.lock().await;
        let engine = engine.get_or_insert_with(|| {
            crate::engine::Engine::adopt(
                ENGINE_SESSION,
                browser,
                self.shared.tabs.clone(),
                self.operations.clone(),
                self.recordings.clone(),
                self.agent.clone(),
            )
        });
        Ok(Box::pin(engine.begin_on(page_id, request, None)).await)
    }

    pub async fn close_page(&self, id: &str) -> Result<(), ServerError> {
        let browser = self.browser()?;
        if self.shared.tabs.contains(id) {
            let _topology = self.shared.topology.read().await;
            self.close_target(&browser, id).await
        } else {
            let _topology = self.shared.topology.write().await;
            self.close_target(&browser, id).await
        }
    }

    async fn close_target(&self, browser: &Browser, id: &str) -> Result<(), ServerError> {
        self.shared.attachments.stop(id).await;
        browser.close_tab(&eoka::TargetId::from(id)).await?;
        self.shared.tabs.remove(id);
        Ok(())
    }

    pub fn start_cloudflare_watcher(&self, interval: Duration, timeout: Duration) {
        self.shared.tabs.watch_cloudflare(interval, timeout);
    }

    pub fn page(&self, id: &str) -> Result<Page, ServerError> {
        self.shared
            .tabs
            .page(id)
            .ok_or_else(|| ServerError::invalid_page(id))
    }

    pub async fn reconcile_pages(&self) -> Result<Vec<ListedTab>, ServerError> {
        self.reconcile_within(attach_patience).await
    }

    async fn reconcile_within(
        &self,
        patience: impl FnOnce(Duration) -> Duration,
    ) -> Result<Vec<ListedTab>, ServerError> {
        let browser = self.browser()?;
        let _topology = self.shared.topology.write().await;
        let asked = Instant::now();
        let tabs = browser.tabs().await?;
        let patience = patience(asked.elapsed());
        self.attach_untracked(&browser, &tabs, patience).await?;
        let tabs = browser.tabs().await?;
        let live_tabs: HashSet<&str> = tabs.iter().map(|tab| tab.id.as_str()).collect();
        self.shared.attachments.retain_open(&live_tabs);
        let closed: Vec<(String, Page)> = self
            .shared
            .tabs
            .entries()
            .into_iter()
            .filter(|(id, _)| !live_tabs.contains(id.as_str()))
            .collect();
        let mut release_error = None;
        for (_, page) in &closed {
            if let Err(error) = page.release_all_inputs().await {
                release_error.get_or_insert(error);
            }
        }
        for (id, _) in &closed {
            self.shared.tabs.remove(id);
        }
        if let Some(error) = release_error {
            return Err(error.into());
        }
        Ok(tabs
            .into_iter()
            .filter_map(|info| {
                let unresponsive = self.is_unattached(info.id.as_str());
                (unresponsive || self.shared.tabs.contains(info.id.as_str()))
                    .then_some(ListedTab { info, unresponsive })
            })
            .collect())
    }

    async fn attach_untracked(
        &self,
        browser: &Arc<Browser>,
        tabs: &[TabInfo],
        patience: Duration,
    ) -> Result<(), ServerError> {
        let mut waiting = tabs
            .iter()
            .filter(|tab| !self.shared.tabs.contains(tab.id.as_str()));
        let mut attaching = FuturesUnordered::new();
        let mut result = Ok(());
        loop {
            while result.is_ok() && attaching.len() < ATTACHES_AT_ONCE {
                let Some(tab) = waiting.next() else { break };
                let attachment = self.shared.attachments.running_or_new(
                    browser,
                    &self.shared.tabs,
                    tab.id.as_str(),
                );
                attaching.push(tokio::time::timeout_at(
                    attachment.since + patience,
                    attachment.attached,
                ));
            }
            match attaching.next().await {
                Some(Ok(Err(error))) if !attaching::unanswered(&error) => {
                    result = result.and(Err(error));
                }
                Some(_) => {}
                None => return result,
            }
        }
    }

    pub async fn cleanup_browser(&self) -> Result<(), ServerError> {
        let watcher = self.shared.tabs.take_cloudflare();
        if let Some(watcher) = watcher {
            watcher.stop().await;
        }
        crate::capture::quiet().await;
        if let Some(engine) = self.shared.engine.lock().await.as_mut() {
            engine.release().await;
        }
        self.shared.attachments.stop_all().await;
        let mut cleanup_error = self.recordings.shutdown().await.err();
        for page in self.pages() {
            if let Err(error) = page.release_all_inputs().await {
                note_failure(&mut cleanup_error, "input cleanup failed", error);
            }
        }
        self.clear_pages();
        if let Some(browser) = self.take_browser().await {
            let browser = Arc::try_unwrap(browser).map_err(|_| {
                noted(
                    cleanup_error.take(),
                    "browser is still in use during shutdown",
                )
            })?;
            let result = if browser.owns_process() {
                browser.close().await
            } else {
                browser.disconnect().await
            };
            if let Err(error) = result {
                note_failure(&mut cleanup_error, "browser cleanup failed", error);
            }
        }
        match cleanup_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub fn explain_lost_browser(&self, mut error: ServerError) -> ServerError {
        let detail = error.detail();
        let lost = self.is_launched()
            && detail.code != eoka_protocol::DetailCode::BrowserLost.as_str()
            && (detail.code == eoka::ErrorCode::Transport.as_str()
                || self
                    .pages()
                    .first()
                    .is_some_and(|page| page.session().transport().is_closed()));
        if !lost {
            return error;
        }
        let mut detail = browser_lost();
        let _ = write!(
            detail.message,
            " The command failed with: {}",
            error.message
        );
        detail.context = error.detail().context;
        crate::engine::replace_detail(&mut error, detail);
        error.data.get_or_insert_with(Default::default).cdp = None;
        error
    }

    pub fn pages(&self) -> Vec<Page> {
        self.shared.tabs.pages()
    }

    pub fn clear_pages(&self) {
        self.shared.tabs.clear();
    }

    pub fn abandon_cleanup(&self) {
        self.shared.tabs.take_cloudflare();
        self.shared.attachments.abort_all();
        self.clear_pages();
        self.abandon_browser();
    }

    pub fn mark_shutdown(&self) {
        self.shared.shutdown.store(true, Ordering::Release);
    }

    pub fn should_shutdown(&self) -> bool {
        self.shared.shutdown.load(Ordering::Acquire)
    }

    pub async fn shutdown(&self) -> Result<(), ServerError> {
        self.mark_shutdown();
        self.recordings.request_shutdown();
        let cleanup = async {
            self.operations.stop().await;
            self.cleanup_browser().await
        };
        if let Ok(result) = tokio::time::timeout(Duration::from_secs(5), cleanup).await {
            result
        } else {
            self.abandon_cleanup();
            Err(noted(
                self.recordings.shutdown_timeout_error(),
                "browser cleanup exceeded the 5 second deadline",
            ))
        }
    }
}

const BROWSER_LOST: &str =
    "Chrome exited or its connection dropped (it crashed or was killed), so this session can no longer reach its tabs.";
pub(crate) const BROWSER_LOST_HINT: &str =
    "Close this browser session and launch or connect a new one; retrying in this session cannot succeed.";

pub(crate) fn browser_lost() -> eoka_protocol::ErrorDetail {
    eoka_protocol::ErrorDetail::new(eoka_protocol::DetailCode::BrowserLost, BROWSER_LOST)
        .retryable(false)
        .hint(BROWSER_LOST_HINT)
        .explained()
}

fn note_failure(slot: &mut Option<ServerError>, context: &str, error: eoka::Error) {
    match slot {
        Some(existing) => {
            let _ = write!(existing.message, "; {context}: {error}");
        }
        None => *slot = Some(error.into()),
    }
}

fn noted(error: Option<ServerError>, note: &str) -> ServerError {
    match error {
        Some(mut error) => {
            if error.code != eoka_protocol::sidecar::ErrorCode::Internal {
                let _ = write!(error.message, "; {note}");
            }
            error
        }
        None => ServerError::internal(note),
    }
}

#[cfg(test)]
mod tests;
