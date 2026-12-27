use std::collections::VecDeque;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use eoka::cdp::Transport;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use serde_json::{json, Value};

use super::Shared;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
const SETTLE_TIMEOUT: Duration = Duration::from_secs(2);
pub const MAX_IN_FLIGHT: usize = 16;
const MAX_QUEUED: usize = 1024;

pub type Command = (&'static str, Value);

pub enum ViewerInput {
    Events { viewer: u64, events: Vec<Command> },
    Left { viewer: u64 },
    HandBack(HandBack),
}

pub struct HandBack {
    shared: Arc<Shared>,
    requested_at_ms: u64,
    note: Option<String>,
}

impl HandBack {
    pub fn of_open_handoff(shared: &Arc<Shared>, note: Option<String>) -> Option<Self> {
        let requested_at_ms = shared.status.borrow().open_handoff()?.requested_at_ms;
        Some(Self {
            shared: shared.clone(),
            requested_at_ms,
            note,
        })
    }
}

impl Drop for HandBack {
    fn drop(&mut self) {
        self.shared
            .hand_back(self.requested_at_ms, self.note.take());
    }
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

fn is_passive(kind: Kind) -> bool {
    matches!(kind, Kind::Move | Kind::Wheel)
}

fn is_release(params: &Value) -> bool {
    matches!(event_type(params), "mouseReleased" | "keyUp")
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
    HandBack(HandBack),
}

pub struct Reply {
    batch: Option<u64>,
    kind: Kind,
    result: Result<Value, String>,
}

pub struct InputPipeline {
    shared: Arc<Shared>,
    session: PageSession,
    queue: VecDeque<Step>,
    replies: FuturesUnordered<BoxFuture<'static, Reply>>,
    batches: u64,
    passive_in_flight: usize,
    pressed_last: Option<Value>,
    held: Vec<Held>,
    pointer: (Value, Value),
}

impl InputPipeline {
    pub fn new(shared: Arc<Shared>, session: PageSession) -> Self {
        Self {
            shared,
            session,
            queue: VecDeque::new(),
            replies: FuturesUnordered::new(),
            batches: 0,
            passive_in_flight: 0,
            pressed_last: None,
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
            ViewerInput::HandBack(hand_back) => self.queue.push_back(Step::HandBack(hand_back)),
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

    fn cancel(&mut self) {
        self.queue.clear();
        self.release(|_| true);
    }

    pub async fn drain(&mut self) {
        let answered = self.wait_for_replies().await;
        self.cancel();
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
        let idle = self.replies.is_empty();
        match self.queue.front() {
            None => false,
            Some(Step::ReleaseHeldBy(_) | Step::HandBack(_)) => idle,
            Some(Step::Send { event, .. }) => match kind(event) {
                Kind::Move | Kind::Wheel => {
                    self.replies.len() == self.passive_in_flight
                        && self.passive_in_flight < MAX_IN_FLIGHT
                }
                Kind::Button | Kind::Key => idle || self.completes_the_press_in_flight(event),
            },
        }
    }

    fn completes_the_press_in_flight(&self, (method, params): &Command) -> bool {
        is_release(params) && self.pressed_last == Some(json!([method, control(params)]))
    }

    pub fn pump(&mut self) {
        loop {
            if !self.shared.status.borrow().control() {
                return self.cancel();
            }
            if !self.next_is_ready() {
                return;
            }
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
                Some(Step::HandBack(hand_back)) if !self.held.is_empty() => {
                    self.queue.push_front(Step::HandBack(hand_back));
                    self.release(|_| true);
                }
                Some(Step::HandBack(_)) | None => {}
            }
        }
    }

    fn dispatch(&mut self, batch: Option<u64>, event: Command) {
        let kind = kind(&event);
        self.passive_in_flight += usize::from(is_passive(kind));
        self.pressed_last = (!is_passive(kind) && !is_release(&event.1))
            .then(|| json!([event.0, control(&event.1)]));
        let session = self.session.clone();
        let mut reply: BoxFuture<'static, Reply> = Box::pin(async move {
            let (method, params) = event;
            Reply {
                batch,
                kind,
                result: session.send(method, params).await,
            }
        });
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match reply.as_mut().poll(&mut context) {
            Poll::Ready(reply) => self.settle(reply),
            Poll::Pending => self.replies.push(reply),
        }
    }

    fn settle(&mut self, reply: Reply) {
        self.passive_in_flight -= usize::from(is_passive(reply.kind));
        if let Err(error) = reply.result {
            tracing::debug!("live view input failed: {error}");
            match reply.batch {
                Some(_) if self.is_handing_back() => self.cancel(),
                Some(failed) => self.drop_rest_of(failed),
                None => {}
            }
        }
    }

    fn is_handing_back(&self) -> bool {
        self.queue
            .iter()
            .any(|step| matches!(step, Step::HandBack(_)))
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
