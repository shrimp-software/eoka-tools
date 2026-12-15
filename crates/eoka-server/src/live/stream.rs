use std::sync::Arc;
use std::time::{Duration, Instant};

use eoka::cdp::{CdpEvent, Transport};
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, watch};

use super::{Frame, PageMeta, Shared};

const PAGE_META_INTERVAL: Duration = Duration::from_secs(1);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Focus {
    pub transport: Arc<Transport>,
    pub target_id: String,
}

impl Focus {
    fn same(&self, other: &Focus) -> bool {
        self.target_id == other.target_id && Arc::ptr_eq(&self.transport, &other.transport)
    }
}

pub type Commands = Vec<(&'static str, Value)>;

struct Attached {
    focus: Focus,
    session_id: String,
    events: broadcast::Receiver<Arc<CdpEvent>>,
    meta_read: Option<Instant>,
}

impl Attached {
    async fn open(focus: Focus) -> Result<Self, String> {
        let events = focus.transport.subscribe();
        let attached: Value = focus
            .transport
            .send(
                "Target.attachToTarget",
                &json!({"targetId": focus.target_id, "flatten": true}),
            )
            .await
            .map_err(|error| error.to_string())?;
        let session_id = attached["sessionId"]
            .as_str()
            .ok_or("Target.attachToTarget returned no session")?
            .to_owned();
        let attached = Self {
            focus,
            session_id,
            events,
            meta_read: None,
        };
        attached
            .send(
                "Page.startScreencast",
                json!({"format": "jpeg", "quality": 70, "maxWidth": 1920, "maxHeight": 1920}),
            )
            .await?;
        Ok(attached)
    }

    async fn send(&self, method: &str, params: Value) -> Result<Value, String> {
        match tokio::time::timeout(
            COMMAND_TIMEOUT,
            self.focus.transport.send_to_session::<_, Value>(
                &eoka::SessionId::from(self.session_id.as_str()),
                method,
                &params,
            ),
        )
        .await
        {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(_) => Err(format!("{method} timed out")),
        }
    }

    async fn close(self) {
        let _ = self.send("Page.stopScreencast", json!({})).await;
        let _ = tokio::time::timeout(
            COMMAND_TIMEOUT,
            self.focus.transport.send::<_, Value>(
                "Target.detachFromTarget",
                &json!({"sessionId": self.session_id}),
            ),
        )
        .await;
    }

    async fn refresh_meta(&mut self, shared: &Shared) {
        if self
            .meta_read
            .is_some_and(|read| read.elapsed() < PAGE_META_INTERVAL)
        {
            return;
        }
        self.meta_read = Some(Instant::now());
        let info = tokio::time::timeout(
            COMMAND_TIMEOUT,
            self.focus.transport.send::<_, Value>(
                "Target.getTargetInfo",
                &json!({"targetId": self.focus.target_id}),
            ),
        )
        .await;
        if let Ok(Ok(info)) = info {
            let meta = PageMeta {
                url: info["targetInfo"]["url"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                title: info["targetInfo"]["title"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            };
            shared.page.send_if_modified(|current| {
                let changed = *current != meta;
                *current = meta;
                changed
            });
        }
    }

    async fn event(&mut self, event: &CdpEvent, shared: &Shared) -> bool {
        match event.method.as_str() {
            "Page.screencastFrame"
                if event.session_id.as_ref().map(eoka::SessionId::as_str)
                    == Some(self.session_id.as_str()) =>
            {
                let params = &event.params;
                let _ = self
                    .send(
                        "Page.screencastFrameAck",
                        json!({"sessionId": params["sessionId"]}),
                    )
                    .await;
                if let Some(data) = params["data"].as_str() {
                    let metadata = &params["metadata"];
                    shared.frames.send_replace(Some(Arc::new(Frame {
                        data: data.to_owned(),
                        width: metadata["deviceWidth"].as_f64().unwrap_or_default(),
                        height: metadata["deviceHeight"].as_f64().unwrap_or_default(),
                    })));
                }
                self.refresh_meta(shared).await;
                true
            }
            "Target.detachedFromTarget"
                if event.params["sessionId"].as_str() == Some(&self.session_id) =>
            {
                false
            }
            _ => true,
        }
    }
}

async fn next_event(
    attached: &mut Option<Attached>,
) -> Result<Arc<CdpEvent>, broadcast::error::RecvError> {
    match attached {
        Some(attached) => attached.events.recv().await,
        None => std::future::pending().await,
    }
}

pub async fn run(
    shared: Arc<Shared>,
    mut focus: watch::Receiver<Option<Focus>>,
    mut commands: mpsc::Receiver<Commands>,
    mut stop: watch::Receiver<bool>,
) {
    let mut viewers = shared.viewers.subscribe();
    let mut attached: Option<Attached> = None;
    loop {
        let wanted = focus
            .borrow_and_update()
            .clone()
            .filter(|_| *viewers.borrow_and_update() > 0);
        let current = attached.as_ref().map(|attached| attached.focus.clone());
        let stale = match (&current, &wanted) {
            (Some(current), Some(wanted)) => !current.same(wanted),
            (None, None) => false,
            _ => true,
        };
        if stale {
            if let Some(previous) = attached.take() {
                previous.close().await;
            }
            if let Some(wanted) = wanted {
                match Attached::open(wanted).await {
                    Ok(opened) => attached = Some(opened),
                    Err(error) => tracing::debug!("live view could not attach: {error}"),
                }
            }
        }
        tokio::select! {
            changed = stop.changed() => {
                if changed.is_err() || *stop.borrow() {
                    break;
                }
            }
            changed = focus.changed() => {
                if changed.is_err() {
                    break;
                }
            }
            changed = viewers.changed() => {
                if changed.is_err() {
                    break;
                }
            }
            command = commands.recv() => {
                let Some(command) = command else { break };
                if let Some(attached) = &attached {
                    for (method, params) in command {
                        if let Err(error) = attached.send(method, params).await {
                            tracing::debug!("live view input failed: {error}");
                            break;
                        }
                    }
                }
            }
            event = next_event(&mut attached) => {
                let keep = match event {
                    Ok(event) => match attached.as_mut() {
                        Some(current) => current.event(&event, &shared).await,
                        None => true,
                    },
                    Err(broadcast::error::RecvError::Lagged(_)) => true,
                    Err(broadcast::error::RecvError::Closed) => false,
                };
                if !keep {
                    attached = None;
                    shared.frames.send_replace(None);
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
        }
    }
    if let Some(attached) = attached.take() {
        attached.close().await;
    }
}
