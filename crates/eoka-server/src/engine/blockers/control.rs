use super::*;
use futures_util::future::BoxFuture;

pub enum Stop {
    Blocked(Blocker),
    Unresponsive(Duration),
    Frozen,
    Silent,
}

impl Stop {
    pub fn blocker(&self) -> Option<&Blocker> {
        match self {
            Stop::Blocked(blocker) => Some(blocker),
            Stop::Unresponsive(_) | Stop::Frozen | Stop::Silent => None,
        }
    }

    pub fn detail(&self, remedies: &Remedies<'_>, command: &str, stage: Stage) -> ErrorDetail {
        match self {
            Stop::Blocked(blocker) => blocker.detail(remedies, command, stage),
            Stop::Unresponsive(limit) => stalled(
                remedies,
                format!(
                    "`{command}` got no answer from the page within {} s.",
                    limit.as_secs()
                ),
            ),
            Stop::Frozen => stalled(
                remedies,
                format!("`{command}` timed out and the page does not answer a liveness probe."),
            ),
            Stop::Silent => silent(command),
        }
    }
}

pub fn admit<'a>(
    operations: &'a crate::operations::OperationManager,
    page: &'a Page,
    policy: Policy,
) -> BoxFuture<'a, Option<Blocker>> {
    Box::pin(async move {
        watch(page);
        if policy == Policy::Free {
            return None;
        }
        match confirmed(page, grace(policy == Policy::Navigate)).await? {
            Blocker::Navigation(_) if policy == Policy::Navigate => {
                supersede_navigation(operations, page).await;
                None
            }
            Blocker::Navigation(_) if matches!(policy, Policy::Wait | Policy::Capture) => None,
            blocker => Some(blocker),
        }
    })
}

pub async fn race<T>(
    page: &Page,
    policy: Policy,
    limit: Option<Duration>,
    interruptible: bool,
    work: impl Future<Output = T>,
) -> Result<T, Stop> {
    let deadline = async {
        match limit {
            Some(limit) => tokio::time::sleep(limit).await,
            None => std::future::pending().await,
        }
    };
    let interruption = async {
        if interruptible {
            interrupted(page, policy != Policy::Wait).await
        } else {
            std::future::pending().await
        }
    };
    tokio::select! {
        biased;
        finished = work => Ok(finished),
        blocker = interruption => Err(Stop::Blocked(blocker)),
        () = deadline => Err(match current(page) {
            Some(blocker) => Stop::Blocked(blocker),
            None => Stop::Unresponsive(limit.unwrap_or_default()),
        }),
    }
}

pub fn after_timeout(page: &Page, probes: bool) -> BoxFuture<'_, Option<Stop>> {
    Box::pin(async move {
        match confirmed(page, Duration::ZERO).await {
            Some(blocker) => Some(Stop::Blocked(blocker)),
            None if probes => match tokio::join!(responsive(page), chrome_answers(page)) {
                (true, _) => None,
                (false, true) => Some(Stop::Frozen),
                (false, false) => Some(Stop::Silent),
            },
            None => None,
        }
    })
}

tokio::task_local! {
    static ABANDON: watch::Receiver<bool>;
}

pub async fn abandonable<F: Future>(caller_left: watch::Receiver<bool>, work: F) -> F::Output {
    ABANDON.scope(caller_left, work).await
}

pub async fn abandoned() {
    let Ok(mut caller_left) = ABANDON.try_with(Clone::clone) else {
        return std::future::pending().await;
    };
    loop {
        if *caller_left.borrow() {
            return;
        }
        if caller_left.changed().await.is_err() {
            return std::future::pending().await;
        }
    }
}

pub fn caller_left(command: &str) -> ServerError {
    ServerError::from_detail(
        ErrorDetail::new(
            "caller_left",
            format!("The caller disconnected before `{command}` answered, so the session stopped waiting for it."),
        )
        .retryable(false),
    )
}

pub async fn stop_loading(page: &Page) -> bool {
    let stopped = tokio::time::timeout(
        CONTROL_LIMIT,
        page.session()
            .send::<_, Value>("Page.stopLoading", &json!({})),
    )
    .await
    .is_ok_and(|answer| answer.is_ok());
    if stopped {
        let watcher = watcher(page);
        if let Some(state) = watcher
            .sessions()
            .states
            .get_mut(page.session().session_id().as_str())
        {
            state.navigations.remove(page.target_id().as_str());
        }
        watcher.bump();
    }
    stopped
}

pub async fn abandon_navigation(page: &Page, grace: Duration) -> Option<Navigation> {
    let Some(Blocker::Navigation(navigation)) = confirmed(page, grace).await else {
        return None;
    };
    stop_loading(page).await.then_some(navigation)
}

pub fn release_when_finished(
    page: Page,
    operations: crate::operations::OperationManager,
    id: String,
    navigation_action: bool,
) {
    tokio::spawn(async move {
        let finished = operations
            .wait(&id, 330_000)
            .await
            .is_ok_and(|record| !matches!(record.state, eoka_protocol::OperationState::Running));
        if finished {
            abandon_navigation(&page, grace(navigation_action)).await;
        }
    });
}

pub async fn wait_unless_dialog(
    operations: &crate::operations::OperationManager,
    page: &Page,
    id: &str,
    budget: u64,
    leaves_closed_tabs: bool,
) -> anyhow::Result<eoka_protocol::OperationRecord> {
    tokio::select! {
        biased;
        record = operations.wait(id, budget) => record,
        _ = interrupted(page, false) => operations.get(id).await,
        () = closed_for_good(page), if leaves_closed_tabs => operations.get(id).await,
        () = abandoned() => operations.get(id).await,
    }
}

fn grace(navigation_action: bool) -> Duration {
    if navigation_action {
        Duration::ZERO
    } else {
        NAVIGATION_GRACE
    }
}

pub(super) fn navigates(action: &str) -> bool {
    matches!(
        action,
        "navigate" | "navigate_with_headers" | "reload" | "back" | "forward" | "history"
    )
}

async fn running_on(
    operations: &crate::operations::OperationManager,
    page: &Page,
) -> Vec<eoka_protocol::OperationRecord> {
    operations
        .list(eoka_protocol::OperationListArgs {
            limit: Some(100),
            before_ms: None,
        })
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|record| {
            matches!(record.state, eoka_protocol::OperationState::Running)
                && record.target_id == page.target_id()
        })
        .collect()
}

pub async fn supersede_navigation(operations: &crate::operations::OperationManager, page: &Page) {
    let mut canceled = Vec::new();
    for record in running_on(operations, page).await {
        if navigates(&record.action) && operations.cancel(&record.id).await.is_ok() {
            canceled.push(record.id);
        }
    }
    stop_loading(page).await;
    for id in canceled {
        settle(operations, &id).await;
    }
}

#[derive(Clone, Copy)]
pub enum DialogAnswer<'a> {
    Accept { prompt_text: Option<&'a str> },
    Dismiss,
}

pub fn answer<'a>(
    operations: &'a crate::operations::OperationManager,
    page: &'a Page,
    answer: DialogAnswer<'a>,
) -> BoxFuture<'a, Result<String, eoka_protocol::sidecar::ServerError>> {
    Box::pin(async move {
        let waiting: Vec<String> = running_on(operations, page)
            .await
            .into_iter()
            .map(|record| record.id)
            .collect();
        let (reply, recorded) = match answer {
            DialogAnswer::Accept { prompt_text } => (
                super::handle_dialog(
                    page,
                    prompt_text.map_or(eoka::DialogResponse::Accept, |text| {
                        eoka::DialogResponse::Prompt(text.to_owned())
                    }),
                )
                .await
                .map(|()| "Dialog accepted".into()),
                prompt_text.map_or(eoka_protocol::ScriptDialog::Accept, |text| {
                    eoka_protocol::ScriptDialog::Prompt(text.to_owned())
                }),
            ),
            DialogAnswer::Dismiss => (
                dismiss(operations, page).await,
                eoka_protocol::ScriptDialog::Dismiss,
            ),
        };
        let reply = reply.map_err(unanswered)?;
        operations.script().answered(waiting, &recorded);
        Ok(reply)
    })
}

const NO_DIALOG: &str =
    "No JavaScript dialog is open on this page, so there is nothing to accept or dismiss";

pub fn unanswered(error: eoka::Error) -> eoka_protocol::sidecar::ServerError {
    let no_dialog = matches!(
        error.cdp_context(),
        Some((Some("Page.handleJavaScriptDialog"), Some(-32602)))
    );
    let mut server = eoka_protocol::sidecar::ServerError::from(error);
    if no_dialog {
        server.message = NO_DIALOG.into();
        server.data.get_or_insert_with(Default::default).detail = Some(ErrorDetail::coded(
            eoka_protocol::DetailCode::NoDialog,
            NO_DIALOG,
        ));
    }
    server
}

pub async fn dismiss(
    operations: &crate::operations::OperationManager,
    page: &Page,
) -> eoka::Result<String> {
    let leaving =
        matches!(current(page), Some(Blocker::Dialog(dialog)) if dialog.kind == "beforeunload");
    super::handle_dialog(page, eoka::DialogResponse::Dismiss).await?;
    if !leaving {
        return Ok("Dialog dismissed".into());
    }
    let mut stopped = Vec::new();
    for record in running_on(operations, page).await {
        if operations.cancel(&record.id).await.is_ok() {
            stopped.push(record);
        }
    }
    for record in &stopped {
        settle(operations, &record.id).await;
    }
    Ok(match stopped.as_slice() {
        [] => "Dialog dismissed".into(),
        records => format!(
            "Dialog dismissed. The page stays and the navigation is cancelled, so {} stopped: {}.",
            if records.len() == 1 {
                "the operation that started it was"
            } else {
                "the operations waiting on it were"
            },
            records
                .iter()
                .map(|record| format!("{} {}", record.action, record.id))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    })
}

pub fn finish_navigation<'a>(
    operations: &'a crate::operations::OperationManager,
    page: &'a Page,
    navigation_action: bool,
    timed_out: bool,
) -> BoxFuture<'a, Option<Navigation>> {
    Box::pin(async move {
        let mut running = running_on(operations, page).await;
        if navigation_action && !running.is_empty() {
            for record in running.iter().filter(|record| navigates(&record.action)) {
                settle(operations, &record.id).await;
            }
            running = running_on(operations, page).await;
        }
        if !matches!(current(page), Some(Blocker::Navigation(_))) {
            return (navigation_action && timed_out && running.is_empty())
                .then(|| stopped_recently(page, RECENTLY_STOPPED))
                .flatten();
        }
        if !running.is_empty() {
            for record in running {
                let navigation = navigation_action || navigates(&record.action);
                release_when_finished(page.clone(), operations.clone(), record.id, navigation);
            }
            return None;
        }
        abandon_navigation(page, grace(navigation_action)).await
    })
}

pub(super) fn failure(answer: &Answer) -> Option<(ErrorDetail, String)> {
    match answer {
        Ok(reply) => reply.failure().map(|detail| {
            let message = detail.message.clone();
            (detail, message)
        }),
        Err(error) => Some((error.detail(), error.message.clone())),
    }
}

pub(super) fn result(answer: &Answer) -> Option<Value> {
    match answer {
        Ok(reply) => reply.clone().into_value().ok(),
        Err(error) => error.data.as_ref().and_then(|data| data.result.clone()),
    }
}

pub(super) fn operation_id(answer: &Answer) -> Option<String> {
    let data = result(answer)?;
    data["operation_id"]
        .as_str()
        .or_else(|| data["id"].as_str())
        .map(str::to_owned)
}

fn timed_out(answer: &Answer) -> bool {
    let Some((detail, message)) = failure(answer) else {
        return false;
    };
    let text = message.to_ascii_lowercase();
    let observation = result(answer)
        .and_then(|data| data["observation_error"].as_str().map(str::to_owned))
        .unwrap_or_default();
    matches!(
        detail.code.as_str(),
        "operation_pending"
            | "action_timeout"
            | "timeout"
            | "unresponsive"
            | "dialog_open"
            | "navigation_pending"
    ) || observation.contains("timeout")
        || observation.contains("dialog_open")
        || [
            "dialog_open",
            "navigation_pending",
            "timed out",
            "timeout",
            "deadline",
        ]
        .iter()
        .any(|word| text.contains(word))
}

pub(super) fn replace_error(answer: Answer, detail: ErrorDetail, data: Option<Value>) -> Answer {
    let mut data = data.or_else(|| result(&answer));
    if let Some(data) = data.as_mut().filter(|data| data.is_object()) {
        if data.get("observation").is_some() || data.get("observation_error").is_some() {
            data["operation_error"] = json!(detail);
            if data["observation"].is_null() {
                data["observation_error"] = json!(detail.labelled());
            }
        }
    }
    let mut error = match answer {
        Err(mut error) => {
            error.code = eoka_protocol::sidecar::ErrorCode::for_detail(&detail.code);
            error.message.clone_from(&detail.message);
            error.data.get_or_insert_with(Default::default).detail = Some(detail);
            error
        }
        Ok(_) => ServerError::from_detail(detail),
    };
    if let Some(data) = data {
        error = error.with_result(data);
    }
    Err(error)
}

pub(super) fn with_operation(
    mut detail: ErrorDetail,
    remedies: &Remedies<'_>,
    id: Option<&str>,
) -> ErrorDetail {
    if let Some(id) = id {
        detail
            .context
            .get_or_insert_with(Default::default)
            .operation_id
            .get_or_insert_with(|| id.to_owned());
        if let Some(hint) = detail.hint.as_mut() {
            hint.push_str(&format!(
                " The operation keeps its ID: inspect it with {}.",
                remedies.operation(id)
            ));
        }
    }
    detail
}

#[derive(Clone)]
pub struct Guard {
    pub(in crate::engine) operations: crate::operations::OperationManager,
    pub(in crate::engine) page: Option<Page>,
    pub(in crate::engine) session: String,
    pub(in crate::engine) spoken: Option<String>,
    pub(in crate::engine) live: bool,
    pub(in crate::engine) leaves_closed_tabs: bool,
}

impl Guard {
    pub(in crate::engine) fn named(
        &self,
        remedies: &Remedies<'_>,
        command: &str,
        arguments: &Value,
    ) -> String {
        match &self.spoken {
            Some(spoken) => spoken.clone(),
            None => remedies.name(command, arguments),
        }
    }

    pub(in crate::engine) async fn refuse(
        &self,
        command: &str,
        arguments: &Value,
        policy: Policy,
    ) -> Option<ServerError> {
        let page = self.page.as_ref()?;
        if command == "open" && self.live {
            watch(page);
            return None;
        }
        let blocker = admit(&self.operations, page, policy).await?;
        let remedies = Remedies::new(Some(&self.session));
        let refusal = ServerError::from_detail(blocker.detail(
            &remedies,
            &self.named(&remedies, command, arguments),
            Stage::NotStarted,
        ));
        Some(if matches!(policy, Policy::Gate | Policy::Navigate) {
            refusal.with_result(json!({
                "status": eoka_protocol::OperationStatus::NotDispatched,
                "operation_id": arguments["operation_id"],
            }))
        } else {
            refusal
        })
    }

    pub(in crate::engine) async fn run(
        &self,
        command: &str,
        arguments: &Value,
        work: impl Future<Output = Answer>,
    ) -> Answer {
        let policy = policy(command, arguments);
        let sleeps = matches!(command, "wait" | "network_wait") && policy == Policy::Free;
        if !sleeps && matches!(policy, Policy::Free | Policy::Navigate | Policy::Observe) {
            return work.await;
        }
        let remedies = Remedies::new(Some(&self.session));
        let name = self.named(&remedies, command, arguments);
        guard(
            self.page.as_ref(),
            remedies,
            &name,
            policy,
            limit(policy, arguments),
            work,
        )
        .await
    }

    pub(in crate::engine) async fn diagnose(
        &self,
        command: &str,
        arguments: &Value,
        policy: Policy,
        answer: Answer,
    ) -> Answer {
        let remedies = Remedies::new(Some(&self.session));
        let answer = explain(answer, &remedies);
        if failure(&answer).is_none() || policy == Policy::Free {
            return answer;
        }
        let Some(page) = self.page.as_ref() else {
            return answer;
        };
        watch(page);
        if self.leaves_closed_tabs && closed_under(page, &answer).await {
            let name = self.named(&remedies, command, arguments);
            return explain_closing(answer, &remedies, &name, policy, &Whereabouts::Unknown);
        }
        let id = operation_id(&answer);
        let navigation_action = policy == Policy::Navigate;
        let pending = || matches!(current(page), Some(Blocker::Navigation(_)));
        let dialog = matches!(current(page), Some(Blocker::Dialog(_)));
        if let Some(id) = id
            .as_deref()
            .filter(|_| !dialog && (navigation_action || pending()))
        {
            settle(&self.operations, id).await;
            let record = self.operations.get(id).await.ok();
            let running = record.as_ref().is_some_and(|record| {
                matches!(record.state, eoka_protocol::OperationState::Running)
            });
            if running && pending() {
                release_when_finished(
                    page.clone(),
                    self.operations.clone(),
                    id.to_owned(),
                    navigation_action,
                );
            }
            let stopped = if running {
                None
            } else {
                match abandon_navigation(page, grace(navigation_action)).await {
                    Some(navigation) => Some(navigation),
                    None if navigation_action && timed_out(&answer) => {
                        stopped_recently(page, RECENTLY_STOPPED)
                    }
                    None => None,
                }
            };
            if let Some(navigation) = stopped {
                let mut data = result(&answer);
                if let (Some(record), Some(data)) =
                    (record, data.as_mut().filter(|data| data.is_object()))
                {
                    let status = record.status();
                    if data.get("observation").is_some() || data.get("observation_error").is_some()
                    {
                        data["operation"] = json!(record);
                    } else if let Ok(Value::Object(fields)) = serde_json::to_value(&record) {
                        for (key, value) in fields {
                            data[key] = value;
                        }
                    }
                    data["status"] = json!(status);
                }
                let detail = navigation_timeout(&remedies, &navigation, Some(id));
                return replace_error(answer, detail, data);
            }
        }
        if !timed_out(&answer) {
            return answer;
        }
        let Some(stop) = after_timeout(page, true).await else {
            return answer;
        };
        let name = self.named(&remedies, command, arguments);
        let detail = stop.detail(&remedies, &name, policy.interrupted());
        let detail = with_operation(detail, &remedies, id.as_deref());
        replace_error(answer, detail, None)
    }
}

impl crate::engine::Engine {
    pub fn current_page(&self) -> Option<Page> {
        self.state
            .as_ref()
            .and_then(super::super::state::BrowserState::current_tab)
            .map(|tab| tab.page.clone())
    }

    pub(in crate::engine) fn guard(&self) -> Guard {
        Guard {
            operations: self.operations.clone(),
            page: self.current_page(),
            session: self.session_name.clone(),
            spoken: self.spoken.clone(),
            live: self.state.as_ref().is_some_and(|state| state.is_live),
            leaves_closed_tabs: self.leaves_closed_tabs(),
        }
    }

    pub(in crate::engine) async fn dispatch_guarded(
        &mut self,
        request: eoka_protocol::Request,
        arguments: &Value,
    ) -> Answer {
        let command = request.cmd();
        let guard = self.guard();
        guard
            .run(command, arguments, Box::pin(self.dispatch(request)))
            .await
    }
}

pub async fn settle(operations: &crate::operations::OperationManager, id: &str) {
    let _ = operations.wait(id, SETTLE_LIMIT.as_millis() as u64).await;
}
