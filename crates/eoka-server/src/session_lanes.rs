use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eoka_protocol::{operation_by_cmd, Request, TabNewArgs};
use tokio::sync::{oneshot, watch, Notify, OwnedSemaphorePermit, Semaphore};

use crate::engine::another_call_may_satisfy;
use crate::runtime::lanes::{only_reads, Lane, Lanes, Overtakes};
use crate::runtime::{called_function, runs_beside_waits, Turn};
use crate::sync::lock;

mod page_free;

const MAX_APART: usize = 32;

pub fn tab_loads_at_once() -> usize {
    static LIMIT: LazyLock<usize> = LazyLock::new(|| {
        std::thread::available_parallelism()
            .map_or(2, |processors| processors.get() * 2)
            .clamp(2, 8)
    });
    *LIMIT
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admission {
    lane: Lane,
    apart: bool,
    overtakes: Overtakes,
}

fn acts_or_waits(request: &Request) -> bool {
    let command = match request {
        Request::ActionCommand(action) => &action.command,
        _ => request.cmd(),
    };
    operation_by_cmd(command).is_some_and(|operation| runs_beside_waits(operation.path))
}

impl Admission {
    pub fn whole_session() -> Self {
        Self {
            lane: Lane::Barrier,
            apart: false,
            overtakes: Overtakes::Nothing,
        }
    }

    pub fn loading_tab(url: &str) -> Self {
        Self {
            lane: Lane::TabLoad(crate::url_policy::cookie_site(url)),
            apart: false,
            overtakes: Overtakes::Nothing,
        }
    }

    pub fn touching_nothing() -> Self {
        Self {
            lane: Lane::Independent,
            apart: false,
            overtakes: Overtakes::Nothing,
        }
    }

    pub fn of(request: &Request, tab: Option<&str>) -> Self {
        let http_method = match request {
            Request::Fetch(args) => args.method.as_deref(),
            _ => None,
        };
        let on_tab = || {
            tab.map_or(Lane::Independent, |tab| {
                Lane::on_page(request.cmd(), http_method, tab.to_owned())
            })
        };
        if let Request::TabNew(TabNewArgs { url: Some(url), .. }) = request {
            return Self::loading_tab(url);
        }
        let called = match request {
            Request::Eval(args) if page_free::only_fetches_and_computes(args) => {
                called_function(&request.args_json())
            }
            _ => None,
        };
        if let (Some(function), Some(tab)) = (called, tab) {
            return Self {
                lane: Lane::PageScript(tab.to_owned(), function),
                apart: true,
                overtakes: Overtakes::Nothing,
            };
        }
        let (lane, apart) = match request {
            Request::Fetch(_) if only_reads(http_method) => (on_tab(), true),
            Request::Wait(args) if !another_call_may_satisfy(args) => (on_tab(), true),
            Request::Wait(_) | Request::NetworkWait(_) => (
                tab.map_or(Lane::Independent, |tab| Lane::PageLook(tab.to_owned())),
                true,
            ),
            Request::Text
            | Request::Read(_)
            | Request::Extract(_)
            | Request::Content
            | Request::Info
            | Request::GetText(_)
            | Request::GetAttribute(_)
            | Request::Exists(_)
            | Request::Frames
            | Request::Find(_)
            | Request::Snapshot(_) => (on_tab(), true),
            Request::ActionCommand(action) if action.command == "download_start" => {
                (Lane::Barrier, false)
            }
            Request::Open(args) if args.load_state.is_some() => (Lane::Barrier, false),
            Request::AgentObserve(_)
            | Request::AgentStep(_)
            | Request::ActionCommand(_)
            | Request::ActionPerform(_)
            | Request::Open(_)
            | Request::Eval(_)
            | Request::Exec(_)
            | Request::FrameEval(_)
            | Request::Screenshot(_)
            | Request::Scroll(_)
            | Request::ClickShadow(_)
            | Request::MouseDown(_)
            | Request::MouseMove(_)
            | Request::MouseUp(_)
            | Request::KeyDown(_)
            | Request::KeyUp(_)
            | Request::ReleaseAllInputs
            | Request::Console(_)
            | Request::Errors(_)
            | Request::Storage(_) => (on_tab(), false),
            action if action.is_convenience_action() => (on_tab(), false),
            Request::TabClose(args) => (Lane::Page(args.tab_id.clone()), false),
            Request::TabList
            | Request::TabNew(_)
            | Request::TabSwitch(_)
            | Request::TabAttach(_)
            | Request::DialogAccept(_)
            | Request::DialogDismiss
            | Request::SessionHello
            | Request::OperationGet(_)
            | Request::OperationList(_)
            | Request::OperationWait(_)
            | Request::OperationCancel(_)
            | Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)
            | Request::HandoffWait(_) => (Lane::Independent, false),
            _ => (Lane::Barrier, false),
        };
        Self {
            overtakes: match request {
                Request::DialogAccept(_) | Request::DialogDismiss => Overtakes::ItsPage,
                _ if lane != Lane::Barrier && acts_or_waits(request) => Overtakes::Waits,
                _ => Overtakes::Nothing,
            },
            lane,
            apart,
        }
    }

    pub fn runs_apart(&self) -> bool {
        self.apart
    }

    fn is_bounded(&self) -> bool {
        self.apart && !matches!(self.lane, Lane::PageLook(_))
    }
}

struct Waiting {
    name: String,
    start: oneshot::Sender<Slot>,
}

struct Running {
    ticket: u64,
    name: String,
    since: Instant,
    wanted: Arc<Notify>,
}

struct Queue {
    lanes: Lanes<Waiting>,
    running: Vec<Running>,
}

struct Shared {
    queue: Mutex<Queue>,
    apart: Arc<Semaphore>,
    stopping: watch::Sender<bool>,
}

impl Shared {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        lock(&self.queue)
    }

    fn advance(self: &Arc<Self>) {
        let mut starting = Vec::new();
        {
            let mut queue = self.queue();
            while queue
                .lanes
                .withdraw(|waiting| waiting.start.is_closed())
                .is_some()
            {}
            for (ticket, waiting) in queue.lanes.ready() {
                let wanted = Arc::new(Notify::new());
                queue.running.push(Running {
                    ticket,
                    name: waiting.name,
                    since: Instant::now(),
                    wanted: wanted.clone(),
                });
                let slot = Slot {
                    ticket,
                    wanted,
                    shared: self.clone(),
                };
                starting.push((waiting.start, slot));
            }
            for ticket in queue.lanes.wanted() {
                if let Some(holder) = queue.running.iter().find(|entry| entry.ticket == ticket) {
                    holder.wanted.notify_one();
                }
            }
        }
        for (start, slot) in starting {
            let _ = start.send(slot);
        }
    }

    fn leave(self: &Arc<Self>, ticket: u64) {
        self.queue().lanes.leave(ticket);
        self.advance();
    }
}

#[derive(Clone)]
pub struct SessionLanes {
    shared: Arc<Shared>,
}

impl Default for SessionLanes {
    fn default() -> Self {
        Self {
            shared: Arc::new(Shared {
                queue: Mutex::new(Queue {
                    lanes: Lanes::with_scripts_holding_every_page(),
                    running: Vec::new(),
                }),
                apart: Arc::new(Semaphore::new(MAX_APART)),
                stopping: watch::channel(false).0,
            }),
        }
    }
}

impl SessionLanes {
    pub fn enter(&self, admission: Admission, name: &str) -> Place {
        let (start, started) = oneshot::channel();
        let apart = admission.is_bounded().then(|| self.shared.apart.clone());
        let lane = admission.lane;
        let waiting = Waiting {
            name: name.to_owned(),
            start,
        };
        self.shared
            .queue()
            .lanes
            .admit_past(admission.overtakes, lane, None, waiting);
        self.shared.advance();
        Place {
            started,
            apart,
            shared: self.shared.clone(),
        }
    }

    pub fn occupant(&self, delayed: Option<&Admission>) -> Option<(String, Duration)> {
        let queue = self.shared.queue();
        queue
            .running
            .iter()
            .filter(|running| {
                delayed.is_none_or(|call| {
                    queue
                        .lanes
                        .delays(running.ticket, &call.lane, call.overtakes)
                })
            })
            .min_by_key(|running| running.since)
            .map(|running| (running.name.clone(), running.since.elapsed()))
    }

    pub fn stop(&self) {
        self.shared.stopping.send_replace(true);
    }

    pub async fn stopping(&self) {
        let mut stopping = self.shared.stopping.subscribe();
        let _ = stopping.wait_for(|stopping| *stopping).await;
    }
}

pub struct Place {
    started: oneshot::Receiver<Slot>,
    apart: Option<Arc<Semaphore>>,
    shared: Arc<Shared>,
}

impl Place {
    pub async fn ready(mut self) -> Pass {
        let Ok(slot) = (&mut self.started).await else {
            return std::future::pending().await;
        };
        let permit = match self.apart.take() {
            Some(apart) => apart.acquire_owned().await.ok(),
            None => None,
        };
        Pass {
            slot,
            _permit: permit,
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.started.close();
        drop(self.started.try_recv());
        self.shared.advance();
    }
}

pub struct Pass {
    slot: Slot,
    _permit: Option<OwnedSemaphorePermit>,
}

impl Pass {
    pub(crate) fn turn(&self) -> Turn {
        let (ticket, shared) = (self.slot.ticket, self.slot.shared.clone());
        Turn::new(self.slot.wanted.clone(), move || shared.leave(ticket))
    }
}

struct Slot {
    ticket: u64,
    wanted: Arc<Notify>,
    shared: Arc<Shared>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        {
            let mut queue = self.shared.queue();
            queue.lanes.finish(self.ticket);
            queue.running.retain(|entry| entry.ticket != self.ticket);
        }
        self.shared.advance();
    }
}

#[cfg(test)]
mod tests;
