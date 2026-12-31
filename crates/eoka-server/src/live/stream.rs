use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eoka::cdp::{CdpEvent, Transport};
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, watch};

use super::pipeline::{InputPipeline, PageSession, Reply, ViewerInput};
use super::{Frame, PageMeta, Shared};

const PAGE_META_INTERVAL: Duration = Duration::from_secs(1);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Focus {
    pub transport: Arc<Transport>,
    pub target_id: String,
}

impl Focus {
    pub(super) fn same(&self, other: &Focus) -> bool {
        self.target_id == other.target_id && Arc::ptr_eq(&self.transport, &other.transport)
    }
}

struct Attached {
    focus: Focus,
    session: PageSession,
    events: broadcast::Receiver<Arc<CdpEvent>>,
    input: InputPipeline,
    background: FuturesUnordered<BoxFuture<'static, ()>>,
    meta_read: Option<Instant>,
}

enum Activity {
    Event(Result<Arc<CdpEvent>, broadcast::error::RecvError>),
    InputReply(Reply),
    BackgroundDone,
}

async fn read_page_meta(transport: Arc<Transport>, target_id: String) -> Option<PageMeta> {
    let params = json!({"targetId": target_id});
    let info = transport.send::<_, Value>("Target.getTargetInfo", &params);
    let info = tokio::time::timeout(COMMAND_TIMEOUT, info)
        .await
        .ok()?
        .ok()?;
    let text = |name: &str| {
        info["targetInfo"][name]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    Some(PageMeta {
        url: text("url"),
        title: text("title"),
    })
}

impl Attached {
    async fn open(focus: Focus, shared: &Arc<Shared>) -> Result<Self, String> {
        let events = focus.transport.subscribe();
        let attached: Value = focus
            .transport
            .send(
                "Target.attachToTarget",
                &json!({"targetId": focus.target_id, "flatten": true}),
            )
            .await
            .map_err(|error| error.to_string())?;
        let session = PageSession {
            transport: focus.transport.clone(),
            id: attached["sessionId"]
                .as_str()
                .ok_or("Target.attachToTarget returned no session")?
                .into(),
        };
        session
            .send(
                "Page.startScreencast",
                json!({"format": "jpeg", "quality": 70, "maxWidth": 1920, "maxHeight": 1920}),
            )
            .await?;
        Ok(Self {
            focus,
            events,
            input: InputPipeline::new(shared.clone(), session.clone()),
            session,
            background: FuturesUnordered::new(),
            meta_read: None,
        })
    }

    async fn close(mut self, commands: &mut mpsc::Receiver<ViewerInput>) {
        while let Ok(input) = commands.try_recv() {
            self.input.accept(input);
        }
        self.input.drain().await;
        let _ = self.session.send("Page.stopScreencast", json!({})).await;
        let _ = tokio::time::timeout(
            COMMAND_TIMEOUT,
            self.focus.transport.send::<_, Value>(
                "Target.detachFromTarget",
                &json!({"sessionId": self.session.id.as_str()}),
            ),
        )
        .await;
    }

    async fn activity(&mut self) -> Activity {
        tokio::select! {
            event = self.events.recv() => Activity::Event(event),
            Some(reply) = self.input.next_reply() => Activity::InputReply(reply),
            Some(()) = self.background.next() => Activity::BackgroundDone,
        }
    }

    fn refresh_meta(&mut self, shared: &Arc<Shared>) {
        let now = Instant::now();
        if self.meta_read.is_some_and(|planned| planned > now) {
            return;
        }
        let at = self
            .meta_read
            .map_or(now, |last| now.max(last + PAGE_META_INTERVAL));
        self.meta_read = Some(at);
        let shared = shared.clone();
        let read = read_page_meta(self.focus.transport.clone(), self.focus.target_id.clone());
        self.background.push(Box::pin(async move {
            tokio::time::sleep_until(at.into()).await;
            if let Some(meta) = read.await {
                shared.page.send_if_modified(|current| {
                    let changed = *current != meta;
                    *current = meta;
                    changed
                });
            }
        }));
    }

    fn event(&mut self, event: &CdpEvent, shared: &Arc<Shared>) -> bool {
        match event.method.as_str() {
            "Page.screencastFrame" if event.session_id.as_ref() == Some(&self.session.id) => {
                let params = &event.params;
                let ack = json!({"sessionId": params["sessionId"]});
                let session = self.session.clone();
                let number = shared.frame_numbers.fetch_add(1, Ordering::Relaxed);
                let mut last_taken = shared.last_taken.subscribe();
                self.background.push(Box::pin(async move {
                    let _ = last_taken.wait_for(|taken| *taken >= number).await;
                    let _ = session.send("Page.screencastFrameAck", ack).await;
                }));
                if let Some(data) = params["data"].as_str() {
                    let metadata = &params["metadata"];
                    shared.frames.send_replace(Some(Arc::new(Frame {
                        number,
                        data: data.to_owned(),
                        width: metadata["deviceWidth"].as_f64().unwrap_or_default(),
                        height: metadata["deviceHeight"].as_f64().unwrap_or_default(),
                    })));
                }
                self.refresh_meta(shared);
                true
            }
            "Target.detachedFromTarget" => {
                event.params["sessionId"].as_str() != Some(self.session.id.as_str())
            }
            _ => true,
        }
    }

    fn handle(&mut self, activity: Activity, shared: &Arc<Shared>) -> bool {
        match activity {
            Activity::Event(Ok(event)) => self.event(&event, shared),
            Activity::Event(Err(broadcast::error::RecvError::Closed)) => false,
            Activity::InputReply(reply) => {
                self.input.finish(reply);
                true
            }
            Activity::Event(Err(broadcast::error::RecvError::Lagged(_)))
            | Activity::BackgroundDone => true,
        }
    }
}

async fn next_activity(attached: &mut Option<Attached>) -> Activity {
    match attached {
        Some(attached) => attached.activity().await,
        None => std::future::pending().await,
    }
}

pub async fn run(
    shared: Arc<Shared>,
    mut focus: watch::Receiver<Option<Focus>>,
    mut commands: mpsc::Receiver<ViewerInput>,
    mut stop: watch::Receiver<bool>,
) {
    let mut viewers = shared.viewers.subscribe();
    let mut status = shared.status.subscribe();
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
                previous.close(&mut commands).await;
            }
            if let Some(wanted) = wanted {
                match Attached::open(wanted, &shared).await {
                    Ok(opened) => attached = Some(opened),
                    Err(error) => tracing::debug!("live view could not attach: {error}"),
                }
            }
        }
        let has_room = attached
            .as_ref()
            .is_none_or(|attached| attached.input.has_room());
        tokio::select! {
            _ = stop.changed() => break,
            changed = focus.changed() => {
                if changed.is_err() {
                    break;
                }
            }
            _ = viewers.changed() => {}
            _ = status.changed() => {
                if let Some(attached) = &mut attached {
                    attached.input.pump();
                }
            }
            Some(input) = commands.recv(), if has_room => {
                if let Some(attached) = &mut attached {
                    attached.input.accept(input);
                }
            }
            activity = next_activity(&mut attached) => {
                let keep = attached
                    .as_mut()
                    .is_none_or(|attached| attached.handle(activity, &shared));
                if !keep {
                    attached = None;
                    shared.frames.send_replace(None);
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            }
        }
    }
    if let Some(attached) = attached.take() {
        attached.close(&mut commands).await;
    }
}
