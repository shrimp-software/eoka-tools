use super::*;
use futures_util::stream::{FuturesOrdered, StreamExt};

const CONCURRENT_ANSWERS: usize = 64;
const CONCURRENT_BODY_BYTES: u32 = 512 * 1024;
const WORKER_SETTLE: std::time::Duration = std::time::Duration::from_secs(5);

impl Engine {
    pub(super) async fn disable_fetch_sessions(&mut self, sessions: &[CdpSession]) {
        if sessions.is_empty() {
            return;
        }
        for session in sessions {
            let session_id = session.session_id();
            if let Some(routed) = self.fetch_sessions.get_mut(session_id.as_str()) {
                routed.patterns = None;
                routed.has_route = false;
            }
            session.transport().remove_request_route(session_id);
        }
        self.settle_fetch_worker().await;
        futures_util::future::join_all(sessions.iter().map(|session| {
            session
                .transport()
                .set_request_interception(session.session_id(), None)
        }))
        .await;
        for session in sessions {
            self.fetch_sessions.remove(session.session_id().as_str());
        }
        if self.fetch_sessions.is_empty() {
            self.stop_fetch_worker().await;
        }
    }

    pub(super) async fn disable_all_fetch_sessions(&mut self) {
        let sessions: Vec<CdpSession> = self
            .fetch_sessions
            .values()
            .map(|routed| routed.session.clone())
            .collect();
        self.disable_fetch_sessions(&sessions).await;
        self.stop_fetch_worker().await;
    }

    async fn stop_fetch_worker(&mut self) {
        self.intercept.enabled = false;
        if let Some(worker) = self.fetch_worker.take() {
            worker.stop().await;
        }
    }

    pub(super) async fn settle_fetch_worker(&self) -> bool {
        self.fetch_settler().settle().await
    }

    pub(super) fn fetch_settler(&self) -> FetchSettler {
        self.fetch_worker
            .as_ref()
            .map_or(FetchSettler(None), FetchWorker::settler)
    }

    #[expect(clippy::unwrap_used, reason = "the worker is started just above")]
    pub(super) async fn sync_fetch_interception(&mut self) -> Result<(), ServerError> {
        if self.intercept.is_empty() {
            self.disable_all_fetch_sessions().await;
            return Ok(());
        }

        self.ensure_browser().await?;
        let current = self.require_tab()?.page.session().clone();
        let mut sessions = vec![current.clone()];
        sessions.extend(
            self.open_pages()
                .iter()
                .map(|page| page.session().clone())
                .filter(|session| session.session_id() != current.session_id()),
        );
        let stale: Vec<CdpSession> = self
            .fetch_sessions
            .iter()
            .filter(|(id, _)| {
                !sessions
                    .iter()
                    .any(|session| session.session_id() == id.as_str())
            })
            .map(|(_, routed)| routed.session.clone())
            .collect();
        self.disable_fetch_sessions(&stale).await;
        if self.fetch_worker.is_none() {
            for routed in self.fetch_sessions.values() {
                routed
                    .session
                    .transport()
                    .remove_request_route(routed.session.session_id());
            }
            self.fetch_sessions.clear();
            self.fetch_worker = Some(FetchWorker::spawn(FetchContext {
                transport: current.transport().clone(),
                failures: self.fetch_dropped.clone(),
                intercept: self.intercept.shared(),
            }));
        }
        let patterns = self.intercept.fetch_patterns();
        let sender = self.fetch_worker.as_ref().unwrap().sender.clone();
        let (current, others) = sessions.split_at(1);
        let failed = self.route_fetch(current, &patterns, &sender).await;
        if let Some((_, error)) = failed.into_iter().next() {
            self.intercept.enabled = false;
            return Err(error);
        }
        let failed = self.route_fetch(others, &patterns, &sender).await;
        let failed: Vec<CdpSession> = failed.into_iter().map(|(session, _)| session).collect();
        self.disable_fetch_sessions(&failed).await;
        self.intercept.enabled = true;
        Ok(())
    }

    async fn route_fetch(
        &mut self,
        sessions: &[CdpSession],
        patterns: &[Value],
        sender: &tokio::sync::mpsc::Sender<RequestPause>,
    ) -> Vec<(CdpSession, ServerError)> {
        let mut failed = Vec::new();
        let mut outdated = Vec::new();
        for session in sessions {
            let session_id = session.session_id();
            let known = self.fetch_sessions.get_mut(session_id.as_str());
            if let Some(routed) = known.filter(|routed| routed.has_route) {
                if routed.patterns.as_deref() == Some(patterns) {
                    continue;
                }
                routed.patterns = None;
            } else {
                if let Err(error) = session.transport().install_request_route(
                    session_id,
                    sender.clone(),
                    self.fetch_dropped.clone(),
                ) {
                    failed.push((session.clone(), error.into()));
                    continue;
                }
                self.fetch_sessions.insert(
                    session_id.to_string(),
                    RoutedSession {
                        session: session.clone(),
                        patterns: None,
                        has_route: true,
                    },
                );
            }
            outdated.push(session);
        }
        let enabled = futures_util::future::join_all(outdated.iter().map(|session| {
            session
                .transport()
                .set_request_interception(session.session_id(), Some(patterns.to_vec()))
        }))
        .await;
        for (session, enabled) in outdated.into_iter().zip(enabled) {
            let session_id = session.session_id();
            if let Err(error) = enabled {
                session.transport().remove_request_route(session_id);
                self.fetch_sessions.remove(session_id.as_str());
                failed.push((session.clone(), error.into()));
            } else if let Some(routed) = self.fetch_sessions.get_mut(session_id.as_str()) {
                routed.patterns = Some(patterns.to_vec());
            }
        }
        failed
    }

    #[cfg(feature = "datadome")]
    pub(super) fn fetch_interception_healthy(&self) -> bool {
        self.intercept.is_empty()
            || (self.intercept.enabled
                && self.fetch_worker.is_some()
                && !self.fetch_sessions.is_empty())
    }
}

pub(super) struct RoutedSession {
    session: CdpSession,
    patterns: Option<Vec<Value>>,
    has_route: bool,
}

#[derive(Clone)]
pub(super) struct FetchContext {
    pub(super) transport: std::sync::Arc<eoka::cdp::Transport>,
    pub(super) failures: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub(super) intercept: SharedIntercept,
}

impl FetchContext {
    fn count_failure(&self) {
        self.failures
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

type SettleRequest = tokio::sync::oneshot::Sender<()>;

pub(super) struct FetchSettler(
    Option<(
        tokio::sync::mpsc::UnboundedSender<SettleRequest>,
        FetchContext,
    )>,
);

impl FetchSettler {
    pub(super) async fn settle(&self) -> bool {
        let Some((control, context)) = &self.0 else {
            return true;
        };
        let (ack, settled) = tokio::sync::oneshot::channel();
        let confirmed = control.send(ack).is_ok()
            && matches!(
                tokio::time::timeout(WORKER_SETTLE, settled).await,
                Ok(Ok(()))
            );
        if !confirmed {
            context.count_failure();
        }
        confirmed
    }
}

pub(super) struct FetchWorker {
    pub(super) sender: tokio::sync::mpsc::Sender<RequestPause>,
    control: tokio::sync::mpsc::UnboundedSender<SettleRequest>,
    join: tokio::task::JoinHandle<FetchQueue>,
    context: FetchContext,
}

impl FetchWorker {
    pub(super) fn spawn(context: FetchContext) -> Self {
        let (sender, receiver) = tokio::sync::mpsc::channel(256);
        let (control, settles) = tokio::sync::mpsc::unbounded_channel();
        let queue = FetchQueue {
            receiver,
            context: context.clone(),
        };
        let join = tokio::spawn(run_fetch_worker(queue, settles));
        Self {
            sender,
            control,
            join,
            context,
        }
    }

    pub(super) fn settler(&self) -> FetchSettler {
        FetchSettler(Some((self.control.clone(), self.context.clone())))
    }

    pub(super) async fn stop(self) {
        let Self {
            sender,
            control,
            mut join,
            context,
        } = self;
        drop(sender);
        drop(control);
        if !matches!(
            tokio::time::timeout(WORKER_SETTLE, &mut join).await,
            Ok(Ok(_))
        ) {
            context.count_failure();
        }
    }
}

pub(super) async fn run_fetch_worker(
    mut queue: FetchQueue,
    mut settles: tokio::sync::mpsc::UnboundedReceiver<SettleRequest>,
) -> FetchQueue {
    let mut answers = Answers::new(queue.context.clone());
    loop {
        tokio::select! {
            biased;
            settle = settles.recv() => match settle {
                Some(ack) => {
                    answers.settle(&mut queue.receiver).await;
                    let _ = ack.send(());
                }
                None => break,
            },
            () = answers.record_next(), if !answers.is_empty() => {}
            event = queue.receiver.recv(), if answers.have_room() => match event {
                Some(event) => answers.admit(event).await,
                None => break,
            },
        }
    }
    answers.settle(&mut queue.receiver).await;
    queue
}

type Answer = futures_util::future::BoxFuture<'static, Option<InterceptLogRecord>>;

struct Answers {
    context: FetchContext,
    in_arrival_order: FuturesOrdered<Answer>,
    body_bytes: std::sync::Arc<tokio::sync::Semaphore>,
}

impl Answers {
    fn new(context: FetchContext) -> Self {
        Self {
            context,
            in_arrival_order: FuturesOrdered::new(),
            body_bytes: std::sync::Arc::new(tokio::sync::Semaphore::new(
                CONCURRENT_BODY_BYTES as usize,
            )),
        }
    }

    fn is_empty(&self) -> bool {
        self.in_arrival_order.is_empty()
    }

    fn have_room(&self) -> bool {
        self.in_arrival_order.len() < CONCURRENT_ANSWERS
    }

    async fn record_next(&mut self) {
        if let Some(Some(log)) = self.in_arrival_order.next().await {
            self.context.intercept.record(log);
        }
    }

    async fn admit(&mut self, event: RequestPause) {
        let owner = FetchPauseOwner {
            event: Some(event),
            context: self.context.clone(),
            dispatch: CommandDispatch::new(),
        };
        let mut prepared = std::pin::pin!(prepare_fetch_pause(owner, self.body_bytes.clone()));
        let prepared = loop {
            tokio::select! {
                biased;
                prepared = &mut prepared => break prepared,
                () = self.record_next(), if !self.is_empty() => {}
            }
        };
        self.in_arrival_order
            .push_back(Box::pin(answer_fetch_pause(prepared)));
    }

    async fn settle(&mut self, receiver: &mut tokio::sync::mpsc::Receiver<RequestPause>) {
        for _ in 0..receiver.len() {
            while !self.have_room() {
                self.record_next().await;
            }
            let Ok(event) = receiver.try_recv() else {
                break;
            };
            self.admit(event).await;
        }
        while !self.is_empty() {
            self.record_next().await;
        }
    }
}

pub(super) struct FetchQueue {
    pub(super) receiver: tokio::sync::mpsc::Receiver<RequestPause>,
    pub(super) context: FetchContext,
}

fn hand_off_fetch_pause(event: RequestPause, context: FetchContext) {
    context.count_failure();
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            continue_fetch_pause(&context, &event, &CommandDispatch::new()).await;
        });
    }
}

impl Drop for FetchQueue {
    fn drop(&mut self) {
        self.receiver.close();
        while let Ok(event) = self.receiver.try_recv() {
            hand_off_fetch_pause(event, self.context.clone());
        }
    }
}

pub(super) struct FetchPauseOwner {
    pub(super) event: Option<RequestPause>,
    pub(super) context: FetchContext,
    pub(super) dispatch: CommandDispatch,
}

impl Drop for FetchPauseOwner {
    fn drop(&mut self) {
        if let Some(event) = self.event.take() {
            if self.dispatch.may_have_been_sent() {
                self.context.count_failure();
                return;
            }
            hand_off_fetch_pause(event, self.context.clone());
        }
    }
}

struct MockedBody {
    bytes: Vec<u8>,
    status: u16,
    content_type: &'static str,
    _reserved: Option<tokio::sync::OwnedSemaphorePermit>,
}

enum Resolution {
    Continue,
    ContinueAfterReadFailure,
    Respond(MockedBody),
}

struct PreparedPause {
    owner: FetchPauseOwner,
    resolution: Resolution,
    log: Option<InterceptLogRecord>,
    capture_failed: bool,
}

#[expect(
    clippy::unwrap_used,
    reason = "the owner holds its event until answered"
)]
async fn prepare_fetch_pause(
    owner: FetchPauseOwner,
    body_bytes: std::sync::Arc<tokio::sync::Semaphore>,
) -> PreparedPause {
    let context = &owner.context;
    let event = owner.event.as_ref().unwrap();
    let params = &event.params;
    let req_field = |name: &str| -> Option<String> {
        params.get("request")?.get(name)?.as_str().map(String::from)
    };
    let url = req_field("url").unwrap_or_default();
    let Some(rule) = context.intercept.matching_rule(&url) else {
        return PreparedPause {
            owner,
            resolution: Resolution::Continue,
            log: None,
            capture_failed: false,
        };
    };
    let method = req_field("method").unwrap_or_else(|| "GET".to_string());
    let post_data = req_field("postData");

    let mut capture_failed = false;
    if let Some(ref path) = rule.capture_path {
        let body = json!({
            "url": &url,
            "method": &method,
            "postData": &post_data,
            "headers": params.get("request").and_then(|r| r.get("headers")),
        });
        if intercept_files::capture(path, body).await.is_err() {
            context.count_failure();
            capture_failed = true;
            eprintln!("[eoka] interception capture failed");
        }
    }

    let resolution = match rule.respond_path {
        None => Resolution::Continue,
        Some(ref path) => {
            if let Ok(bytes) = intercept_files::read(path).await {
                let weight = u32::try_from(bytes.len())
                    .unwrap_or(u32::MAX)
                    .min(CONCURRENT_BODY_BYTES);
                Resolution::Respond(MockedBody {
                    _reserved: body_bytes.acquire_many_owned(weight).await.ok(),
                    bytes,
                    status: rule.respond_status,
                    content_type: content_type(path),
                })
            } else {
                context.count_failure();
                Resolution::ContinueAfterReadFailure
            }
        }
    };

    let log = InterceptLogRecord {
        rule_id: rule.id,
        url,
        method,
        has_body: post_data.is_some(),
        action: String::new(),
        session_id: Some(event.session_id.to_string()),
        network_id: params
            .get("networkId")
            .and_then(Value::as_str)
            .map(str::to_string),
        network_entry_id: None,
    };
    PreparedPause {
        owner,
        resolution,
        log: Some(log),
        capture_failed,
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "the owner holds its event until answered"
)]
async fn answer_fetch_pause(prepared: PreparedPause) -> Option<InterceptLogRecord> {
    let PreparedPause {
        mut owner,
        resolution,
        log,
        capture_failed,
    } = prepared;
    let event = owner.event.as_ref().unwrap();
    let action = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        resolve_fetch_pause(&owner.context, event, &owner.dispatch, resolution),
    )
    .await;
    if action.is_err() {
        owner.context.count_failure();
    }
    if !owner.dispatch.may_have_been_sent() {
        owner.dispatch = CommandDispatch::new();
        continue_fetch_pause(&owner.context, event, &owner.dispatch).await;
    }
    owner.event.take();
    let action = action.ok()?;
    log.map(|log| InterceptLogRecord {
        action: if capture_failed {
            format!("{action}; capture failed")
        } else {
            action.to_string()
        },
        ..log
    })
}

async fn resolve_fetch_pause(
    context: &FetchContext,
    event: &RequestPause,
    dispatch: &CommandDispatch,
    resolution: Resolution,
) -> &'static str {
    match resolution {
        Resolution::Continue => {
            if continue_fetch_pause(context, event, dispatch).await {
                "continued"
            } else {
                "continuation failed"
            }
        }
        Resolution::ContinueAfterReadFailure => {
            if continue_fetch_pause(context, event, dispatch).await {
                "continued (response read failed)"
            } else {
                "continuation and response read failed"
            }
        }
        Resolution::Respond(body) => {
            let fulfilled = context
                .transport
                .send_to_session_with_dispatch::<_, serde_json::Value>(
                    &event.session_id,
                    "Fetch.fulfillRequest",
                    &json!({
                        "requestId": event.params["requestId"],
                        "responseCode": body.status,
                        "responseHeaders": [{"name": "Content-Type", "value": body.content_type}],
                        "body": base64::engine::general_purpose::STANDARD.encode(&body.bytes),
                    }),
                    dispatch,
                )
                .await;
            if fulfilled.is_err() {
                context.count_failure();
                "response unconfirmed"
            } else {
                "responded"
            }
        }
    }
}

pub(super) async fn continue_fetch_pause(
    context: &FetchContext,
    event: &RequestPause,
    dispatch: &CommandDispatch,
) -> bool {
    let confirmed = matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            event.continue_request_with_dispatch(&context.transport, dispatch)
        )
        .await,
        Ok(Ok(()))
    );
    if !confirmed {
        context.count_failure();
    }
    confirmed
}

fn content_type(path: &std::path::Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("json") => "application/json",
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("txt") => "text/plain; charset=utf-8",
        Some("csv") => "text/csv",
        Some("xml") => "application/xml",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod content_type_tests {
    #[test]
    fn mocked_responses_are_typed_by_extension() {
        let typed = |name: &str| super::content_type(std::path::Path::new(name));
        assert_eq!(typed("/tmp/mock.JSON"), "application/json");
        assert_eq!(typed("page.html"), "text/html; charset=utf-8");
        assert_eq!(typed("blob"), "application/octet-stream");
    }
}
