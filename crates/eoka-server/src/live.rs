mod input;
mod pipeline;
mod server;
mod stream;
mod window;

use futures_util::future::BoxFuture;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{
    Answer, DetailCode, Handoff, HandoffArgs, HandoffState, HandoffWaitArgs, LiveStopped, LiveView,
    Reply, Request,
};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::operations::store::timestamp;
use crate::sync::lock;
use pipeline::ViewerInput;
use stream::Focus;

const STOP_GRACE: Duration = Duration::from_secs(3);

pub struct Frame {
    number: u64,
    data: String,
    width: f64,
    height: f64,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct PageMeta {
    url: String,
    title: String,
}

#[derive(Clone, Default)]
pub struct ViewerStatus {
    control: bool,
    handoff: Option<Handoff>,
}

impl ViewerStatus {
    fn open_handoff(&self) -> Option<&Handoff> {
        self.handoff
            .as_ref()
            .filter(|handoff| handoff.state == HandoffState::WithHuman)
    }

    fn with_human(&self) -> bool {
        self.open_handoff().is_some()
    }

    fn control(&self) -> bool {
        self.control || self.with_human()
    }

    fn end_handoff(&mut self, state: HandoffState, note: Option<String>) -> bool {
        match &mut self.handoff {
            Some(handoff) if handoff.state == HandoffState::WithHuman => {
                handoff.state = state;
                handoff.note = note;
                handoff.ended_at_ms = Some(timestamp());
                true
            }
            _ => false,
        }
    }
}

pub struct Shared {
    token: String,
    port: u16,
    frames: watch::Sender<Option<Arc<Frame>>>,
    frame_numbers: AtomicU64,
    last_taken: watch::Sender<u64>,
    page: watch::Sender<PageMeta>,
    status: watch::Sender<ViewerStatus>,
    viewers: watch::Sender<u32>,
    viewer_ids: AtomicU64,
    commands: mpsc::Sender<ViewerInput>,
}

impl Shared {
    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/#{}", self.port, self.token)
    }

    fn hand_back(&self, requested_at_ms: u64, note: Option<String>) {
        self.status.send_if_modified(|status| {
            status
                .open_handoff()
                .is_some_and(|handoff| handoff.requested_at_ms == requested_at_ms)
                && status.end_handoff(HandoffState::Returned, note)
        });
    }

    fn view(&self, tab_id: Option<String>) -> LiveView {
        let status = self.status.borrow().clone();
        LiveView {
            url: self.url(),
            control: status.control(),
            viewers: *self.viewers.borrow(),
            tab_id,
            handoff: status.handoff,
        }
    }
}

struct Running {
    shared: Arc<Shared>,
    focus: watch::Sender<Option<Focus>>,
    stop: watch::Sender<bool>,
    server: JoinHandle<()>,
    stream: JoinHandle<()>,
}

impl Running {
    fn open(listener: TcpListener, port: u16, control: bool) -> Self {
        let (commands, command_rx) = mpsc::channel(64);
        let shared = Arc::new(Shared {
            token: token(),
            port,
            frames: watch::channel(None).0,
            frame_numbers: AtomicU64::new(1),
            last_taken: watch::channel(0).0,
            page: watch::channel(PageMeta::default()).0,
            status: watch::channel(ViewerStatus {
                control,
                handoff: None,
            })
            .0,
            viewers: watch::channel(0).0,
            viewer_ids: AtomicU64::new(0),
            commands,
        });
        let (focus, focus_rx) = watch::channel(None);
        let (stop, stop_rx) = watch::channel(false);
        Self {
            server: tokio::spawn(server::serve(listener, shared.clone())),
            stream: tokio::spawn(stream::run(shared.clone(), focus_rx, command_rx, stop_rx)),
            shared,
            focus,
            stop,
        }
    }

    fn tab_id(&self) -> Option<String> {
        self.focus
            .borrow()
            .as_ref()
            .map(|focus| focus.target_id.clone())
    }

    fn view(&self) -> LiveView {
        self.shared.view(self.tab_id())
    }

    fn follow(&self, page: &eoka::Page) {
        let focus = Focus {
            transport: page.session().transport().clone(),
            target_id: page.target_id().to_string(),
        };
        self.focus.send_if_modified(|current| {
            let same = current.as_ref().is_some_and(|current| current.same(&focus));
            if !same {
                *current = Some(focus);
            }
            !same
        });
    }
}

#[derive(Clone, Default)]
pub struct Live {
    running: Arc<Mutex<Option<Running>>>,
}

fn token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn invalid_state(message: &str) -> ServerError {
    ServerError::coded(DetailCode::InvalidState, message)
}

impl Live {
    pub fn is_running(&self) -> bool {
        lock(&self.running).is_some()
    }

    pub fn is_busy(&self) -> bool {
        lock(&self.running).as_ref().is_some_and(|running| {
            *running.shared.viewers.borrow() > 0 || running.shared.status.borrow().with_human()
        })
    }

    pub fn follow(&self, page: Option<&eoka::Page>) {
        if let (Some(running), Some(page)) = (lock(&self.running).as_ref(), page) {
            running.follow(page);
        }
    }

    pub async fn start(
        &self,
        page: &eoka::Page,
        control: Option<bool>,
    ) -> Result<LiveView, ServerError> {
        if let Some(running) = lock(&self.running).as_ref() {
            running.follow(page);
            if let Some(control) = control {
                running.shared.status.send_if_modified(|status| {
                    std::mem::replace(&mut status.control, control) != control
                });
            }
            return Ok(running.view());
        }
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|error| {
            ServerError::internal(format!("Could not open the live view port: {error}"))
        })?;
        let port = listener
            .local_addr()
            .map_err(|error| ServerError::internal(error.to_string()))?
            .port();
        let running = Running::open(listener, port, control.unwrap_or(false));
        running.follow(page);
        let view = running.view();
        let previous = lock(&self.running).replace(running);
        if let Some(previous) = previous {
            Self::shut(previous).await;
        }
        Ok(view)
    }

    pub async fn handoff(
        &self,
        page: &eoka::Page,
        args: &HandoffArgs,
    ) -> Result<LiveView, ServerError> {
        args.validate()
            .map_err(|error| ServerError::coded(DetailCode::InvalidInput, error))?;
        self.start(page, None).await?;
        let running = lock(&self.running);
        let running = running
            .as_ref()
            .ok_or_else(|| invalid_state("The live view stopped while starting the handoff"))?;
        running.shared.status.send_modify(|status| {
            status.end_handoff(HandoffState::Cancelled, None);
            status.handoff = Some(Handoff {
                reason: args.reason.trim().to_owned(),
                state: HandoffState::WithHuman,
                note: None,
                requested_at_ms: timestamp(),
                ended_at_ms: None,
            });
        });
        Ok(running.view())
    }

    pub fn wait<'a>(
        &'a self,
        args: &'a HandoffWaitArgs,
    ) -> BoxFuture<'a, Result<LiveView, ServerError>> {
        Box::pin(async move {
            args.validate()
                .map_err(|error| ServerError::coded(DetailCode::InvalidInput, error))?;
            let (shared, tab_id) = {
                let running = lock(&self.running);
                let running = running
                    .as_ref()
                    .ok_or_else(|| invalid_state("No handoff is open; call handoff first"))?;
                (running.shared.clone(), running.tab_id())
            };
            if shared.status.borrow().handoff.is_none() {
                return Err(invalid_state("No handoff is open; call handoff first"));
            }
            let mut status = shared.status.subscribe();
            let _ = tokio::time::timeout(
                Duration::from_millis(args.timeout_ms),
                status.wait_for(|status| !status.with_human()),
            )
            .await;
            Ok(shared.view(tab_id))
        })
    }

    pub async fn stop(&self) -> LiveStopped {
        let running = lock(&self.running).take();
        let Some(running) = running else {
            return LiveStopped {
                stopped: false,
                handoff: None,
            };
        };
        running.shared.status.send_modify(|status| {
            status.control = false;
            status.end_handoff(HandoffState::Cancelled, None);
        });
        let handoff = running.shared.status.borrow().handoff.clone();
        Self::shut(running).await;
        LiveStopped {
            stopped: true,
            handoff,
        }
    }

    async fn shut(running: Running) {
        running.server.abort();
        let _ = running.stop.send(true);
        let _ = tokio::time::timeout(STOP_GRACE, running.stream).await;
    }

    pub fn query<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Option<Answer>> {
        Box::pin(async move {
            match request {
                Request::HandoffWait(args) => Some(self.wait(args).await.and_then(Reply::json)),
                _ => None,
            }
        })
    }
}

#[cfg(test)]
mod takeover_tests;
#[cfg(test)]
mod tests;
