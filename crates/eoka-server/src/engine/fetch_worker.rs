use super::*;

const WORKER_SETTLE: std::time::Duration = std::time::Duration::from_secs(5);

impl Engine {
    pub(super) async fn disable_fetch_session(&mut self, session: &CdpSession) {
        let session_id = session.session_id().to_string();
        session
            .transport()
            .remove_request_route(&eoka::SessionId::from(&session_id));
        self.settle_fetch_worker().await;
        let _ = session
            .transport()
            .set_request_interception(&eoka::SessionId::from(&session_id), None)
            .await;
        self.fetch_sessions.remove(&session_id);
        if self.fetch_sessions.is_empty() {
            self.stop_fetch_worker().await;
        }
    }

    pub(super) async fn disable_stale_fetch_sessions(&mut self, keep_session_id: Option<&str>) {
        let stale: Vec<CdpSession> = self
            .fetch_sessions
            .iter()
            .filter(|(id, _)| Some(id.as_str()) != keep_session_id)
            .map(|(_, session)| session.clone())
            .collect();

        for session in stale {
            self.disable_fetch_session(&session).await;
        }
    }

    pub(super) async fn disable_all_fetch_sessions(&mut self) {
        self.disable_stale_fetch_sessions(None).await;
        self.fetch_sessions.clear();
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
            .map(|(_, session)| session.clone())
            .collect();
        for session in stale {
            self.disable_fetch_session(&session).await;
        }
        if self.fetch_worker.is_none() {
            for existing in self.fetch_sessions.values() {
                existing
                    .transport()
                    .remove_request_route(existing.session_id());
            }
            self.fetch_sessions.clear();
            self.fetch_worker = Some(FetchWorker::spawn(FetchContext {
                transport: current.transport().clone(),
                failures: self.fetch_dropped.clone(),
                intercept: self.intercept.shared(),
            }));
        }
        let patterns = self
            .intercept
            .fetch_patterns_json()
            .as_array()
            .cloned()
            .unwrap_or_default();
        let sender = self.fetch_worker.as_ref().unwrap().sender.clone();
        if let Err(error) = self
            .enable_fetch_session(&current, &patterns, &sender)
            .await
        {
            self.intercept.enabled = false;
            return Err(error);
        }
        for session in &sessions[1..] {
            if self
                .enable_fetch_session(session, &patterns, &sender)
                .await
                .is_err()
            {
                self.disable_fetch_session(session).await;
            }
        }
        self.intercept.enabled = true;
        Ok(())
    }

    async fn enable_fetch_session(
        &mut self,
        session: &CdpSession,
        patterns: &[Value],
        sender: &tokio::sync::mpsc::Sender<RequestPause>,
    ) -> Result<(), ServerError> {
        let session_id = session.session_id().to_string();
        if !self.fetch_sessions.contains_key(&session_id) {
            session.transport().install_request_route(
                &eoka::SessionId::from(&session_id),
                sender.clone(),
                self.fetch_dropped.clone(),
            )?;
        }
        if let Err(error) = session
            .transport()
            .set_request_interception(&eoka::SessionId::from(&session_id), Some(patterns.to_vec()))
            .await
        {
            session
                .transport()
                .remove_request_route(&eoka::SessionId::from(&session_id));
            self.fetch_sessions.remove(&session_id);
            return Err(error.into());
        }
        self.fetch_sessions.insert(session_id, session.clone());
        Ok(())
    }

    #[cfg(feature = "datadome")]
    pub(super) fn fetch_interception_healthy(&self) -> bool {
        self.intercept.is_empty()
            || (self.intercept.enabled
                && self.fetch_worker.is_some()
                && !self.fetch_sessions.is_empty())
    }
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
            transport: context.transport.clone(),
            failures: context.failures.clone(),
        };
        let join = tokio::spawn(run_fetch_worker(queue, context.clone(), settles));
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
    context: FetchContext,
    mut settles: tokio::sync::mpsc::UnboundedReceiver<SettleRequest>,
) -> FetchQueue {
    loop {
        tokio::select! {
            biased;
            settle = settles.recv() => match settle {
                Some(ack) => {
                    drain_fetch_receiver(&mut queue, &context).await;
                    let _ = ack.send(());
                }
                None => break,
            },
            event = queue.receiver.recv() => match event {
                Some(event) => {
                    process_owned_fetch_pause(FetchPauseOwner {
                        event: Some(event),
                        context: context.clone(),
                        dispatch: CommandDispatch::new(),
                    })
                    .await;
                }
                None => break,
            },
        }
    }
    drain_fetch_receiver(&mut queue, &context).await;
    queue
}

pub(super) struct FetchQueue {
    pub(super) receiver: tokio::sync::mpsc::Receiver<RequestPause>,
    pub(super) transport: std::sync::Arc<eoka::cdp::Transport>,
    pub(super) failures: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

pub(super) fn hand_off_fetch_pause(
    event: RequestPause,
    transport: std::sync::Arc<eoka::cdp::Transport>,
    failures: std::sync::Arc<std::sync::atomic::AtomicU64>,
) {
    failures.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            let context = FetchContext {
                transport,
                failures,
                intercept: SharedIntercept::default(),
            };
            continue_fetch_pause(&context, &event, &CommandDispatch::new()).await;
        });
    }
}

impl Drop for FetchQueue {
    fn drop(&mut self) {
        self.receiver.close();
        while let Ok(event) = self.receiver.try_recv() {
            hand_off_fetch_pause(event, self.transport.clone(), self.failures.clone());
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
            hand_off_fetch_pause(
                event,
                self.context.transport.clone(),
                self.context.failures.clone(),
            );
        }
    }
}

#[expect(clippy::unwrap_used, reason = "the owner holds its event while queued")]
pub(super) async fn process_owned_fetch_pause(mut owner: FetchPauseOwner) {
    let log = if let Ok(log) = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        process_fetch_paused_event(
            &owner.context,
            owner.event.as_ref().unwrap(),
            &owner.dispatch,
        ),
    )
    .await
    {
        log
    } else {
        owner.context.count_failure();
        None
    };
    if !owner.dispatch.may_have_been_sent() {
        owner.dispatch = CommandDispatch::new();
        continue_fetch_pause(
            &owner.context,
            owner.event.as_ref().unwrap(),
            &owner.dispatch,
        )
        .await;
    }
    owner.event.take();
    if let Some(log) = log {
        owner.context.intercept.record(log);
    }
}

pub(super) async fn drain_fetch_receiver(queue: &mut FetchQueue, context: &FetchContext) {
    let mut batch = tokio::task::JoinSet::new();
    for _ in 0..queue.receiver.len() {
        let Ok(event) = queue.receiver.try_recv() else {
            break;
        };
        batch.spawn(process_owned_fetch_pause(FetchPauseOwner {
            event: Some(event),
            context: context.clone(),
            dispatch: CommandDispatch::new(),
        }));
    }
    while let Some(result) = batch.join_next().await {
        if result.is_err() {
            context.count_failure();
        }
    }
}

pub(super) async fn process_fetch_paused_event(
    context: &FetchContext,
    event: &RequestPause,
    dispatch: &CommandDispatch,
) -> Option<InterceptLogEntry> {
    let params = &event.params;
    let request_id = params
        .get("requestId")
        .and_then(|v| v.as_str())?
        .to_string();
    let req_field = |name: &str| -> Option<String> {
        params.get("request")?.get(name)?.as_str().map(String::from)
    };
    let url = req_field("url").unwrap_or_default();
    let method = req_field("method").unwrap_or_else(|| "GET".to_string());
    let post_data = req_field("postData");
    let network_id = params
        .get("networkId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let session_id = event.session_id.to_string();

    let Some(rule) = context.intercept.matching_rule(&url) else {
        continue_fetch_pause(context, event, dispatch).await;
        return None;
    };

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

    let action = if let Some(ref path) = rule.respond_path {
        if let Ok(body) = intercept_files::read(path).await {
            let fulfilled = context
                .transport
                .send_to_session_with_dispatch::<_, serde_json::Value>(
                    &eoka::SessionId::from(&session_id),
                    "Fetch.fulfillRequest",
                    &json!({
                        "requestId": request_id,
                        "responseCode": rule.respond_status,
                        "responseHeaders": [{"name": "Content-Type", "value": content_type(path)}],
                        "body": base64::engine::general_purpose::STANDARD
                            .encode(&body),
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
        } else {
            context.count_failure();
            if continue_fetch_pause(context, event, dispatch).await {
                "continued (response read failed)"
            } else {
                "continuation and response read failed"
            }
        }
    } else {
        if continue_fetch_pause(context, event, dispatch).await {
            "continued"
        } else {
            "continuation failed"
        }
    };

    Some(InterceptLogEntry {
        rule_id: rule.id,
        url,
        method,
        has_body: post_data.is_some(),
        action: if capture_failed {
            format!("{action}; capture failed")
        } else {
            action.to_string()
        },
        session_id: Some(session_id),
        network_id,
        network_entry_id: None,
    })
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
