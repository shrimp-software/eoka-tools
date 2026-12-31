use super::{failure, files, seats::Seat};
use crate::engine::state::BrowserState;
use eoka::cdp::Transport;
use eoka::{DownloadEvent, DownloadId, DownloadWatch, FrameId, Page, TargetId};
use eoka_protocol::ErrorDetail;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

type Event = Result<DownloadEvent, ErrorDetail>;

struct Member {
    id: String,
    page: Page,
    frames: HashSet<FrameId>,
    downloads: HashSet<DownloadId>,
    events: mpsc::UnboundedSender<Event>,
}

#[derive(Default)]
struct Roster {
    members: Vec<Member>,
    lost: bool,
}

#[derive(Clone, Default)]
struct Members(Arc<Mutex<Roster>>);

impl Members {
    fn owner_of(&self, frame: &FrameId, watch: &DownloadWatch) -> Option<String> {
        let target = TargetId::from(frame.as_str());
        crate::sync::lock(&self.0)
            .members
            .iter()
            .find(|member| {
                member.frames.contains(frame)
                    || watch.has_opener_ancestor(&target, member.page.target_id())
            })
            .map(|member| member.id.clone())
    }

    async fn owner_by_page(&self, frame: &FrameId) -> Option<String> {
        let pages: Vec<(String, Page)> = crate::sync::lock(&self.0)
            .members
            .iter()
            .map(|member| (member.id.clone(), member.page.clone()))
            .collect();
        for (id, page) in pages {
            if belongs_to_page(&page, frame.as_str()).await {
                return Some(id);
            }
        }
        None
    }

    fn begin(&self, id: &str, event: DownloadEvent, download: &DownloadId) -> bool {
        let mut roster = crate::sync::lock(&self.0);
        let Some(member) = roster.members.iter_mut().find(|member| member.id == id) else {
            return false;
        };
        member.downloads.insert(download.clone());
        member.events.send(Ok(event)).is_ok()
    }

    fn progress(&self, event: DownloadEvent, download: &DownloadId) {
        let roster = crate::sync::lock(&self.0);
        if let Some(member) = roster
            .members
            .iter()
            .find(|member| member.downloads.contains(download))
        {
            let _ = member.events.send(Ok(event));
        }
    }

    fn fail(&self, error: &ErrorDetail) {
        for member in &crate::sync::lock(&self.0).members {
            let _ = member.events.send(Err(error.clone()));
        }
    }

    fn lose(&self) {
        crate::sync::lock(&self.0).lost = true;
        self.fail(&event_loss());
    }

    fn add(&self, member: Member) -> Result<(), ErrorDetail> {
        let mut roster = crate::sync::lock(&self.0);
        if roster.lost {
            return Err(event_loss());
        }
        roster.members.push(member);
        Ok(())
    }

    fn expect_from(&self, id: &str, frames: HashSet<FrameId>) {
        if let Some(member) = crate::sync::lock(&self.0)
            .members
            .iter_mut()
            .find(|member| member.id == id)
        {
            member.frames = frames;
        }
    }

    fn remove(&self, id: &str) -> bool {
        let mut roster = crate::sync::lock(&self.0);
        roster.members.retain(|member| member.id != id);
        roster.members.is_empty()
    }
}

#[derive(Clone)]
struct Canceler {
    transport: Arc<Transport>,
    context: Option<String>,
}

impl Canceler {
    async fn cancel(&self, download: &DownloadId) -> Result<(), ErrorDetail> {
        let mut params = json!({"guid": download});
        if let Some(context) = &self.context {
            params["browserContextId"] = context.as_str().into();
        }
        let sent = self
            .transport
            .send::<_, Value>("Browser.cancelDownload", &params);
        match tokio::time::timeout(Duration::from_secs(5), sent).await {
            Ok(Ok(_)) => Ok(()),
            _ => Err(failure(
                "download_cleanup_failed",
                "Could not cancel unrelated download",
            )),
        }
    }
}

struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

struct Listener {
    staging: Staging,
    members: Members,
    canceler: Canceler,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<eoka::Result<()>>,
}

impl Listener {
    async fn start(
        browser: &BrowserState,
        transport: Arc<Transport>,
        directory: PathBuf,
        id: String,
    ) -> Result<Self, ErrorDetail> {
        let staging = tokio::task::spawn_blocking(move || {
            files::create_staging(&directory, &id).map(Staging)
        })
        .await
        .map_err(|_| failure("download_io_error", "Destination preparation failed"))??;
        let watch = browser
            .watch_downloads(&staging.0)
            .await
            .map_err(|error| failure("download_setup_failed", error.to_string()))?;
        let members = Members::default();
        let canceler = Canceler {
            transport,
            context: browser.context().map(|context| context.id().to_string()),
        };
        let (stop, stopped) = oneshot::channel();
        Ok(Self {
            staging,
            members: members.clone(),
            canceler: canceler.clone(),
            stop,
            task: tokio::spawn(listen(watch, members, canceler, stopped)),
        })
    }
}

async fn listen(
    mut watch: DownloadWatch,
    members: Members,
    canceler: Canceler,
    mut stopped: oneshot::Receiver<()>,
) -> eoka::Result<()> {
    loop {
        let event = tokio::select! {
            _ = &mut stopped => break,
            event = watch.next_event() => event,
        };
        let Ok(event) = event else {
            members.lose();
            let _ = stopped.await;
            break;
        };
        if let Err(error) = route(&watch, &members, &canceler, event).await {
            members.fail(&error);
        }
    }
    watch.stop().await
}

async fn route(
    watch: &DownloadWatch,
    members: &Members,
    canceler: &Canceler,
    event: DownloadEvent,
) -> Result<(), ErrorDetail> {
    match &event {
        DownloadEvent::Beginning(begin) => {
            let download = begin.guid.clone();
            let owner = match members.owner_of(&begin.frame_id, watch) {
                Some(owner) => Some(owner),
                None => members.owner_by_page(&begin.frame_id).await,
            };
            if owner.is_some_and(|owner| members.begin(&owner, event, &download)) {
                return Ok(());
            }
            canceler.cancel(&download).await
        }
        DownloadEvent::Progress(progress) => {
            let download = progress.guid.clone();
            members.progress(event, &download);
            Ok(())
        }
        _ => Ok(()),
    }
}

fn event_loss() -> ErrorDetail {
    failure(
        "download_event_loss",
        "Native download event stream disconnected or lost events",
    )
}

#[derive(Clone, Default)]
pub(super) struct SharedListener(Arc<tokio::sync::Mutex<Option<Listener>>>);

impl SharedListener {
    pub async fn join(
        &self,
        browser: &BrowserState,
        page: &Page,
        directory: PathBuf,
        id: &str,
        seat: Seat,
    ) -> Result<Feed, ErrorDetail> {
        let mut current = self.0.lock().await;
        if current.is_none() {
            let transport = page.session().transport().clone();
            *current = Some(Listener::start(browser, transport, directory, id.to_owned()).await?);
        }
        let Some(listener) = current.as_ref() else {
            return Err(event_loss());
        };
        let (events, received) = mpsc::unbounded_channel();
        listener.members.add(Member {
            id: id.to_owned(),
            page: page.clone(),
            frames: HashSet::new(),
            downloads: HashSet::new(),
            events,
        })?;
        Ok(Feed {
            staging: listener.staging.0.clone(),
            received,
            canceler: listener.canceler.clone(),
            membership: Some(Membership {
                id: id.to_owned(),
                members: listener.members.clone(),
                listener: self.clone(),
                seat,
            }),
        })
    }
}

struct Membership {
    id: String,
    members: Members,
    listener: SharedListener,
    seat: Seat,
}

impl Membership {
    async fn end(
        self,
        mut unread: mpsc::UnboundedReceiver<Event>,
        canceler: Canceler,
    ) -> Result<(), ErrorDetail> {
        let mut current = self.listener.0.lock().await;
        let last = self.members.remove(&self.id);
        while let Ok(event) = unread.try_recv() {
            if let Ok(DownloadEvent::Beginning(begin)) = event {
                let _ = canceler.cancel(&begin.guid).await;
            }
        }
        if !last {
            return Ok(());
        }
        let Some(listener) = current.take() else {
            return Ok(());
        };
        let _ = listener.stop.send(());
        let restored = listener.task.await;
        drop(self.seat);
        match restored {
            Ok(Ok(())) => Ok(()),
            _ => Err(failure(
                "download_cleanup_failed",
                "Could not restore browser download settings; restart the browser before another download",
            )),
        }
    }
}

pub(super) struct Feed {
    pub staging: PathBuf,
    received: mpsc::UnboundedReceiver<Event>,
    canceler: Canceler,
    membership: Option<Membership>,
}

impl Feed {
    pub fn expect_from(&self, frames: HashSet<FrameId>) {
        if let Some(membership) = &self.membership {
            membership.members.expect_from(&membership.id, frames);
        }
    }

    pub fn seat(&mut self) -> Option<&mut Seat> {
        self.membership
            .as_mut()
            .map(|membership| &mut membership.seat)
    }

    pub async fn next_event(&mut self) -> Event {
        self.received
            .recv()
            .await
            .unwrap_or_else(|| Err(event_loss()))
    }

    pub async fn cancel(&self, download: &DownloadId) {
        let _ = self.canceler.cancel(download).await;
    }

    fn departure(&mut self) -> Option<impl Future<Output = Result<(), ErrorDetail>>> {
        let membership = self.membership.take()?;
        let (_, nothing) = mpsc::unbounded_channel();
        let unread = std::mem::replace(&mut self.received, nothing);
        Some(membership.end(unread, self.canceler.clone()))
    }

    pub async fn leave(&mut self) -> Result<(), ErrorDetail> {
        match self.departure() {
            Some(departure) => departure.await,
            None => Ok(()),
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let Some(departure) = self.departure() else {
            return;
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(departure);
        }
    }
}

async fn belongs_to_page(page: &Page, frame_id: &str) -> bool {
    if page
        .frames()
        .await
        .is_ok_and(|frames| frames.iter().any(|frame| frame.info.id == frame_id))
    {
        return true;
    }
    let Ok(targets) = page
        .session()
        .transport()
        .send::<_, Value>("Target.getTargets", &json!({}))
        .await
    else {
        return false;
    };
    let Some(targets) = targets["targetInfos"].as_array() else {
        return false;
    };
    let mut current = frame_id;
    for _ in 0..16 {
        let Some(target) = targets
            .iter()
            .find(|target| target["targetId"].as_str() == Some(current))
        else {
            return false;
        };
        let Some(opener) = target["openerId"].as_str() else {
            return false;
        };
        if opener == page.target_id() {
            return true;
        }
        current = opener;
    }
    false
}
