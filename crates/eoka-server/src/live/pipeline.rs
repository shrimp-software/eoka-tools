use std::collections::VecDeque;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use eoka::cdp::Transport;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use serde_json::{json, Value};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
const SETTLE_TIMEOUT: Duration = Duration::from_secs(2);
pub const MAX_IN_FLIGHT: usize = 128;
pub const MAX_MOVES_IN_FLIGHT: usize = 16;
const MAX_QUEUED: usize = 64;

pub type Command = (&'static str, Value);

pub enum ViewerInput {
    Events { viewer: u64, events: Vec<Command> },
    Left { viewer: u64 },
}

#[derive(Clone)]
pub struct PageSession {
    pub transport: Arc<Transport>,
    pub id: eoka::SessionId,
}

impl PageSession {
    pub async fn send(&self, method: &str, params: Value) -> Result<Value, String> {
        let sent = self.transport.send_to_session(&self.id, method, &params);
        match tokio::time::timeout(COMMAND_TIMEOUT, sent).await {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(_) => Err(format!("{method} timed out")),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Move,
    Button,
    Wheel,
    Key,
}

fn event_type(params: &Value) -> &str {
    params["type"].as_str().unwrap_or_default()
}

fn kind((method, params): &Command) -> Kind {
    match event_type(params) {
        "mouseMoved" => Kind::Move,
        "mouseWheel" => Kind::Wheel,
        _ if *method == "Input.dispatchMouseEvent" => Kind::Button,
        _ => Kind::Key,
    }
}

fn control(params: &Value) -> (&Value, &Value) {
    let named = params["code"].as_str().is_some_and(|code| !code.is_empty());
    (
        &params["button"],
        if named {
            &params["code"]
        } else {
            &params["key"]
        },
    )
}

struct Held {
    viewer: u64,
    release: Command,
}

enum Step {
    Send {
        viewer: u64,
        batch: u64,
        event: Command,
    },
    ReleaseHeldBy(u64),
}

pub struct Reply {
    batch: Option<u64>,
    kind: Kind,
    result: Result<Value, String>,
}

pub struct InputPipeline {
    session: PageSession,
    queue: VecDeque<Step>,
    replies: FuturesUnordered<BoxFuture<'static, Reply>>,
    batches: u64,
    moves_in_flight: usize,
    buttons_in_flight: usize,
    held: Vec<Held>,
    pointer: (Value, Value),
}

impl InputPipeline {
    pub fn new(session: PageSession) -> Self {
        Self {
            session,
            queue: VecDeque::new(),
            replies: FuturesUnordered::new(),
            batches: 0,
            moves_in_flight: 0,
            buttons_in_flight: 0,
            held: Vec::new(),
            pointer: (json!(0), json!(0)),
        }
    }

    pub fn has_room(&self) -> bool {
        self.queue.len() < MAX_QUEUED
    }

    pub fn accept(&mut self, input: ViewerInput) {
        match input {
            ViewerInput::Events { viewer, events } => {
                self.batches += 1;
                for event in events {
                    if kind(&event) == Kind::Move {
                        self.drop_unsent_move();
                    }
                    self.queue.push_back(Step::Send {
                        viewer,
                        batch: self.batches,
                        event,
                    });
                }
            }
            ViewerInput::Left { viewer } => self.queue.push_back(Step::ReleaseHeldBy(viewer)),
        }
        self.pump();
    }

    pub async fn next_reply(&mut self) -> Option<Reply> {
        self.replies.next().await
    }

    pub fn finish(&mut self, reply: Reply) {
        self.settle(reply);
        self.pump();
    }

    pub fn release_all_when_idle(&mut self) {
        if self.queue.is_empty() {
            self.release(|_| true);
        }
    }

    pub async fn drain(&mut self) {
        let answered = self.wait_for_replies().await;
        self.queue.clear();
        self.release(|_| true);
        if answered {
            self.wait_for_replies().await;
        }
    }

    async fn wait_for_replies(&mut self) -> bool {
        loop {
            match tokio::time::timeout(SETTLE_TIMEOUT, self.next_reply()).await {
                Ok(Some(reply)) => self.finish(reply),
                Ok(None) => return true,
                Err(_) => return false,
            }
        }
    }

    fn drop_unsent_move(&mut self) {
        if let Some(Step::Send { event, .. }) = self.queue.back() {
            if kind(event) == Kind::Move {
                self.queue.pop_back();
            }
        }
    }

    fn next_is_ready(&self) -> bool {
        match self.queue.front() {
            None => false,
            Some(Step::ReleaseHeldBy(_)) => true,
            Some(Step::Send { event, .. }) => {
                self.replies.len() < MAX_IN_FLIGHT
                    && match kind(event) {
                        Kind::Move => {
                            self.moves_in_flight < MAX_MOVES_IN_FLIGHT || self.queue.len() > 1
                        }
                        Kind::Key => self.buttons_in_flight == 0,
                        Kind::Button | Kind::Wheel => true,
                    }
            }
        }
    }

    fn pump(&mut self) {
        while self.next_is_ready() {
            match self.queue.pop_front() {
                Some(Step::Send {
                    viewer,
                    batch,
                    event,
                }) => {
                    self.track(viewer, &event);
                    self.dispatch(Some(batch), event);
                }
                Some(Step::ReleaseHeldBy(viewer)) => self.release(|held| held.viewer == viewer),
                None => break,
            }
        }
    }

    fn dispatch(&mut self, batch: Option<u64>, event: Command) {
        let kind = kind(&event);
        let session = self.session.clone();
        let mut reply: BoxFuture<'static, Reply> = Box::pin(async move {
            let (method, params) = event;
            Reply {
                batch,
                kind,
                result: session.send(method, params).await,
            }
        });
        match kind {
            Kind::Move => self.moves_in_flight += 1,
            Kind::Button => self.buttons_in_flight += 1,
            Kind::Wheel | Kind::Key => {}
        }
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match reply.as_mut().poll(&mut context) {
            Poll::Ready(reply) => self.settle(reply),
            Poll::Pending => self.replies.push(reply),
        }
    }

    fn settle(&mut self, reply: Reply) {
        match reply.kind {
            Kind::Move => self.moves_in_flight -= 1,
            Kind::Button => self.buttons_in_flight -= 1,
            Kind::Wheel | Kind::Key => {}
        }
        if let Err(error) = reply.result {
            tracing::debug!("live view input failed: {error}");
            if let Some(failed) = reply.batch {
                self.drop_rest_of(failed);
            }
        }
    }

    fn drop_rest_of(&mut self, failed: u64) {
        let mut dropping = false;
        self.queue.retain(|step| match step {
            Step::Send { batch, event, .. } if *batch == failed => {
                dropping |= event_type(&event.1) != "keyUp";
                !dropping
            }
            _ => true,
        });
    }

    fn track(&mut self, viewer: u64, event: &Command) {
        let (method, params) = event;
        if kind(event) != Kind::Key {
            self.pointer = (params["x"].clone(), params["y"].clone());
        }
        let release = match event_type(params) {
            "mousePressed" => Some(json!({
                "type": "mouseReleased",
                "button": params["button"],
                "buttons": 0,
                "clickCount": params["clickCount"],
                "pointerType": "mouse",
            })),
            "keyDown" | "rawKeyDown" => Some(json!({
                "type": "keyUp",
                "key": params["key"],
                "code": params["code"],
                "windowsVirtualKeyCode": params["windowsVirtualKeyCode"],
            })),
            "mouseReleased" | "keyUp" => None,
            _ => return,
        };
        self.held
            .retain(|held| control(&held.release.1) != control(params));
        if let Some(release) = release {
            self.held.push(Held {
                viewer,
                release: (method, release),
            });
        }
    }

    fn release(&mut self, wanted: impl Fn(&Held) -> bool) {
        let (released, kept) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|held| wanted(held));
        self.held = kept;
        let released: Vec<Held> = released;
        for held in released {
            let mut event = held.release;
            if kind(&event) == Kind::Button {
                event.1["x"] = self.pointer.0.clone();
                event.1["y"] = self.pointer.1.clone();
            }
            self.dispatch(None, event);
        }
    }
}
