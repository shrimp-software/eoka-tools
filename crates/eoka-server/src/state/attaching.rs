use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use eoka::{Browser, TargetId};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::DetailCode;
use futures_util::future::{BoxFuture, FutureExt, Shared};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::sync::lock;
use crate::tabs::Tabs;

pub(super) type Attached = Shared<BoxFuture<'static, Result<(), ServerError>>>;

#[derive(Clone)]
pub(super) struct Attachment {
    pub attached: Attached,
    pub since: Instant,
    task: AbortHandle,
}

impl Attachment {
    fn start(browser: Arc<Browser>, tabs: Tabs, id: &str) -> Self {
        let target = TargetId::from(id);
        let task = tokio::spawn(async move { attach(&browser, &tabs, &target).await });
        let id = id.to_owned();
        Self {
            since: Instant::now(),
            task: task.abort_handle(),
            attached: async move {
                task.await
                    .unwrap_or_else(|_| Err(ServerError::invalid_page(&id)))
            }
            .boxed()
            .shared(),
        }
    }
}

async fn attach(browser: &Browser, tabs: &Tabs, id: &TargetId) -> Result<(), ServerError> {
    let error = match browser.attach_page(id).await {
        Ok(page) => {
            tabs.insert_missing(id.as_str(), page);
            return Ok(());
        }
        Err(error) => error,
    };
    if browser.tabs().await?.iter().any(|open| open.id == *id) {
        return Err(error.into());
    }
    Ok(())
}

pub(super) fn unanswered(error: &ServerError) -> bool {
    let code = error.detail().code;
    [DetailCode::Unresponsive, DetailCode::TargetCrashed]
        .iter()
        .any(|unanswered| unanswered.as_str() == code)
}

pub(super) fn not_answering(id: &str) -> ServerError {
    ServerError::coded(
        DetailCode::Unresponsive,
        format!(
            "Tab {id} is not answering Chrome, so it cannot be used yet: a script may be blocking \
             it, a JavaScript dialog may be open or it crashed. Retry once it recovers, reload it \
             in Chrome, or close it with browser.close_tab."
        ),
    )
}

#[derive(Default)]
pub(super) struct Attachments(Mutex<HashMap<String, Attachment>>);

impl Attachments {
    pub fn running_or_new(&self, browser: &Arc<Browser>, tabs: &Tabs, id: &str) -> Attachment {
        let mut attachments = lock(&self.0);
        if let Some(known) = attachments.get(id) {
            if !known.task.is_finished() || tabs.contains(id) {
                return known.clone();
            }
        }
        let attachment = Attachment::start(browser.clone(), tabs.clone(), id);
        attachments.insert(id.to_owned(), attachment.clone());
        attachment
    }

    pub fn contains(&self, id: &str) -> bool {
        lock(&self.0).contains_key(id)
    }

    pub fn retain_open(&self, open: &HashSet<&str>) {
        lock(&self.0).retain(|id, attachment| {
            let stays = open.contains(id.as_str());
            if !stays {
                attachment.task.abort();
            }
            stays
        });
    }

    pub async fn stop(&self, id: &str) {
        let stopped = lock(&self.0).remove(id);
        if let Some(attachment) = stopped {
            attachment.task.abort();
            let _ = attachment.attached.await;
        }
    }

    pub async fn stop_all(&self) {
        for attachment in self.abort_all() {
            let _ = attachment.attached.await;
        }
    }

    pub fn abort_all(&self) -> Vec<Attachment> {
        let stopped: Vec<Attachment> = lock(&self.0).drain().map(|(_, stopped)| stopped).collect();
        for attachment in &stopped {
            attachment.task.abort();
        }
        stopped
    }
}
