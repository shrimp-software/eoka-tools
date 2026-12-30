use super::*;
use eoka_protocol::{DetailCode, OperationStatus};

const LAST_ANSWER_LIMIT: Duration = Duration::from_millis(250);

struct Opened {
    by: String,
    open: bool,
    since: Instant,
}

#[derive(Default)]
pub(super) struct Closings {
    pub(super) detached: HashMap<String, Instant>,
    opened: HashMap<String, Opened>,
}

pub(super) fn follows(method: &str) -> bool {
    matches!(
        method,
        "Target.detachedFromTarget"
            | "Target.targetCreated"
            | "Target.targetInfoChanged"
            | "Target.targetDestroyed"
    )
}

impl Closings {
    pub(super) fn apply(
        &mut self,
        parent: Option<&str>,
        method: &str,
        params: &Value,
        now: Instant,
    ) -> bool {
        match method {
            "Target.detachedFromTarget" if parent.is_none() => {
                let Some(session) = params["sessionId"].as_str() else {
                    return false;
                };
                self.detach(session, now);
                true
            }
            "Target.targetCreated" | "Target.targetInfoChanged" => {
                self.note_opener(&params["targetInfo"], now);
                false
            }
            "Target.targetDestroyed" => params["targetId"]
                .as_str()
                .and_then(|target| self.opened.get_mut(target))
                .is_some_and(|opened| std::mem::replace(&mut opened.open, false)),
            _ => false,
        }
    }

    fn detach(&mut self, session: &str, now: Instant) {
        if self.detached.len() >= TRACKED_TABS {
            let oldest = self.detached.iter().min_by_key(|(_, at)| **at);
            if let Some(oldest) = oldest.map(|(session, _)| session.clone()) {
                self.detached.remove(&oldest);
            }
        }
        self.detached.entry(session.to_owned()).or_insert(now);
    }

    fn note_opener(&mut self, info: &Value, now: Instant) {
        let (Some(target), Some(opener), Some("page")) = (
            info["targetId"].as_str(),
            info["openerId"]
                .as_str()
                .filter(|opener| !opener.is_empty()),
            info["type"].as_str(),
        ) else {
            return;
        };
        if self.opened.len() >= TRACKED_TABS && !self.opened.contains_key(target) {
            self.opened.retain(|_, opened| opened.open);
            if self.opened.len() >= TRACKED_TABS {
                self.opened.clear();
            }
        }
        self.opened
            .entry(target.to_owned())
            .or_insert_with(|| Opened {
                by: opener.to_owned(),
                open: true,
                since: now,
            });
    }

    pub(super) fn opener(&self, target: &str) -> Option<&str> {
        self.opened.get(target).map(|opened| opened.by.as_str())
    }

    pub(super) fn opened_since(&self, target: &str, began: Instant) -> bool {
        self.opened
            .values()
            .any(|opened| opened.open && opened.by == target && opened.since >= began)
    }
}

pub fn closed(page: &Page) -> bool {
    watcher(page)
        .sessions()
        .closings
        .detached
        .contains_key(page.session().session_id().as_str())
}

pub fn opener(page: &Page) -> Option<String> {
    watcher(page)
        .sessions()
        .closings
        .opener(page.target_id().as_str())
        .map(str::to_owned)
}

pub async fn learn_opener(page: &Page) {
    if opener(page).is_some() {
        return;
    }
    let told: eoka::Result<Value> = page
        .session()
        .transport()
        .send(
            "Target.getTargetInfo",
            &json!({ "targetId": page.target_id() }),
        )
        .await;
    if let Ok(told) = told {
        watcher(page)
            .sessions()
            .closings
            .note_opener(&told["targetInfo"], Instant::now());
    }
}

pub async fn closed_for_good(page: &Page) {
    let began = Instant::now();
    let watcher = watcher(page);
    let mut changes = watcher.changed.subscribe();
    let heir_loads = || {
        watcher
            .sessions()
            .closings
            .opened_since(page.target_id().as_str(), began)
    };
    loop {
        if closed(page) {
            tokio::time::sleep(LAST_ANSWER_LIMIT).await;
            if !heir_loads() {
                return;
            }
        }
        if changes.changed().await.is_err() {
            return std::future::pending().await;
        }
    }
}

pub async fn found_closed(page: &Page) -> bool {
    if closed(page) {
        return true;
    }
    let gone = matches!(
        probe(page).await,
        Some(Err(error)) if error.code() == eoka::ErrorCode::TargetClosed
    );
    if gone {
        let watcher = watcher(page);
        watcher
            .sessions()
            .closings
            .detach(page.session().session_id().as_str(), Instant::now());
        watcher.bump();
    }
    gone
}

pub enum Whereabouts {
    Unknown,
    Opener { title: String, url: String },
    NoTab,
}

impl Remedies<'_> {
    pub fn closing(&self, command: &str, stage: Stage, session: &Whereabouts) -> ErrorDetail {
        let consequence = match stage {
            Stage::NotStarted => "was not started",
            Stage::ReadInterrupted | Stage::ActionInterrupted => "returned without a result",
        };
        let mut message = format!("This tab closed itself, so `{command}` {consequence}.");
        let mut hint = match session {
            Whereabouts::Unknown => format!(
                "The session goes back to the tab that opened it, if that is still open: {} shows it.",
                self.view()
            ),
            Whereabouts::Opener { title, url } => {
                message.push_str(&format!(
                    " The session is back on the tab that opened it: {title:?} ({url})."
                ));
                format!("{} shows that page; choose the next step from it.", self.view())
            }
            Whereabouts::NoTab => {
                message.push_str(
                    " The tab that opened it is not known or gone, so the session is on no tab.",
                );
                format!(
                    "{} lists the open tabs and {} selects one, or {} opens a page.",
                    self.tabs(),
                    self.switch_tab(),
                    self.open()
                )
            }
        };
        if stage == Stage::ActionInterrupted {
            hint.push_str(
                " Do not repeat the interrupted command blindly: its page effects may already have happened.",
            );
        }
        ErrorDetail::coded(DetailCode::TargetClosed, message)
            .retryable(false)
            .hint(hint)
            .context(ErrorContext {
                action_status: match stage {
                    Stage::NotStarted => Some(ActionStatus::NotAttempted),
                    Stage::ActionInterrupted => Some(ActionStatus::MayHaveExecuted),
                    Stage::ReadInterrupted => None,
                },
                ..Default::default()
            })
    }
}

pub(in crate::engine) async fn closed_under(page: &Page, answer: &Answer) -> bool {
    let Some((detail, _)) = failure(answer) else {
        return false;
    };
    let suspect = ["target_closed", "target_stale", "cdp_error", "agent_error"];
    closed(page) || (suspect.contains(&detail.code.as_str()) && found_closed(page).await)
}

pub(in crate::engine) fn explain_closing(
    answer: Answer,
    remedies: &Remedies<'_>,
    command: &str,
    policy: Policy,
    session: &Whereabouts,
) -> Answer {
    let Some((detail, _)) = failure(&answer) else {
        return answer;
    };
    let data = result(&answer);
    let unsent = detail.code == DetailCode::NoActiveTab.as_str()
        || detail
            .context
            .as_ref()
            .is_some_and(|context| context.action_status == Some(ActionStatus::NotAttempted))
        || data
            .as_ref()
            .is_some_and(|data| data["status"] == json!(OperationStatus::NotDispatched));
    let stage = if unsent {
        Stage::NotStarted
    } else {
        policy.interrupted()
    };
    let id = operation_id(&answer);
    let detail = with_operation(
        remedies.closing(command, stage, session),
        remedies,
        id.as_deref().filter(|_| !unsent),
    );
    let data = data.or_else(|| {
        (unsent && matches!(policy, Policy::Gate | Policy::Navigate))
            .then(|| json!({ "status": OperationStatus::NotDispatched }))
    });
    replace_error(answer, detail, data)
}
