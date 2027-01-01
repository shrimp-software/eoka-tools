pub mod commands;
pub mod sidecar;
pub(crate) mod store;

use crate::closest_options;
use crate::engine::blockers::{self, Blocker};
use crate::sync::lock;
use anyhow::{anyhow, Context, Result};
use eoka::{
    Action, ActionOptions, ActionOutcome, ActionReceipt, DispatchObserver, DispatchState, Error,
    Page,
};
use eoka_protocol::{OperationListArgs, OperationRecord, OperationState};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use store::{timestamp, Store};
use tokio::sync::{watch, OnceCell};

#[derive(Clone, Default)]
pub struct OperationManager {
    inner: Arc<Manager>,
}
#[derive(Default)]
struct Manager {
    store: OnceCell<Arc<Store>>,
    directory: Option<PathBuf>,
    jobs: Mutex<HashMap<String, ActiveOperation>>,
    halts_on_dialog: AtomicBool,
    interrupted_targets: Mutex<HashSet<String>>,
    script: Mutex<crate::script::Recorder>,
}

struct ActiveOperation {
    target_id: String,
    cancel: watch::Sender<bool>,
    done: watch::Sender<Option<OperationRecord>>,
}

const BROWSER_LOST: eoka_protocol::DetailCode = eoka_protocol::DetailCode::BrowserLost;
const POLL_FIRST: Duration = Duration::from_millis(25);
const DIALOG_NOTICE: Duration = Duration::from_secs(1);
const DIALOG_POLL: Duration = Duration::from_millis(50);
const POLL_MAX: Duration = Duration::from_millis(250);
const FINISH_RETRY_FIRST: Duration = Duration::from_millis(100);
const FINISH_RETRY_MAX: Duration = Duration::from_secs(2);
const FINISH_RETRY_LIMIT: Duration = Duration::from_mins(10);

#[derive(Default)]
pub(crate) struct Execution {
    pub canonical: Option<Vec<u8>>,
    pub exploratory: bool,
    pub origin: Option<crate::script::Origin>,
}

pub(crate) struct Intent {
    pub store: Arc<Store>,
    pub id: String,
}
impl DispatchObserver for Intent {
    fn before_dispatch(&self, phase: eoka::DispatchPhase) -> eoka::ObserverFuture<'_> {
        let preparation = phase == eoka::DispatchPhase::Preparation;
        Box::pin(async move {
            self.store
                .update(self.id.clone(), move |record| {
                    if preparation {
                        record.preparation_intent = true;
                    } else {
                        record.dispatch_intent = true;
                        record.outcome = ActionOutcome::OutcomeUnknown;
                    }
                })
                .await
                .and_then(|record| {
                    if matches!(record.state, OperationState::Running)
                        && record.runtime_id == self.store.runtime
                        && (if preparation {
                            record.preparation_intent
                        } else {
                            record.dispatch_intent
                        })
                    {
                        Ok(())
                    } else {
                        Err(anyhow!("Operation is no longer owned and running"))
                    }
                })
                .map_err(|error| {
                    format!("Could not durably record dispatch intent: {error}").into()
                })
        })
    }
}

struct TrackedIntent {
    intent: Intent,
    dispatched: Arc<AtomicBool>,
}
impl DispatchObserver for TrackedIntent {
    fn before_dispatch(&self, phase: eoka::DispatchPhase) -> eoka::ObserverFuture<'_> {
        let preparation = phase == eoka::DispatchPhase::Preparation;
        Box::pin(async move {
            self.intent.before_dispatch(phase).await?;
            if !preparation {
                self.dispatched.store(true, Ordering::Release);
            }
            Ok(())
        })
    }
}

impl OperationManager {
    pub fn in_directory(directory: PathBuf) -> Self {
        Self {
            inner: Arc::new(Manager {
                directory: Some(directory),
                ..Default::default()
            }),
        }
    }
    pub fn script(&self) -> std::sync::MutexGuard<'_, crate::script::Recorder> {
        lock(&self.inner.script)
    }

    pub(crate) fn script_query(
        &self,
        cmd: &str,
        args: &serde_json::Value,
    ) -> Option<eoka_protocol::Answer> {
        crate::script::answer(&self.inner.script, cmd, args)
    }

    async fn record_succeeded(
        &self,
        operation_id: &str,
        page: &Page,
        origin: Option<&crate::script::Origin>,
        recorded: &(Action, ActionOptions),
        frames: &[eoka_protocol::FrameSummary],
        proof: Proof,
    ) {
        let (action, options) = recorded;
        let tab = page.target_id().as_str();
        let (stored, destination, tabs_before) = match proof {
            Proof::Verified { destination } => {
                let stored = self
                    .script()
                    .record(operation_id, origin, action, options, frames);
                (stored, destination, Vec::new())
            }
            Proof::Sent { tabs_before } => {
                let stored = self.script().record_unverified(
                    operation_id,
                    tab,
                    origin,
                    action,
                    options,
                    frames,
                );
                (stored, None, tabs_before)
            }
        };
        if stored {
            self.script()
                .ran_in(tab, destination.as_deref(), tabs_before);
        }
        if let Ok(Ok(url)) = tokio::time::timeout(LANDED_URL_LIMIT, page.url()).await {
            self.script().landed(url);
        }
    }

    async fn settle_unverified_step(&self, page: &Page) {
        if !self.script().awaits_url(page.target_id().as_str()) {
            return;
        }
        if let Ok(Ok(url)) = tokio::time::timeout(LANDED_URL_LIMIT, page.url()).await {
            self.script().arrived(url);
        }
    }

    pub fn halt_on_dialog(&self) {
        self.inner.halts_on_dialog.store(true, Ordering::Release);
    }

    async fn dialog_opened(&self, page: &Page) -> Blocker {
        if self.inner.halts_on_dialog.load(Ordering::Acquire) {
            blockers::interrupted(page, false).await
        } else {
            std::future::pending().await
        }
    }

    fn note_interrupted(&self, target_id: &str, interrupted: bool) -> bool {
        let mut targets = lock(&self.inner.interrupted_targets);
        if interrupted {
            targets.insert(target_id.to_owned())
        } else {
            targets.remove(target_id)
        }
    }

    async fn release_interrupted_input(&self, page: &Page) {
        if !self.note_interrupted(page.target_id().as_str(), false) {
            return;
        }
        if matches!(blockers::current(page), Some(Blocker::Dialog(_))) {
            self.note_interrupted(page.target_id().as_str(), true);
            return;
        }
        let released =
            tokio::time::timeout(INTERRUPTED_INPUT_RELEASE, page.release_all_inputs()).await;
        if !matches!(released, Ok(Ok(()))) {
            tracing::warn!(
                target_id = %page.target_id(),
                "Could not release input left by an action a dialog interrupted"
            );
        }
    }

    pub(crate) async fn store(&self) -> Result<&Arc<Store>> {
        self.inner
            .store
            .get_or_try_init(|| async {
                Store::open(match &self.inner.directory {
                    Some(path) => path.clone(),
                    None => store::state_directory()?,
                })
                .await
            })
            .await
    }
    pub async fn submit(
        &self,
        page: Page,
        id: String,
        action: Action,
        options: ActionOptions,
    ) -> Result<OperationRecord> {
        self.submit_with(page, id, action, options, Execution::default())
            .await
    }

    pub async fn explore(
        &self,
        page: Page,
        id: String,
        action: Action,
        options: ActionOptions,
    ) -> Result<OperationRecord> {
        let execution = Execution {
            exploratory: true,
            ..Execution::default()
        };
        self.submit_with(page, id, action, options, execution).await
    }

    pub(crate) async fn submit_with(
        &self,
        page: Page,
        id: String,
        action: Action,
        options: ActionOptions,
        execution: Execution,
    ) -> Result<OperationRecord> {
        let manager = self.clone();
        tokio::spawn(async move {
            manager
                .submit_owned(page, id, action, options, execution)
                .await
        })
        .await
        .context("Operation admission task failed; inspect its ID before retrying")
        .map_err(commands::uncertain)?
    }

    async fn submit_owned(
        &self,
        page: Page,
        id: String,
        action: Action,
        mut options: ActionOptions,
        execution: Execution,
    ) -> Result<OperationRecord> {
        let parsed = uuid::Uuid::parse_str(&id)
            .context("operation_id must be a UUID generated before sending the request")?;
        if parsed.to_string() != id {
            return Err(anyhow!("operation_id must be a canonical lowercase UUID"));
        }
        let store = self.store().await?.clone();
        let canonical = match execution.canonical {
            Some(canonical) => canonical,
            None => serde_json::to_vec(&serde_json::json!({"action":action,"options":options}))?,
        };
        let initial = OperationRecord {
            id: id.clone(),
            runtime_id: store.runtime.clone(),
            target_id: page.target_id().into(),
            action: action.kind().as_str().into(),
            state: OperationState::Running,
            outcome: ActionOutcome::NotDispatched,
            dispatch_intent: false,
            preparation_intent: false,
            started_at_ms: timestamp(),
            finished_at_ms: None,
            receipt: None,
            error_code: None,
            error: None,
        };
        let (record, created) = store
            .admit(initial, canonical)
            .await
            .map_err(commands::uncertain)?;
        if !created {
            return Ok(record);
        }
        blockers::watch(&page);
        self.release_interrupted_input(&page).await;
        let mut canceled = self.register(&id, page.target_id().as_str());
        let dispatched = Arc::new(AtomicBool::new(false));
        options.observer = Some(Arc::new(TrackedIntent {
            intent: Intent {
                store: store.clone(),
                id: id.clone(),
            },
            dispatched: dispatched.clone(),
        }));
        let manager = self.clone();
        let origin = execution.origin;
        let recorded = (action.clone(), options.clone());
        tokio::spawn(async move {
            manager.settle_unverified_step(&page).await;
            let sensitive = action_values(&action);
            let navigation = navigates(&action);
            let kind = action.kind().as_str();
            let addressed = if crate::script::framed(&action, &options, origin.as_ref()) {
                recorded_frames(&page).await
            } else {
                Vec::new()
            };
            let tabs_before = execution
                .exploratory
                .then(|| tokio::spawn(opened_tabs(page.clone(), page.target_id().to_string())));
            let frames = crate::capture::Frames::hold(&page);
            let mut dialog = None;
            let deadline = tokio::time::Instant::now() + Duration::from_millis(options.timeout_ms);
            let halts = manager.inner.halts_on_dialog.load(Ordering::Acquire);
            let result = tokio::select! {
                biased;
                _ = canceled.changed() => None,
                opened = manager.dialog_opened(&page) => {
                    dialog = Some(opened);
                    None
                },
                result = act(&page, action, options, execution.exploratory) => Some(result),
            };
            let result = match result {
                Some(Err(error)) if !halts && error.code() == eoka::ErrorCode::DialogOpen => Some(
                    answered(
                        &page,
                        error,
                        recorded.1.expect.as_ref(),
                        deadline,
                        &mut canceled,
                    )
                    .await,
                ),
                result => result,
            };
            if halts
                && matches!(&result, Some(Err(error)) if error.code() == eoka::ErrorCode::DialogOpen)
            {
                dialog = tokio::time::timeout(DIALOG_NOTICE, manager.dialog_opened(&page))
                    .await
                    .ok();
            }
            let unpainted = match &result {
                Some(Err(error)) if awaited_frames(kind, error) => frames_stalled(&page).await,
                _ => None,
            };
            let closest = match &result {
                Some(Err(error)) if kind == "select" => {
                    closest_options::find(&page, &recorded.0, error, deadline).await
                }
                _ => None,
            };
            drop(frames);
            if dialog.is_some() {
                manager.note_interrupted(page.target_id().as_str(), true);
            } else if navigation
                && navigation_unanswered(result.as_ref(), dispatched.load(Ordering::Acquire))
            {
                abandon_navigation(&page).await;
            }
            let interruption = dialog
                .map(|dialog| interruption(&dialog, kind, &id, dispatched.load(Ordering::Acquire)));
            let diagnostic = interruption.clone().or_else(|| {
                result
                    .as_ref()
                    .and_then(|result| result.as_ref().err())
                    .map(|error| {
                        let detail = unready_target(diagnostic(error, &sensitive, &id));
                        let detail =
                            lost_browser(detail, error, page.session().transport().is_closed());
                        partial_match(detail, error, recorded.1.expect.as_ref())
                    })
                    .map(|detail| without_frames(detail, kind, unpainted))
                    .map(|detail| closest_options::name(detail, closest))
            });
            if let Some(Ok(receipt)) = &result {
                if let Some(proof) = proof_of(receipt, tabs_before).await {
                    manager
                        .record_succeeded(&id, &page, origin.as_ref(), &recorded, &addressed, proof)
                        .await;
                }
            }
            if let Some(detail) = diagnostic
                .as_ref()
                .filter(|_| !navigation && dispatched.load(Ordering::Acquire))
            {
                manager
                    .script()
                    .leave_out(origin.as_ref(), &recorded.0, &detail.code);
            }
            manager.script().forget(&id);
            let finished_at = timestamp();
            let finish = persist_finish(&store, &id, move |record| {
                record.state = OperationState::Finished;
                record.finished_at_ms = Some(finished_at);
                record.error.clone_from(&diagnostic);
                match &result {
                    Some(Ok(receipt)) => {
                        record.outcome = receipt.outcome;
                        record.receipt = Some(receipt.clone());
                    }
                    Some(Err(error)) => match error.detail() {
                        eoka::Detail::Action { receipt, .. } => {
                            record.outcome = receipt.outcome;
                            record.receipt = Some(ActionReceipt::clone(receipt));
                            record.error_code = Some(error.code().into());
                        }
                        _ => unconfirmed(record, "action_failed"),
                    },
                    None => match &interruption {
                        Some(detail) => {
                            unconfirmed(record, &detail.code);
                            record.receipt = interrupted_receipt(record);
                        }
                        None => unconfirmed(record, "operation_canceled"),
                    },
                }
                if let Some(error) = record.error.as_ref().filter(|error| is_lost(error)) {
                    record.error_code = Some(error.code.clone());
                }
            })
            .await;
            if let Err(error) = &finish {
                tracing::error!(operation_id = %id, %error, "Gave up persisting operation completion; outcome remains uncertain");
            }
            manager.complete(&id, finish.ok());
        });
        Ok(record)
    }

    fn register(&self, id: &str, target_id: &str) -> watch::Receiver<bool> {
        let (cancel, canceled) = watch::channel(false);
        lock(&self.inner.jobs).insert(
            id.to_owned(),
            ActiveOperation {
                target_id: target_id.to_owned(),
                cancel,
                done: watch::channel(None).0,
            },
        );
        canceled
    }

    fn complete(&self, id: &str, finished: Option<OperationRecord>) {
        let active = lock(&self.inner.jobs).remove(id);
        if let (Some(active), Some(record)) = (active, finished) {
            active.done.send_replace(Some(record));
        }
    }

    fn completion(&self, id: &str) -> Option<watch::Receiver<Option<OperationRecord>>> {
        lock(&self.inner.jobs)
            .get(id)
            .map(|active| active.done.subscribe())
    }
    pub async fn get(&self, id: &str) -> Result<OperationRecord> {
        let store = self.store().await?;
        store.recover().await?;
        store.get(id.into()).await
    }
    pub async fn list(&self, args: OperationListArgs) -> Result<Vec<OperationRecord>> {
        let limit = args.limit.unwrap_or(100).clamp(1, 500);
        let before = args.before_ms.unwrap_or(i64::MAX as u64);
        self.store()
            .await?
            .run(move |connection| {
                let mut query = connection.prepare(
                    "SELECT record FROM operations WHERE started < ?
                     ORDER BY started DESC,id LIMIT ?",
                )?;
                let rows = query.query_map(rusqlite::params![before, limit], |row| {
                    row.get::<_, String>(0)
                })?;
                rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
            })
            .await
    }
    pub async fn wait(&self, id: &str, timeout_ms: u64) -> Result<OperationRecord> {
        if timeout_ms > 86_400_000 {
            return Err(anyhow!("Wait timeout exceeds 24 hours"));
        }
        let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
        let mut pause = POLL_FIRST;
        loop {
            let completion = self.completion(id);
            let record = self.get(id).await?;
            if !matches!(record.state, OperationState::Running)
                || tokio::time::Instant::now() >= deadline
            {
                return Ok(record);
            }
            if let Some(mut completion) = completion {
                let signalled = tokio::time::timeout_at(deadline, async {
                    completion
                        .wait_for(Option::is_some)
                        .await
                        .ok()
                        .and_then(|done| done.clone())
                })
                .await;
                match signalled {
                    Ok(Some(record)) if !matches!(record.state, OperationState::Running) => {
                        return Ok(record)
                    }
                    Err(_) => continue,
                    Ok(_) => {}
                }
            }
            tokio::time::sleep_until(deadline.min(tokio::time::Instant::now() + pause)).await;
            pause = (pause * 2).min(POLL_MAX);
        }
    }
    pub async fn cancel(&self, id: &str) -> Result<OperationRecord> {
        let record = self.get(id).await?;
        self.cancel_admitted(id, record)
    }

    pub(crate) fn cancel_admitted(
        &self,
        id: &str,
        record: OperationRecord,
    ) -> Result<OperationRecord> {
        if matches!(record.state, OperationState::Running) {
            let jobs = lock(&self.inner.jobs);
            let active = jobs.get(id).ok_or_else(|| {
                anyhow!("operation_owned_elsewhere: request cancellation from the owning runtime")
            })?;
            active.cancel.send_replace(true);
        }
        Ok(record)
    }
    pub async fn stop(&self) {
        self.stop_where(|_| true).await;
    }

    pub async fn stop_target(&self, target_id: &str) {
        self.stop_where(|active| active == target_id).await;
    }

    fn signal(&self, selected: impl Fn(&str) -> bool) -> Vec<String> {
        lock(&self.inner.jobs)
            .iter()
            .filter(|(_, active)| selected(&active.target_id))
            .map(|(id, active)| {
                active.cancel.send_replace(true);
                id.clone()
            })
            .collect()
    }

    async fn stop_where(&self, selected: impl Fn(&str) -> bool) {
        let ids = self.signal(selected);
        for id in ids {
            if let Err(error) = self.wait(&id, 5000).await {
                tracing::warn!(operation_id = %id, %error, "Could not confirm operation shutdown");
            }
        }
    }
    pub fn is_active(&self) -> bool {
        !lock(&self.inner.jobs).is_empty()
    }
}

async fn persist_finish(
    store: &Arc<Store>,
    id: &str,
    finish: impl Fn(&mut OperationRecord) + Send + Sync + 'static,
) -> Result<OperationRecord> {
    let finish = Arc::new(finish);
    let give_up = tokio::time::Instant::now() + FINISH_RETRY_LIMIT;
    let mut pause = FINISH_RETRY_FIRST;
    loop {
        let attempt = finish.clone();
        let error = match store
            .update(id.to_owned(), move |record| attempt(record))
            .await
        {
            Ok(record) => return Ok(record),
            Err(error) => error,
        };
        let forgotten = matches!(
            error.downcast_ref(),
            Some(rusqlite::Error::QueryReturnedNoRows)
        );
        if forgotten || tokio::time::Instant::now() >= give_up {
            return Err(error);
        }
        if pause == FINISH_RETRY_FIRST {
            tracing::warn!(operation_id = %id, %error, "Could not persist operation completion yet; trying again");
        }
        tokio::time::sleep(pause).await;
        pause = (pause * 2).min(FINISH_RETRY_MAX);
    }
}

async fn act(
    page: &Page,
    mut action: Action,
    options: ActionOptions,
    exploratory: bool,
) -> eoka::Result<eoka::ActionReceipt> {
    if let Action::Select { values, by, .. } = &mut action {
        if values.len() == 1 && *by == eoka::OptionMatch::Value {
            *by = eoka::OptionMatch::ValueOrLabel;
        }
    }
    let call = page.act(action).options(options);
    if exploratory {
        call.await
    } else {
        call.strict().await
    }
}

async fn answered(
    page: &Page,
    error: Error,
    expect: Option<&eoka::Expectation>,
    deadline: tokio::time::Instant,
    canceled: &mut watch::Receiver<bool>,
) -> eoka::Result<ActionReceipt> {
    let eoka::Detail::Action { receipt, .. } = error.detail() else {
        return Err(error);
    };
    let (Some(expect), false) = (expect, receipt.dispatch == DispatchState::NotSent) else {
        return Err(error);
    };
    let mut receipt = ActionReceipt::clone(receipt);
    let answer = async {
        while page.dialog().is_some() {
            tokio::time::sleep(DIALOG_POLL).await;
        }
        page.wait_until(expect.clone())
            .timeout(deadline.saturating_duration_since(tokio::time::Instant::now()))
            .await
    };
    let held = tokio::select! {
        biased;
        _ = canceled.changed() => return Err(error),
        held = tokio::time::timeout_at(deadline, answer) => held,
    };
    if !matches!(held, Ok(Ok(()))) {
        return Err(error);
    }
    receipt.outcome = ActionOutcome::VerifiedComplete;
    receipt.verification = serde_json::from_value(expect.kind().into()).ok();
    receipt.finished_at = std::time::SystemTime::now();
    receipt.elapsed = receipt
        .finished_at
        .duration_since(receipt.started_at)
        .unwrap_or(receipt.elapsed);
    Ok(receipt)
}

#[cfg(test)]
mod tests;

fn action_values(action: &Action) -> Vec<String> {
    match action {
        Action::Fill { value, .. } => vec![value.clone()],
        Action::Type { text, .. } => vec![text.clone()],
        _ => Vec::new(),
    }
}

fn failure_phase(description: &str) -> &'static str {
    if description.contains("preparation") {
        "preparation"
    } else if description.contains("queue admission") {
        "queue"
    } else if description.contains("input dispatch") {
        "dispatch"
    } else if description.contains("verification") {
        "verification"
    } else {
        "execution"
    }
}

fn diagnostic(
    error: &Error,
    sensitive: &[String],
    operation_id: &str,
) -> eoka_protocol::ErrorDetail {
    let (code, source) = match error.detail() {
        eoka::Detail::Action { cause, .. } => (error.code().as_str(), &**cause),
        _ => ("action_failed", error),
    };
    let description = source.to_string();
    let phase = failure_phase(&description);
    let plain = description
        .strip_prefix(&format!("{}: ", source.code()))
        .unwrap_or(&description);
    let message = redact(plain, sensitive);
    eoka_protocol::ErrorDetail::new(code, message.chars().take(8192).collect::<String>())
        .retryable(false)
        .context(eoka_protocol::ErrorContext {
            operation_id: Some(operation_id.to_owned()),
            phase: Some(phase.into()),
            ..Default::default()
        })
}

fn lost_browser(
    mut detail: eoka_protocol::ErrorDetail,
    error: &Error,
    transport_closed: bool,
) -> eoka_protocol::ErrorDetail {
    let cause = match error.detail() {
        eoka::Detail::Action { cause, .. } => &**cause,
        _ => error,
    };
    if transport_closed && cause.code() == eoka::ErrorCode::Transport {
        detail.code = BROWSER_LOST.as_str().into();
        detail.hint = Some(crate::state::BROWSER_LOST_HINT.into());
    }
    detail
}

fn is_lost(detail: &eoka_protocol::ErrorDetail) -> bool {
    detail.code == BROWSER_LOST.as_str()
}

fn unconfirmed(record: &mut OperationRecord, code: &str) {
    record.outcome = if record.dispatch_intent {
        ActionOutcome::OutcomeUnknown
    } else {
        ActionOutcome::NotDispatched
    };
    record.error_code = Some(code.into());
    if record.error.is_none() {
        record.error = Some(
            eoka_protocol::ErrorDetail::new(
                code,
                "Operation canceled; inspect dispatch evidence before further input",
            )
            .retryable(false),
        );
    }
}

const INTERRUPTED_INPUT_RELEASE: Duration = Duration::from_secs(5);
enum Proof {
    Verified { destination: Option<String> },
    Sent { tabs_before: Vec<String> },
}

async fn proof_of(
    receipt: &ActionReceipt,
    explored: Option<tokio::task::JoinHandle<Vec<String>>>,
) -> Option<Proof> {
    match (receipt.outcome, explored) {
        (ActionOutcome::VerifiedComplete, _) => Some(Proof::Verified {
            destination: receipt
                .destination_target_id
                .as_ref()
                .map(ToString::to_string),
        }),
        (ActionOutcome::OutcomeUnknown, Some(tabs_before))
            if receipt.dispatch == eoka::DispatchState::Acknowledged =>
        {
            Some(Proof::Sent {
                tabs_before: tabs_before.await.unwrap_or_default(),
            })
        }
        _ => None,
    }
}

pub(crate) async fn opened_tabs(page: Page, opener: String) -> Vec<String> {
    let targets: eoka::Result<serde_json::Value> = page
        .session()
        .transport()
        .send("Target.getTargets", &serde_json::json!({}))
        .await;
    let targets = targets.unwrap_or_default();
    targets["targetInfos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|target| target["type"] == "page" && target["openerId"] == opener.as_str())
        .filter_map(|target| target["targetId"].as_str().map(str::to_owned))
        .collect()
}

const LANDED_URL_LIMIT: Duration = Duration::from_millis(500);
const FRAME_ADDRESS_LIMIT: Duration = Duration::from_millis(2000);

async fn recorded_frames(page: &Page) -> Vec<eoka_protocol::FrameSummary> {
    match tokio::time::timeout(FRAME_ADDRESS_LIMIT, page.frames()).await {
        Ok(Ok(frames)) => frames
            .into_iter()
            .map(|frame| eoka_protocol::FrameSummary {
                id: frame.info.id.into(),
                url: frame.info.url,
                name: frame.info.name,
            })
            .collect(),
        _ => Vec::new(),
    }
}
const FRAME_PROBE: Duration = Duration::from_millis(1500);
const FRAME_PROBE_SCRIPT: &str = "(()=>Promise.race([new Promise(resolve=>requestAnimationFrame(()=>resolve(true))),new Promise(resolve=>setTimeout(()=>resolve(false),500))]).then(frame=>({frame,hidden:document.visibilityState==='hidden'})))()";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unpainted {
    Hidden,
    Visible,
}

fn awaited_frames(action: &str, error: &Error) -> bool {
    let source = match error.detail() {
        eoka::Detail::Action { cause, .. } => &**cause,
        _ => error,
    };
    matches!(
        action,
        "click" | "double_click" | "hover" | "drag" | "scroll_into_view"
    ) && source.receipt().is_none()
        && source.code() == eoka::ErrorCode::Timeout
        && source
            .message()
            .starts_with("Action deadline exceeded during preparation")
}

async fn frames_stalled(page: &Page) -> Option<Unpainted> {
    let probed = tokio::time::timeout(
        FRAME_PROBE,
        page.eval::<serde_json::Value>(FRAME_PROBE_SCRIPT),
    )
    .await
    .ok()?
    .ok()?;
    if probed["frame"] != false {
        return None;
    }
    Some(if probed["hidden"] == true {
        Unpainted::Hidden
    } else {
        Unpainted::Visible
    })
}

fn unready_target(mut detail: eoka_protocol::ErrorDetail) -> eoka_protocol::ErrorDetail {
    let Some(reason) = detail
        .message
        .strip_prefix("Action deadline exceeded during preparation: target ")
    else {
        return detail;
    };
    let hint = if reason.starts_with("covered") {
        "Close or dismiss what covers the target, such as a cookie banner or dialog, then repeat the action."
    } else if reason.starts_with("disabled") {
        "The page keeps this control disabled, so do first what enables it, such as filling the required fields, then repeat the action."
    } else if reason.starts_with("readonly") {
        "The page does not let this field be typed into; use the control that sets it, such as a picker or an edit button."
    } else if reason.starts_with("hidden") {
        "The target is not visible: act on its visible label, or open the menu, tab or section that holds it first."
    } else {
        return detail;
    };
    detail.hint = Some(hint.to_owned());
    detail
}

fn seen_as_part(seen: &str, expect: &eoka::Expectation) -> bool {
    let (subject, wanted) = match expect {
        eoka::Expectation::All { conditions } => {
            return conditions
                .iter()
                .any(|condition| seen_as_part(seen, condition));
        }
        eoka::Expectation::Text {
            target,
            value,
            matching: eoka::TextMatch::Exact,
        } => {
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            let quoted = format!("{value:?}");
            let inner = quoted.trim_start_matches('"');
            let inner = inner.strip_suffix('"').unwrap_or(inner);
            (format!("{target} text was "), inner.to_owned())
        }
        eoka::Expectation::Url {
            value,
            matching: eoka::TextMatch::Exact,
        } => ("the URL was ".to_owned(), value.clone()),
        _ => return false,
    };
    !wanted.is_empty()
        && seen
            .strip_prefix(&subject)
            .is_some_and(|actual| actual.contains(&wanted))
}

fn partial_match(
    mut detail: eoka_protocol::ErrorDetail,
    error: &Error,
    expect: Option<&eoka::Expectation>,
) -> eoka_protocol::ErrorDetail {
    let source = match error.detail() {
        eoka::Detail::Action { cause, .. } => cause.to_string(),
        _ => error.to_string(),
    };
    let seen = source.split_once("; last seen: ").map(|(_, seen)| seen);
    if let (Some(seen), Some(expect)) = (seen, expect) {
        if seen_as_part(seen, expect) {
            detail.message.push_str(
                ", which contains the expected value but does not equal it; \"contains\":true in the expectation accepts that",
            );
            detail.hint = Some(
                "The action was sent, so do not repeat it. Read the page to confirm the result, and expect with \"contains\":true next time."
                    .to_owned(),
            );
        }
    }
    detail
}

fn without_frames(
    mut detail: eoka_protocol::ErrorDetail,
    action: &str,
    unpainted: Option<Unpainted>,
) -> eoka_protocol::ErrorDetail {
    let Some(unpainted) = unpainted else {
        return detail;
    };
    let (page, hint) = match unpainted {
        Unpainted::Hidden => (
            "the tab is hidden (document.visibilityState is hidden) and ran no animation frame",
            "Bring this tab to the front, or act on the tab that is in front, then repeat the action.",
        ),
        Unpainted::Visible => (
            "the page ran no animation frame",
            "The page is not rendering; check that it is not frozen, then repeat the action.",
        ),
    };
    detail.message = format!(
        "{}: {page}, and a {} waits one animation frame to confirm its target has stopped moving",
        detail.message,
        action.replace('_', " ")
    );
    detail.hint = Some(hint.to_owned());
    detail
}

fn interruption(
    dialog: &Blocker,
    action: &str,
    operation_id: &str,
    dispatched: bool,
) -> eoka_protocol::ErrorDetail {
    let remedy = dialog.remedy(&blockers::Remedies::new(None));
    let (consequence, hint, status) = if dispatched {
        (
            format!("It opened after the {action} input was dispatched: the input was sent to the page once and is not repeated, and the {action} stopped waiting for its result."),
            format!("{remedy} Do not repeat the {action} blindly: its page effects may already have happened."),
            eoka_protocol::ActionStatus::MayHaveExecuted,
        )
    } else {
        (
            format!("It opened before the {action} input was dispatched, so nothing was sent to the page."),
            remedy,
            eoka_protocol::ActionStatus::NotAttempted,
        )
    };
    eoka_protocol::ErrorDetail::new(
        dialog.code(),
        format!("{}. {consequence}", dialog.describe()),
    )
    .retryable(false)
    .hint(hint)
    .context(eoka_protocol::ErrorContext {
        operation_id: Some(operation_id.to_owned()),
        phase: Some("execution".into()),
        action_status: Some(status),
        ..Default::default()
    })
}

fn interrupted_receipt(record: &OperationRecord) -> Option<ActionReceipt> {
    let finished_at_ms = record.finished_at_ms.unwrap_or_else(timestamp);
    let dispatch = if record.dispatch_intent {
        DispatchState::MayHaveBeenSent
    } else {
        DispatchState::NotSent
    };
    serde_json::from_value(serde_json::json!({
        "destination_target_id": null,
        "started_at_ms": record.started_at_ms,
        "finished_at_ms": finished_at_ms,
        "download_guid": null,
        "action": record.action,
        "target_id": record.target_id,
        "outcome": record.outcome,
        "dispatch": dispatch,
        "preparation_may_have_executed": record.preparation_intent || record.dispatch_intent,
        "verification": null,
        "elapsed_ms": finished_at_ms.saturating_sub(record.started_at_ms),
        "already_satisfied": false,
        "cleanup_pending": record.dispatch_intent,
        "effect": null,
    }))
    .inspect_err(|error| tracing::error!(%error, "Could not rebuild an interrupted receipt"))
    .ok()
}

const REDACTED: &str = "[redacted]";

fn word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn echoed_forms(value: &str) -> Vec<String> {
    let mut forms = vec![value.to_owned()];
    let escaped = serde_json::to_string(value)
        .ok()
        .and_then(|quoted| Some(quoted.get(1..quoted.len().checked_sub(1)?)?.to_owned()));
    if let Some(escaped) = escaped.filter(|escaped| escaped != value) {
        forms.push(escaped);
    }
    forms
}

#[expect(
    clippy::string_slice,
    reason = "indices come from find and char boundaries"
)]
fn redact_standalone(message: &str, value: &str) -> String {
    let mut redacted = String::with_capacity(message.len());
    let mut rest = 0;
    let mut search = 0;
    while let Some(found) = message[search..].find(value) {
        let start = search + found;
        let end = start + value.len();
        let embedded = message[..start]
            .chars()
            .next_back()
            .is_some_and(word_character)
            || message[end..].chars().next().is_some_and(word_character);
        if embedded {
            search = start + message[start..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        redacted.push_str(&message[rest..start]);
        redacted.push_str(REDACTED);
        rest = end;
        search = end;
    }
    redacted.push_str(&message[rest..]);
    redacted
}

pub(crate) fn redact(message: &str, sensitive: &[String]) -> String {
    sensitive
        .iter()
        .filter(|value| !value.is_empty())
        .flat_map(|value| echoed_forms(value))
        .fold(message.to_owned(), |message, form| {
            redact_standalone(&message, &form)
        })
}

fn navigates(action: &Action) -> bool {
    matches!(action, Action::Navigate { .. } | Action::History { .. })
}

fn navigation_unanswered(result: Option<&eoka::Result<ActionReceipt>>, dispatched: bool) -> bool {
    match result {
        None => dispatched,
        Some(Err(error)) => error
            .receipt()
            .is_some_and(|receipt| receipt.dispatch == DispatchState::MayHaveBeenSent),
        Some(_) => false,
    }
}

const NAVIGATION_ABANDON_DEADLINE: Duration = Duration::from_secs(2);

pub(crate) async fn abandon_navigation(page: &Page) {
    let stopped = tokio::time::timeout(
        NAVIGATION_ABANDON_DEADLINE,
        page.session()
            .send::<_, serde_json::Value>("Page.stopLoading", &serde_json::json!({})),
    )
    .await;
    match stopped {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => {
            tracing::warn!(target_id = %page.target_id(), %error, "Could not stop an unanswered navigation");
        }
        Err(_) => {
            tracing::warn!(
                target_id = %page.target_id(),
                "Stopping an unanswered navigation exceeded its deadline"
            );
        }
    }
}
