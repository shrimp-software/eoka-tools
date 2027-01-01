use std::collections::HashSet;
use std::future::IntoFuture;
use std::sync::Arc;
use std::time::Duration;

use eoka::cdp::{CdpEvent, Transport};
use eoka::{ErrorCode, Expectation, Page, SessionId};
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::{sleep, sleep_until, Instant};

const HEAD_START: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waited {
    NothingNew,
    Quiet,
    InVain,
}

#[derive(Debug)]
struct Requests {
    top: String,
    open: HashSet<String>,
    loading: bool,
    moved_within: bool,
    last: Option<Instant>,
}

struct Ask {
    quiet: Duration,
    deadline: Instant,
    learn: bool,
    answer: oneshot::Sender<Waited>,
}

#[derive(Debug)]
struct Gone;

impl Requests {
    fn new(top: String) -> Self {
        Self {
            top,
            open: HashSet::new(),
            loading: false,
            moved_within: false,
            last: None,
        }
    }

    fn apply(&mut self, method: &str, params: &Value, now: Instant) -> Result<(), Gone> {
        let on_top = params["frameId"] == *self.top;
        let id = || params["requestId"].as_str().unwrap_or_default();
        match method {
            "Network.requestWillBeSent" if on_top => {
                if matches!(params["type"].as_str(), Some("Fetch" | "XHR")) {
                    self.open.insert(id().to_owned());
                    self.last = Some(now);
                }
            }
            "Network.loadingFinished" | "Network.loadingFailed" => {
                if self.open.remove(id()) {
                    self.last = Some(now);
                }
            }
            "Page.frameStartedLoading" if on_top => {
                self.loading = true;
                self.moved_within = false;
            }
            "Page.navigatedWithinDocument" if on_top => self.moved_within = true,
            "Page.frameStoppedLoading" if on_top => {
                self.loading = false;
                if !std::mem::take(&mut self.moved_within) {
                    self.last = Some(now);
                }
            }
            "Page.frameNavigated" if params["frame"]["id"] == *self.top => return Err(Gone),
            "Inspector.targetCrashed" | "Inspector.detached" => return Err(Gone),
            _ => {}
        }
        Ok(())
    }

    fn answer(
        &mut self,
        quiet: Duration,
        deadline: Instant,
        now: Instant,
    ) -> Result<Waited, Instant> {
        if !self.loading && self.open.is_empty() {
            let Some(last) = self.last else {
                return Ok(Waited::NothingNew);
            };
            if last + quiet <= now {
                self.last = None;
                return Ok(Waited::Quiet);
            }
            if now < deadline {
                return Err(deadline.min(last + quiet));
            }
        }
        if now < deadline {
            return Err(deadline);
        }
        Ok(Waited::InVain)
    }

    fn give_up(&mut self) {
        self.open.clear();
        self.loading = false;
        self.last = None;
    }
}

async fn follow(
    session: SessionId,
    mut requests: Requests,
    mut events: broadcast::Receiver<Arc<CdpEvent>>,
    mut asks: mpsc::UnboundedReceiver<Ask>,
) -> Option<()> {
    let mut ask: Option<Ask> = None;
    let mut wake = Instant::now();
    loop {
        tokio::select! {
            biased;
            event = events.recv() => {
                let event = event.ok()?;
                if event.session_id.as_ref() != Some(&session) {
                    continue;
                }
                requests.apply(&event.method, &event.params, Instant::now()).ok()?;
            }
            asked = asks.recv(), if ask.is_none() => ask = Some(asked?),
            () = sleep_until(wake), if ask.is_some() => {}
        }
        let Some(Ask {
            quiet,
            deadline,
            learn,
            ..
        }) = ask
        else {
            continue;
        };
        match requests.answer(quiet, deadline, Instant::now()) {
            Err(later) => wake = later,
            Ok(waited) => {
                if waited == Waited::InVain && learn {
                    requests.give_up();
                }
                if let Some(ask) = ask.take() {
                    let _ = ask.answer.send(waited);
                }
            }
        }
    }
}

pub(crate) struct Newer {
    transport: Arc<Transport>,
    session: SessionId,
    asks: mpsc::UnboundedSender<Ask>,
    follower: tokio::task::JoinHandle<Option<()>>,
}

impl Newer {
    async fn follow(page: &Page) -> eoka::Result<Self> {
        let transport = page.session().transport();
        let events = transport.subscribe();
        let attached: Value = transport
            .send(
                "Target.attachToTarget",
                &json!({ "targetId": page.target_id(), "flatten": true }),
            )
            .await?;
        let session = SessionId::from(attached["sessionId"].as_str().unwrap_or_default());
        let requests = Requests::new(page.target_id().as_str().to_owned());
        let (asks, asked) = mpsc::unbounded_channel();
        let newer = Self {
            transport: transport.clone(),
            session: session.clone(),
            asks,
            follower: tokio::spawn(follow(session, requests, events, asked)),
        };
        crate::script::follow_requests(transport, &newer.session).await?;
        Ok(newer)
    }

    pub async fn ended(&self, quiet: Duration, budget: Duration, learn: bool) -> Option<Waited> {
        let (answer, waited) = oneshot::channel();
        let deadline = Instant::now() + budget;
        let ask = Ask {
            quiet,
            deadline,
            learn,
            answer,
        };
        self.asks.send(ask).ok()?;
        waited.await.ok()
    }
}

impl Drop for Newer {
    fn drop(&mut self) {
        self.follower.abort();
        let transport = self.transport.clone();
        let session = self.session.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _ = transport
                    .send::<_, Value>("Target.detachFromTarget", &json!({ "sessionId": session }))
                    .await;
            });
        }
    }
}

pub(crate) async fn quiet_or_newer(
    page: &Page,
    quiet: Duration,
    budget: Duration,
    learn: bool,
) -> (Waited, Option<Newer>) {
    let idle = page
        .wait_until(Expectation::network_idle(quiet))
        .timeout(budget)
        .into_future();
    let newer = async {
        sleep(budget.saturating_sub(HEAD_START)).await;
        if learn {
            Newer::follow(page).await.ok()
        } else {
            None
        }
    };
    tokio::pin!(idle, newer);
    let (waited, early) = tokio::select! {
        biased;
        waited = &mut idle => (waited, None),
        early = &mut newer => (idle.await, Some(early)),
    };
    match waited {
        Ok(()) => (Waited::Quiet, None),
        Err(error) if error.code() != ErrorCode::Timeout => (Waited::InVain, None),
        Err(_) => match early {
            Some(newer) => (Waited::InVain, newer),
            None => (Waited::InVain, newer.await),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Duration = Duration::from_millis(200);

    struct Followed {
        requests: Requests,
        zero: Instant,
    }

    impl Followed {
        fn new() -> Self {
            Self {
                requests: Requests::new("top".into()),
                zero: Instant::now(),
            }
        }

        fn at(&self, ms: u64) -> Instant {
            self.zero + Duration::from_millis(ms)
        }

        fn event(&mut self, ms: u64, method: &str, id: &str) -> Result<(), Gone> {
            let params = json!({ "requestId": id, "frameId": "top", "type": "Fetch", "frame": { "id": "top" } });
            self.requests.apply(method, &params, self.at(ms))
        }

        fn asked(&mut self, ms: u64) -> Option<Waited> {
            let (deadline, now) = (self.at(1500), self.at(ms));
            self.requests.answer(QUIET, deadline, now).ok()
        }
    }

    #[test]
    fn only_requests_newer_than_the_one_given_up_are_waited_for() {
        let mut page = Followed::new();
        assert_eq!(page.asked(0), Some(Waited::NothingNew));
        page.event(10, "Network.requestWillBeSent", "item").unwrap();
        page.event(20, "Network.loadingFinished", "poll").unwrap();
        assert_eq!(page.asked(1000), None);
        page.event(1100, "Network.loadingFinished", "item").unwrap();
        assert_eq!(page.asked(1200), None);
        assert_eq!(page.asked(1300), Some(Waited::Quiet));
        assert_eq!(page.asked(1301), Some(Waited::NothingNew));
        page.event(1310, "Network.requestWillBeSent", "stream")
            .unwrap();
        assert_eq!(page.asked(1500), Some(Waited::InVain));
        assert_eq!(page.asked(1501), Some(Waited::InVain));
        page.requests.give_up();
        assert_eq!(page.asked(1502), Some(Waited::NothingNew));
    }

    #[test]
    fn a_page_that_loads_is_waited_for_but_not_a_move_within_it() {
        let mut page = Followed::new();
        for method in [
            "Page.frameStartedLoading",
            "Page.navigatedWithinDocument",
            "Page.frameStoppedLoading",
        ] {
            page.event(0, method, "").unwrap();
        }
        assert_eq!(page.asked(1), Some(Waited::NothingNew));
        page.event(2, "Page.frameStartedLoading", "").unwrap();
        assert_eq!(page.asked(900), None);
        page.event(901, "Page.frameNavigated", "").unwrap_err();
    }
}
