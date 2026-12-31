pub(crate) mod durable;
mod files;
mod listener;
mod loads;
mod seats;
mod worker;

use crate::engine::state::BrowserState;
use crate::operations::store::timestamp as now;
use eoka::Page;
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{
    ActionStatus, Answer, DownloadRecord, DownloadStartArgs, DownloadState, ErrorContext,
    ErrorDetail, Reply,
};
use files::{Destination, Place, Publication};
use futures_util::future::BoxFuture;
use listener::SharedListener;
use seats::{Seat, Seats};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{watch, Semaphore};
use worker::Trigger;

#[derive(Clone)]
pub struct DownloadJob {
    journal: Option<durable::Journal>,
    owned: bool,
    record: watch::Sender<DownloadRecord>,
    cancel: watch::Sender<bool>,
    publication: Arc<Mutex<Publication>>,
}

impl DownloadJob {
    pub fn snapshot(&self) -> DownloadRecord {
        self.record.borrow().clone()
    }

    async fn update(&self, apply: impl FnOnce(&mut DownloadRecord)) -> Result<(), ErrorDetail> {
        let mut record = self.snapshot();
        apply(&mut record);
        record.updated_at_ms = now();
        if let Some(journal) = &self.journal {
            journal.save(record.clone()).await.map_err(|error| {
                failure(
                    "download_store_failed",
                    format!("Could not persist download state: {error}"),
                )
            })?;
        }
        self.record.send_replace(record);
        Ok(())
    }

    pub fn cancel(&self) -> DownloadRecord {
        if !self.owned {
            return self.snapshot();
        }
        let mut gate = crate::sync::lock(&self.publication);
        if *gate == Publication::Open && !self.record.borrow().state.is_terminal() {
            *gate = Publication::Canceled;
            self.cancel.send_replace(true);
        }
        self.snapshot()
    }

    pub async fn wait(&self, timeout: Duration) -> Answer {
        let mut changes = self.record.subscribe();
        let result = tokio::time::timeout(timeout, async {
            loop {
                let record = changes.borrow_and_update().clone();
                if record.state.is_terminal() {
                    return record;
                }
                if changes.changed().await.is_err() {
                    return self.snapshot();
                }
            }
        })
        .await;
        match result {
            Ok(record) if record.state == DownloadState::Completed => record_response(record),
            Ok(record) => {
                let error = record
                    .error
                    .clone()
                    .unwrap_or_else(|| failure("download_canceled", "Download canceled"));
                error_with_record(record, error)
            }
            Err(_) => {
                let record = self.snapshot();
                let error = failure(
                    "download_wait_timeout",
                    "Wait timed out; the job continues. Inspect its status or wait again.",
                )
                .hint(format!(
                    "Use download status {} or download wait {}; do not start another transfer.",
                    record.id, record.id
                ));
                error_with_record(record, error)
            }
        }
    }
}

struct SetupGuard {
    journal: durable::Journal,
    pending: Option<DownloadRecord>,
}
impl Drop for SetupGuard {
    fn drop(&mut self) {
        let Some(record) = self.pending.take() else {
            return;
        };
        let journal = self.journal.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                fail_setup(
                    &journal,
                    record,
                    failure(
                        "download_setup_canceled",
                        "Download setup was canceled before trigger dispatch",
                    ),
                )
                .await;
            });
        }
    }
}
async fn fail_setup(journal: &durable::Journal, mut record: DownloadRecord, error: ErrorDetail) {
    record.state = DownloadState::Failed;
    record.updated_at_ms = now();
    record.error = Some(error.clone());
    let _ = journal.save(record).await;
    let _ = journal
        .store
        .update(journal.id.clone(), move |op| {
            op.state = eoka_protocol::OperationState::Finished;
            op.finished_at_ms = Some(now());
            op.error_code = Some(error.code);
            op.outcome = eoka::ActionOutcome::NotDispatched;
        })
        .await;
}

struct Inner {
    operations: crate::operations::OperationManager,
    jobs: Mutex<VecDeque<DownloadJob>>,
    seats: Seats,
    listener: SharedListener,
    waiters: Semaphore,
}

#[derive(Clone)]
pub struct DownloadManager {
    inner: Arc<Inner>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self {
            inner: Arc::new(Inner {
                operations: Default::default(),
                jobs: Mutex::new(VecDeque::new()),
                seats: Seats::default(),
                listener: SharedListener::default(),
                waiters: Semaphore::new(32),
            }),
        }
    }
}

const LISTED_JOBS: usize = 500;

#[derive(Clone, Copy)]
pub enum History<'a> {
    Latest,
    Job(&'a str),
}

impl DownloadManager {
    pub fn is_query(request: &eoka_protocol::Request) -> bool {
        use eoka_protocol::Request;
        matches!(
            request,
            Request::DownloadList
                | Request::DownloadGet(_)
                | Request::DownloadWait(_)
                | Request::DownloadCancel(_)
        )
    }

    pub async fn answer(&self, request: &eoka_protocol::Request) -> Answer {
        use eoka_protocol::Request;
        match request {
            Request::DownloadList => Reply::json(self.list()),
            Request::DownloadGet(args) => record_response(self.get(&args.id)?.snapshot()),
            Request::DownloadCancel(args) => start_response(self.cancel(&args.id)),
            Request::DownloadWait(args) => self.wait(&args.id, args.timeout_ms).await,
            other => Err(ServerError::coded(
                eoka_protocol::DetailCode::UnknownCommand,
                format!("Unknown command: {}", other.cmd()),
            )),
        }
    }

    pub fn query<'a>(
        &'a self,
        request: &'a eoka_protocol::Request,
    ) -> BoxFuture<'a, Option<Answer>> {
        Box::pin(async move {
            if !Self::is_query(request) {
                return None;
            }
            Some(match self.restore(Self::queried(request)).await {
                Ok(()) => self.answer(request).await,
                Err(error) => Err(error.into()),
            })
        })
    }

    fn queried(request: &eoka_protocol::Request) -> History<'_> {
        use eoka_protocol::Request;
        match request {
            Request::DownloadGet(args) | Request::DownloadCancel(args) => History::Job(&args.id),
            Request::DownloadWait(args) => History::Job(&args.id),
            _ => History::Latest,
        }
    }

    pub async fn restore(&self, history: History<'_>) -> Result<(), ErrorDetail> {
        let store = self
            .inner
            .operations
            .store()
            .await
            .map_err(|_| {
                failure(
                    "download_store_failed",
                    "Could not open durable download history",
                )
            })?
            .clone();
        store
            .recover()
            .await
            .map_err(|e| failure("download_store_failed", e.to_string()))?;
        let (only, limit) = match history {
            History::Latest => (None, LISTED_JOBS),
            History::Job(id) => (Some(id.to_owned()), 1),
        };
        let records = store
            .run(move |connection| {
                let choice = if only.is_some() {
                    "WHERE id=?1"
                } else {
                    "WHERE ?1 IS NULL"
                };
                let rows = connection
                    .prepare(&format!(
                        "SELECT record FROM (SELECT rowid AS position,record FROM download_records
                         {choice} ORDER BY rowid DESC LIMIT ?2) ORDER BY position"
                    ))?
                    .query_map(rusqlite::params![only, limit], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows.into_iter()
                    .map(|row| Ok(serde_json::from_str::<DownloadRecord>(&row)?))
                    .collect::<anyhow::Result<Vec<_>>>()
            })
            .await
            .map_err(|_| {
                failure(
                    "download_store_failed",
                    "Could not restore download history",
                )
            })?;
        let mut jobs = crate::sync::lock(&self.inner.jobs);
        let positions: HashMap<String, usize> = jobs
            .iter()
            .enumerate()
            .map(|(position, job)| (job.record.borrow().id.clone(), position))
            .collect();
        for record in records {
            let known = positions
                .get(&record.id)
                .and_then(|position| jobs.get(*position));
            if let Some(job) = known {
                if !job.owned {
                    job.record.send_replace(record);
                }
            } else {
                jobs.push_back(DownloadJob {
                    journal: None,
                    owned: false,
                    record: watch::channel(record).0,
                    cancel: watch::channel(false).0,
                    publication: Arc::new(Mutex::new(Publication::Open)),
                });
            }
        }
        Ok(())
    }

    pub async fn existing(
        &self,
        args: &DownloadStartArgs,
    ) -> Result<Option<DownloadRecord>, ErrorDetail> {
        let Some(id) = &args.operation_id else {
            return Ok(None);
        };
        let store = self
            .inner
            .operations
            .store()
            .await
            .map_err(|_| failure("download_store_failed", "Could not open durable history"))?;
        let existing = store
            .lookup(id.clone(), canonical_request(args)?)
            .await
            .map_err(|e| failure("download_admission_failed", e.to_string()))?;
        if existing.is_none() {
            return Ok(None);
        }
        self.restore(History::Job(id)).await?;
        self.get(id).map(|job| Some(job.snapshot()))
    }

    pub fn is_active(&self) -> bool {
        self.inner.seats.any_taken()
    }

    pub(crate) async fn admit(&self, args: &DownloadStartArgs) -> Result<Seat, ErrorDetail> {
        let seats = self.inner.seats.clone();
        let output = args.output.clone();
        let alone = args.click.is_some();
        tokio::task::spawn_blocking(move || seats.take(&output, alone))
            .await
            .map_err(|_| failure("download_io_error", "Destination preparation failed"))?
    }

    fn adopt(&self, job: DownloadJob) {
        let mut jobs = crate::sync::lock(&self.inner.jobs);
        let id = job.snapshot().id;
        jobs.retain(|known| known.record.borrow().id != id);
        jobs.push_back(job);
    }

    pub fn list(&self) -> Vec<DownloadRecord> {
        let mut records: Vec<_> = crate::sync::lock(&self.inner.jobs)
            .iter()
            .rev()
            .map(DownloadJob::snapshot)
            .collect();
        records.sort_by_key(|record| std::cmp::Reverse(record.created_at_ms));
        let mut finished = 0;
        records.retain(|record| {
            finished += usize::from(record.state.is_terminal());
            !record.state.is_terminal() || finished <= LISTED_JOBS
        });
        records
    }

    pub fn get(&self, id: &str) -> Result<DownloadJob, ErrorDetail> {
        crate::sync::lock(&self.inner.jobs)
            .iter()
            .find(|job| job.record.borrow().id == id)
            .cloned()
            .ok_or_else(|| {
                failure(
                    "download_not_found",
                    "Download job not found in this daemon",
                )
            })
    }

    pub fn wait<'a>(&'a self, id: &'a str, timeout_ms: u64) -> BoxFuture<'a, Answer> {
        Box::pin(async move {
            let Ok(_permit) = self.inner.waiters.try_acquire() else {
                return Err(
                    failure("download_wait_busy", "Too many concurrent download waiters").into(),
                );
            };
            if timeout_ms == 0 || timeout_ms > 86_400_000 {
                return Err(
                    failure("invalid_input", "timeout_ms must be between 1 and 86400000").into(),
                );
            }
            let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
            loop {
                self.restore(History::Job(id)).await?;
                let job = self.get(id)?;
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                let response = job
                    .wait(if job.owned {
                        remaining
                    } else {
                        remaining.min(Duration::from_millis(100))
                    })
                    .await;
                if job.owned
                    || job.snapshot().state.is_terminal()
                    || tokio::time::Instant::now() >= deadline
                {
                    return response;
                }
            }
        })
    }

    pub fn cancel(&self, id: &str) -> Result<DownloadRecord, ErrorDetail> {
        let job = self.get(id)?;
        if !job.owned && !job.snapshot().state.is_terminal() {
            return Err(failure(
                "download_owned_elsewhere",
                "Request cancellation from the owning runtime",
            ));
        }
        Ok(job.cancel())
    }

    pub async fn stop(&self) {
        let jobs: Vec<_> = crate::sync::lock(&self.inner.jobs)
            .iter()
            .filter(|job| job.owned)
            .cloned()
            .collect();
        for job in &jobs {
            job.cancel();
        }
        for job in jobs {
            if !job.snapshot().state.is_terminal() {
                let _ = job.wait(Duration::from_secs(12)).await;
            }
        }
    }

    pub(crate) async fn start(
        &self,
        browser: &BrowserState,
        source: &Page,
        args: DownloadStartArgs,
        selector: Option<eoka::LocatorSpec>,
        seat: Seat,
    ) -> Result<DownloadRecord, ErrorDetail> {
        let trigger = if let Some(url) = &args.url {
            let parsed = url::Url::parse(url)
                .map_err(|_| failure("invalid_input", "Invalid download URL"))?;
            if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
                return Err(failure(
                    "invalid_input",
                    "Attachment URLs must use HTTP or HTTPS",
                ));
            }
            Trigger::Navigate {
                url: url.clone(),
                referrer: source.url().await.ok(),
            }
        } else {
            Trigger::Click {
                selector: selector
                    .ok_or_else(|| failure("invalid_input", "Click target was not resolved"))?,
            }
        };
        let id = args
            .operation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        uuid::Uuid::parse_str(&id)
            .map_err(|_| failure("invalid_input", "operation_id must be a UUID"))?;
        let store = self
            .inner
            .operations
            .store()
            .await
            .map_err(|_| failure("download_store_failed", "Could not open durable store"))?
            .clone();
        let operation = eoka_protocol::OperationRecord {
            id: id.clone(),
            runtime_id: store.runtime.clone(),
            target_id: source.target_id().into(),
            action: "download".into(),
            state: eoka_protocol::OperationState::Running,
            outcome: eoka::ActionOutcome::NotDispatched,
            dispatch_intent: false,
            preparation_intent: false,
            started_at_ms: now(),
            finished_at_ms: None,
            receipt: None,
            error_code: None,
            error: None,
        };
        let (_, created) = store
            .admit(operation, canonical_request(&args)?)
            .await
            .map_err(|error| {
                let code = if error.is::<crate::operations::store::OperationIdConflict>() {
                    "operation_id_conflict"
                } else {
                    "download_admission_failed"
                };
                failure(code, error.to_string())
            })?;
        if !created {
            self.restore(History::Job(&id)).await?;
            return self.get(&id).map(|job| job.snapshot());
        }
        let journal = durable::Journal {
            store,
            id: id.clone(),
        };
        let pending = DownloadRecord {
            native_guid: None,
            native_complete: false,
            sha256: None,
            id: id.clone(),
            tab_id: source.target_id().into(),
            state: DownloadState::Pending,
            output: args.output.clone(),
            published_path: None,
            staging_path: None,
            received_bytes: 0,
            total_bytes: None,
            suggested_filename: None,
            source_url: args.url.as_deref().map(redact_url),
            created_at_ms: now(),
            updated_at_ms: now(),
            error: None,
        };
        let mut setup = SetupGuard {
            journal: journal.clone(),
            pending: Some(pending.clone()),
        };
        journal
            .save(pending.clone())
            .await
            .map_err(|e| failure("download_store_failed", e.to_string()))?;
        let result: Result<DownloadRecord, ErrorDetail> = async {
            let output = args.output.clone();
            let expected = args.expect_bytes;
            let place = tokio::task::spawn_blocking(move || Place::check(&output, expected))
                .await
                .map_err(|_| failure("download_io_error", "Destination preparation failed"))??;
            let auxiliary = args.url.is_some();
            let page = if auxiliary {
                match browser.new_blank_page().await {
                    Ok(page) => page,
                    Err(error) => {
                        return Err(failure("download_setup_failed", error.to_string()));
                    }
                }
            } else {
                source.clone()
            };
            let mut auxiliary = auxiliary.then(|| worker::AuxiliaryPage::new(page.clone()));
            let joined = self
                .inner
                .listener
                .join(browser, &page, place.directory.clone(), &id, seat)
                .await;
            let feed = match joined {
                Ok(feed) => feed,
                Err(error) => {
                    if let Some(auxiliary) = auxiliary.as_mut() {
                        let _ = auxiliary.close().await;
                    }
                    return Err(error);
                }
            };
            let destination = Arc::new(Destination::at(place, feed.staging.clone()));
            let record = DownloadRecord {
                output: destination.output.to_string_lossy().into_owned(),
                staging_path: Some(destination.staging.to_string_lossy().into_owned()),
                ..pending.clone()
            };
            journal.save(record.clone()).await.map_err(|_| {
                failure(
                    "download_store_failed",
                    "Could not persist download admission",
                )
            })?;
            let job = DownloadJob {
                journal: Some(journal.clone()),
                owned: true,
                record: watch::channel(record).0,
                cancel: watch::channel(false).0,
                publication: Arc::new(Mutex::new(Publication::Open)),
            };
            self.adopt(job.clone());
            let context = worker::Transfer {
                job: job.clone(),
                feed,
                destination,
                page,
                auxiliary,
                trigger,
                expected_bytes: args.expect_bytes,
                start_timeout: Duration::from_millis(args.start_timeout_ms),
                action_status: ActionStatus::NotAttempted,
            };
            tokio::spawn(context.run());
            Ok(job.snapshot())
        }
        .await;
        if let Err(error) = &result {
            fail_setup(&journal, pending, error.clone()).await;
        }
        setup.pending.take();
        result
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        for job in self.jobs.get_mut().unwrap_or_else(|e| e.into_inner()) {
            job.cancel();
        }
    }
}

pub async fn resolve_click(
    agent: &crate::agent::AgentSession,
    page: &eoka::Page,
    target: &str,
) -> Result<eoka::LocatorSpec, ErrorDetail> {
    let resolve = async {
        let pinned = matches!(crate::Target::parse(target), crate::Target::Ref(_));
        let locator = agent.resolve_target(page, target).await.map_err(|error| {
            failure(
                if pinned {
                    "download_target_stale"
                } else {
                    "download_target_resolution_failed"
                },
                error.to_string(),
            )
        })?;
        let state = page
            .locator(locator.clone())
            .state()
            .await
            .map_err(|error| {
                failure(
                    if pinned {
                        "download_target_stale"
                    } else {
                        "download_target_resolution_failed"
                    },
                    error.to_string(),
                )
            })?;
        match state {
            None => Err(failure(
                if pinned {
                    "download_target_stale"
                } else {
                    "download_target_not_found"
                },
                "Download target is not present",
            )),
            Some(state) if !state.connected => {
                Err(failure("download_target_stale", "Download target detached"))
            }
            Some(state) if !state.enabled => Err(failure(
                "download_target_disabled",
                "Download target is disabled",
            )),
            Some(state) if !state.visible => Err(failure(
                "download_target_hidden",
                "Download target is hidden",
            )),
            Some(_) => Ok(locator),
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(5), resolve)
        .await
        .unwrap_or_else(|_| {
            Err(failure(
                "download_target_resolution_failed",
                "Download target inspection timed out",
            ))
        });
    match result {
        Ok(locator) => Ok(locator),
        Err(error) => Err(diagnose(error, page, ActionStatus::NotAttempted, None).await),
    }
}

pub fn failure(code: &str, message: impl Into<String>) -> ErrorDetail {
    ErrorDetail::new(code, message).retryable(false)
}

pub fn rejected(mut error: ErrorDetail) -> ServerError {
    error
        .context
        .get_or_insert_with(Default::default)
        .action_status
        .get_or_insert(ActionStatus::NotAttempted);
    error.hint.get_or_insert_with(|| "No download action was attempted. Inspect the page before choosing a target; do not pre-click or restart the browser.".into());
    error.into()
}

async fn diagnose(
    error: ErrorDetail,
    page: &Page,
    action_status: ActionStatus,
    id: Option<String>,
) -> ErrorDetail {
    let mut context = crate::page_context::capture(page)
        .await
        .map(|captured| captured.page);
    if let Some(context) = context.as_mut() {
        context.url = redact_url(&context.url);
    }
    error.context(ErrorContext {
        operation_id: None,
        phase: None,
        page: context,
        download_id: id,
        action_status: Some(action_status),
    })
}

pub fn record_response(record: DownloadRecord) -> Answer {
    Reply::json(eoka_protocol::DownloadResult::from(record))
}

pub fn start_response(result: Result<DownloadRecord, ErrorDetail>) -> Answer {
    match result {
        Ok(record)
            if matches!(
                record.state,
                DownloadState::Failed | DownloadState::Canceled
            ) =>
        {
            let error = record
                .error
                .clone()
                .unwrap_or_else(|| failure("download_failed", "Download failed"));
            error_with_record(record, error)
        }
        Ok(record) => record_response(record),
        Err(error) => Err(rejected(error)),
    }
}

pub fn error_with_record(record: DownloadRecord, mut error: ErrorDetail) -> Answer {
    let context = error.context.get_or_insert_with(Default::default);
    context.download_id = Some(record.id.clone());
    context
        .action_status
        .get_or_insert(ActionStatus::MayHaveExecuted);
    Err(ServerError::from(error).with_result(serde_json::to_value(record)?))
}

fn redact_url(value: &str) -> String {
    url::Url::parse(value).map_or_else(
        |_| "[unavailable]".into(),
        |mut url| {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            url.to_string().chars().take(4096).collect()
        },
    )
}

fn canonical_request(args: &DownloadStartArgs) -> Result<Vec<u8>, ErrorDetail> {
    let mut args = args.clone();
    args.operation_id = None;
    serde_json::to_vec(&args)
        .map_err(|_| failure("invalid_input", "Could not encode download request"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(owned: bool, state: DownloadState) -> DownloadJob {
        let record = DownloadRecord {
            native_guid: None,
            native_complete: false,
            sha256: None,
            id: "job".into(),
            tab_id: "page".into(),
            state,
            output: "/tmp/file".into(),
            published_path: None,
            staging_path: None,
            received_bytes: 0,
            total_bytes: None,
            suggested_filename: None,
            source_url: None,
            created_at_ms: 0,
            updated_at_ms: 0,
            error: None,
        };
        DownloadJob {
            journal: None,
            owned,
            record: watch::channel(record).0,
            cancel: watch::channel(false).0,
            publication: Arc::new(Mutex::new(Publication::Open)),
        }
    }

    #[test]
    fn a_started_job_replaces_the_copy_another_client_read_from_history() {
        let manager = DownloadManager::default();
        crate::sync::lock(&manager.inner.jobs).push_back(job(false, DownloadState::Pending));
        manager.adopt(job(true, DownloadState::Completed));
        assert_eq!(manager.list().len(), 1);
        let known = manager.get("job").unwrap();
        assert!(known.owned);
        assert_eq!(known.snapshot().state, DownloadState::Completed);
    }

    #[tokio::test]
    async fn a_long_history_lists_its_latest_jobs_and_finds_every_other_by_id() {
        const JOBS: usize = LISTED_JOBS + 100;
        let directory = tempfile::tempdir().unwrap();
        let operations = crate::operations::OperationManager::in_directory(directory.path().into());
        let store = operations.store().await.unwrap().clone();
        store
            .run(|connection| {
                for number in 0..JOBS {
                    let mut record = job(false, DownloadState::Failed).snapshot();
                    record.id = format!("{:04}", number * 7919 % JOBS);
                    record.created_at_ms = number as u64;
                    connection.execute(
                        "INSERT INTO download_records(id,runtime,record) VALUES(?,'past',?)",
                        rusqlite::params![record.id, serde_json::to_string(&record)?],
                    )?;
                }
                Ok(())
            })
            .await
            .unwrap();
        let mut manager = DownloadManager::default();
        Arc::get_mut(&mut manager.inner).unwrap().operations = operations;
        let first = "0000".to_owned();
        let found = eoka_protocol::Request::DownloadGet(eoka_protocol::DownloadIdArgs {
            id: first.clone(),
        });
        assert!(manager.query(&found).await.unwrap().is_ok());
        assert_eq!(crate::sync::lock(&manager.inner.jobs).len(), 1);
        let running = job(true, DownloadState::Downloading);
        crate::sync::lock(&manager.inner.jobs).push_back(running.clone());
        manager.restore(History::Latest).await.unwrap();
        let mut listed = manager.list();
        assert_eq!(listed.pop().unwrap().id, running.snapshot().id);
        let created: Vec<u64> = listed.iter().map(|record| record.created_at_ms).collect();
        let latest: Vec<u64> = (0..JOBS as u64).rev().take(LISTED_JOBS).collect();
        assert_eq!(created, latest);
        assert!(listed.iter().all(|record| record.id != first));
    }
}
