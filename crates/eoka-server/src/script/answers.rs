use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka::cdp::{CdpEvent, Transport};
use eoka::{Action, Expectation, Page, SessionId};
use eoka_protocol::ActionPerformArgs;
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;

use super::AFTER_TYPING;
use crate::sync::lock;

pub const ANSWER_LIMIT: Duration = Duration::from_secs(5);
const REACTION: Duration = Duration::from_millis(100);
const UNREAD: Duration = Duration::from_millis(500);
const SAME_ADDRESS_IN_A_ROW: usize = 3;

pub fn awaits_answer(request: &ActionPerformArgs) -> bool {
    request.exploratory
        || matches!(
            (&request.action, &request.options.expect),
            (Action::Click { .. }, Some(Expectation::Url { .. }))
        )
}

pub fn types(action: &Action) -> bool {
    matches!(action, Action::Fill { .. } | Action::Type { .. })
}

pub fn presses_key(action: &Action) -> bool {
    matches!(action, Action::PressKey { .. })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Load {
    Requested,
    Committed,
}

#[derive(Debug)]
struct Open {
    address: String,
    loader: String,
    frame: String,
    started: Instant,
    heard: Option<Instant>,
    document: Option<Load>,
    awaited: bool,
    renewed: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Answered,
    Until(Instant),
}

#[derive(Debug)]
struct Ledger {
    top: String,
    frame: Option<String>,
    open: HashMap<String, Open>,
    began: Instant,
    reacting_until: Option<Instant>,
    replaced: bool,
    lasting: HashSet<String>,
    unread: HashSet<String>,
    renewable: Vec<(String, Instant)>,
    saw_load: bool,
    in_a_row: HashMap<String, usize>,
}

impl Open {
    fn gives_up(&self) -> Instant {
        let limit = self.started + ANSWER_LIMIT;
        match self.heard {
            Some(heard) if self.document.is_none() => limit.min(heard + UNREAD),
            _ => limit,
        }
    }
}

fn address(params: &Value) -> Option<String> {
    let request = &params["request"];
    let url = request["url"].as_str()?;
    let place = url.split(['?', '#']).next().unwrap_or(url);
    Some(format!(
        "{} {place}",
        request["method"].as_str().unwrap_or_default()
    ))
}

fn text<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params[key].as_str()
}

fn endless(mime: &str) -> bool {
    matches!(mime, "text/event-stream" | "application/x-ndjson")
}

impl Ledger {
    fn new(top: String, now: Instant) -> Self {
        Self {
            top,
            frame: None,
            open: HashMap::new(),
            began: now,
            reacting_until: None,
            replaced: false,
            lasting: HashSet::new(),
            unread: HashSet::new(),
            renewable: Vec::new(),
            saw_load: false,
            in_a_row: HashMap::new(),
        }
    }

    fn begin(&mut self, frame: Option<&str>, now: Instant) {
        self.frame = frame.map(str::to_owned);
        self.began = now;
        self.reacting_until = None;
        self.replaced = false;
        self.renewable.clear();
        self.in_a_row.clear();
        for request in self.open.values_mut() {
            request.awaited = false;
        }
    }

    fn sent(&mut self, reaction: Duration, now: Instant) {
        self.reacting_until = Some(now + reaction);
    }

    fn react(&mut self, now: Instant) {
        self.reacting_until = self.reacting_until.map(|until| until.max(now + REACTION));
    }

    fn heard(&mut self, id: &str, now: Instant) {
        let Some(request) = self.open.get_mut(id) else {
            return;
        };
        request.heard = Some(now);
        if request.awaited && self.unread.contains(&request.address) {
            request.awaited = false;
            self.react(now);
        }
    }

    fn await_all_open(&mut self, now: Instant) -> (bool, bool) {
        self.replaced = false;
        self.reacting_until = Some(now);
        for request in self.open.values_mut() {
            let watched = request.frame == self.top || self.frame.as_ref() == Some(&request.frame);
            request.awaited =
                watched && !request.renewed && !self.lasting.contains(&request.address);
        }
        let open = self.open.values().any(|request| request.awaited);
        (self.saw_load, open)
    }

    fn requested(&mut self, params: &Value, now: Instant) {
        let (Some(id), Some(frame), Some(address)) = (
            text(params, "requestId"),
            text(params, "frameId"),
            address(params),
        ) else {
            return;
        };
        if self.open.contains_key(id) {
            return;
        }
        let document = match text(params, "type") {
            Some("Fetch" | "XHR" | "Script") => None,
            Some("Document") if frame == self.top => Some(Load::Requested),
            _ => return,
        };
        let renewed = self
            .renewable
            .iter()
            .position(|(ended, at)| *ended == address && now <= *at + REACTION)
            .map(|position| self.renewable.swap_remove(position))
            .is_some();
        let watched = frame == self.top || self.frame.as_deref() == Some(frame);
        let in_time = self.reacting_until.is_none_or(|until| now <= until);
        let row = self.in_a_row.entry(address.clone()).or_default();
        let awaited = watched
            && in_time
            && !renewed
            && *row < SAME_ADDRESS_IN_A_ROW
            && !self.lasting.contains(&address);
        *row += usize::from(awaited);
        self.open.insert(
            id.to_owned(),
            Open {
                address,
                loader: text(params, "loaderId").unwrap_or_default().to_owned(),
                frame: frame.to_owned(),
                started: now,
                heard: None,
                document,
                awaited,
                renewed,
            },
        );
    }

    fn ended(&mut self, id: &str, now: Instant) {
        let Some(request) = self.open.remove(id) else {
            return;
        };
        if now.duration_since(request.started) >= ANSWER_LIMIT {
            self.lasting.insert(request.address.clone());
        } else {
            self.lasting.remove(&request.address);
        }
        self.unread.remove(&request.address);
        if request.awaited {
            self.react(now);
        }
        if request.started < self.began && !request.awaited {
            self.renewable.push((request.address, now));
        }
    }

    fn committed(&mut self, frame: &Value) {
        if text(frame, "id") != Some(&self.top) {
            return;
        }
        self.saw_load = true;
        let loader = text(frame, "loaderId").unwrap_or_default();
        self.open.retain(|_, request| request.loader == loader);
        let mut requested = false;
        for request in self.open.values_mut() {
            if request.document.is_some() {
                request.document = Some(Load::Committed);
                requested = true;
            }
        }
        self.replaced |= !requested;
    }

    fn parsed(&mut self) {
        let began = self.began;
        let mut replaced = false;
        self.open.retain(|_, request| {
            let parsed = request.document == Some(Load::Committed);
            replaced |= parsed && request.started >= began;
            !parsed
        });
        self.replaced |= replaced;
    }

    fn apply(&mut self, method: &str, params: &Value, now: Instant) {
        match method {
            "Network.requestWillBeSent" => self.requested(params, now),
            "Network.responseReceived" | "Network.dataReceived" => {
                if let Some(id) = text(params, "requestId") {
                    if params["response"]["mimeType"].as_str().is_some_and(endless) {
                        self.ended(id, now);
                    } else {
                        self.heard(id, now);
                    }
                }
            }
            "Network.loadingFinished" => {
                if let Some(id) = text(params, "requestId") {
                    let document = self
                        .open
                        .get(id)
                        .is_some_and(|request| request.document.is_some());
                    if !document {
                        self.ended(id, now);
                    }
                }
            }
            "Network.loadingFailed" => {
                if let Some(id) = text(params, "requestId") {
                    self.ended(id, now);
                }
            }
            "Page.frameNavigated" => self.committed(&params["frame"]),
            "Page.domContentEventFired" => self.parsed(),
            "Inspector.targetCrashed" | "Inspector.detached" => self.open.clear(),
            _ => {}
        }
    }

    fn verdict(&mut self, now: Instant) -> Verdict {
        if self.replaced {
            return Verdict::Answered;
        }
        let mut given_up: Option<Instant> = None;
        for request in self.open.values_mut().filter(|request| request.awaited) {
            let unread = request.document.is_none()
                && request.heard.is_some_and(|heard| heard + UNREAD <= now);
            let limit = request.gives_up();
            if limit <= now {
                request.awaited = false;
                let learned = if unread {
                    &mut self.unread
                } else {
                    &mut self.lasting
                };
                learned.insert(request.address.clone());
            } else {
                given_up = Some(given_up.map_or(limit, |first| first.min(limit)));
            }
        }
        match (given_up, self.reacting_until) {
            (Some(limit), _) => Verdict::Until(limit),
            (None, Some(until)) if now < until => Verdict::Until(until),
            _ => Verdict::Answered,
        }
    }
}

struct Watched {
    page: Page,
    session: SessionId,
    ledger: Arc<Mutex<Ledger>>,
    changed: watch::Receiver<()>,
    follower: tokio::task::JoinHandle<()>,
}

async fn follow(
    session: SessionId,
    ledger: Arc<Mutex<Ledger>>,
    changed: watch::Sender<()>,
    mut events: broadcast::Receiver<Arc<CdpEvent>>,
) {
    loop {
        match events.recv().await {
            Ok(event) if event.session_id.as_ref() == Some(&session) => {
                lock(&ledger).apply(&event.method, &event.params, Instant::now());
            }
            Ok(_) => continue,
            Err(broadcast::error::RecvError::Lagged(_)) => lock(&ledger).open.clear(),
            Err(broadcast::error::RecvError::Closed) => return,
        }
        let _ = changed.send(());
    }
}

pub(crate) async fn follow_requests(
    transport: &Transport,
    session: &SessionId,
) -> eoka::Result<()> {
    let quiet = json!({
        "maxTotalBufferSize": 0,
        "maxResourceBufferSize": 0,
        "maxPostDataSize": 1,
    });
    let nothing = json!({});
    let (network, page) = tokio::join!(
        transport.send_to_session::<_, Value>(session, "Network.enable", &quiet),
        transport.send_to_session::<_, Value>(session, "Page.enable", &nothing),
    );
    network.and(page).map(drop)
}

impl Watched {
    async fn start(page: &Page) -> eoka::Result<Self> {
        let transport = page.session().transport();
        let events = transport.subscribe();
        let attached: Value = transport
            .send(
                "Target.attachToTarget",
                &json!({ "targetId": page.target_id(), "flatten": true }),
            )
            .await?;
        let session = SessionId::from(attached["sessionId"].as_str().unwrap_or_default());
        let ledger = Arc::new(Mutex::new(Ledger::new(
            page.target_id().as_str().to_owned(),
            Instant::now(),
        )));
        let (sender, changed) = watch::channel(());
        let watched = Self {
            page: page.clone(),
            session: session.clone(),
            ledger: ledger.clone(),
            changed,
            follower: tokio::spawn(follow(session, ledger, sender, events)),
        };
        follow_requests(transport, &watched.session).await?;
        Ok(watched)
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.follower.abort();
        let transport = self.page.session().transport().clone();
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

#[derive(Default)]
pub struct Answers {
    watched: Option<Watched>,
    typed: bool,
}

impl Answers {
    pub async fn begin(&mut self, page: Option<&Page>, frame: Option<&str>) {
        self.typed = false;
        let Some(page) = page else {
            self.watched = None;
            return;
        };
        let same = self
            .watched
            .as_ref()
            .is_some_and(|watched| watched.page.target_id() == page.target_id());
        if !same {
            self.watched = None;
            self.watched = Watched::start(page).await.ok();
        }
        if let Some(watched) = &self.watched {
            lock(&watched.ledger).begin(frame, Instant::now());
        }
    }

    pub async fn sent(&mut self, request: &ActionPerformArgs, paused: bool, limit: Duration) {
        self.typed = types(&request.action);
        if let Some(watched) = &self.watched {
            let reaction = if self.typed && !paused {
                AFTER_TYPING
            } else {
                REACTION
            };
            lock(&watched.ledger).sent(reaction, Instant::now());
        }
        if awaits_answer(request) {
            self.settled(limit).await;
        }
    }

    pub async fn before(&mut self, action: &Action, limit: Duration) {
        if self.typed && presses_key(action) {
            self.settled(limit).await;
        }
    }

    pub async fn outstanding(&self, limit: Duration) -> bool {
        let Some(watched) = &self.watched else {
            return false;
        };
        let started = Instant::now();
        let (saw_load, open) = lock(&watched.ledger).await_all_open(started);
        let unseen = async {
            if !saw_load {
                let _ = watched
                    .page
                    .wait_until(Expectation::network_idle(REACTION))
                    .timeout(limit)
                    .await;
            }
        };
        tokio::join!(self.settled(limit), unseen);
        open || started.elapsed() > REACTION * 2
    }

    async fn settled(&self, limit: Duration) {
        let Some(watched) = &self.watched else {
            return;
        };
        let deadline = Instant::now() + limit.min(ANSWER_LIMIT);
        let mut changed = watched.changed.clone();
        loop {
            changed.mark_unchanged();
            let now = Instant::now();
            let verdict = lock(&watched.ledger).verdict(now);
            let Verdict::Until(wake) = verdict else {
                return;
            };
            if now >= deadline {
                return;
            }
            tokio::select! {
                () = tokio::time::sleep_until(wake.min(deadline)) => {}
                changed = changed.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Page {
        ledger: Ledger,
        zero: Instant,
    }

    impl Page {
        fn new() -> Self {
            let zero = Instant::now();
            Self {
                ledger: Ledger::new("top".into(), zero),
                zero,
            }
        }

        fn at(&self, ms: u64) -> Instant {
            self.zero + Duration::from_millis(ms)
        }

        fn asks(&mut self, ms: u64, id: &str, path: &str) {
            self.sends(ms, id, path, "Fetch");
        }

        fn sends(&mut self, ms: u64, id: &str, path: &str, kind: &str) {
            let params = json!({
                "requestId": id, "loaderId": "old", "frameId": "top", "type": kind,
                "request": {"method": "GET", "url": format!("https://shop.test{path}")}
            });
            self.event(ms, "Network.requestWillBeSent", &params);
        }

        fn event(&mut self, ms: u64, method: &str, params: &Value) {
            self.ledger.apply(method, params, self.at(ms));
        }

        fn answered(&mut self, ms: u64, id: &str) {
            self.event(ms, "Network.loadingFinished", &json!({ "requestId": id }));
        }

        fn clicked(&mut self, ms: u64) {
            self.ledger.sent(REACTION, self.at(ms));
        }

        fn begin(&mut self, ms: u64) {
            self.ledger.begin(None, self.at(ms));
        }

        fn waits(&mut self, ms: u64) -> bool {
            self.ledger.verdict(self.at(ms)) != Verdict::Answered
        }
    }

    #[test]
    fn a_click_waits_for_its_requests_and_for_those_their_answers_send() {
        let mut page = Page::new();
        page.begin(0);
        page.asks(10, "save", "/save");
        page.clicked(20);
        assert!(page.waits(2000));
        page.answered(2000, "save");
        page.asks(2010, "list", "/list");
        assert!(page.waits(3000));
        page.answered(3000, "list");
        assert!(page.waits(3050));
        assert!(!page.waits(3100));
    }

    #[test]
    fn a_quiet_click_waits_only_for_the_page_to_react() {
        let mut page = Page::new();
        page.begin(0);
        page.clicked(20);
        assert!(page.waits(100));
        assert!(!page.waits(120));
    }

    #[test]
    fn requests_the_page_makes_by_itself_do_not_hold_up_a_step() {
        let mut page = Page::new();
        page.asks(0, "held", "/events?cursor=1");
        page.begin(100);
        page.clicked(110);
        page.answered(150, "held");
        page.asks(151, "renewed", "/events?cursor=2");
        assert!(!page.waits(210));
        page.asks(400, "poll", "/status");
        assert!(!page.waits(410));
    }

    #[test]
    fn a_busy_poll_holds_up_a_step_only_a_few_times() {
        let mut page = Page::new();
        page.begin(0);
        page.clicked(0);
        for turn in 0..20 {
            page.asks(turn * 60 + 10, &format!("poll{turn}"), "/tick");
            page.answered(turn * 60 + 50, &format!("poll{turn}"));
        }
        assert!(!page.waits(400));
    }

    #[test]
    fn a_request_that_never_ends_is_waited_for_once() {
        let mut page = Page::new();
        for (began, id) in [(0, "first"), (10_000, "second")] {
            page.begin(began);
            page.asks(began + 10, id, "/chat");
            page.clicked(began + 20);
            assert_eq!(page.waits(began + 4_000), id == "first");
            assert!(!page.waits(began + 5_010));
        }
    }

    #[test]
    fn a_stream_or_an_answer_the_page_never_reads_counts_as_answered() {
        let mut page = Page::new();
        page.begin(0);
        page.asks(10, "stream", "/live");
        page.asks(10, "beacon", "/track");
        page.clicked(20);
        let head = |id: &str, mime: &str| json!({"requestId": id, "response": {"mimeType": mime}});
        page.event(
            50,
            "Network.responseReceived",
            &head("stream", "text/event-stream"),
        );
        page.event(
            60,
            "Network.responseReceived",
            &head("beacon", "text/plain"),
        );
        assert!(page.waits(500));
        assert!(!page.waits(560));
        page.begin(1000);
        page.asks(1010, "again", "/track");
        page.clicked(1020);
        assert!(page.waits(1130));
        page.event(
            1140,
            "Network.responseReceived",
            &head("again", "text/plain"),
        );
        assert!(!page.waits(1240));
    }

    #[test]
    fn a_navigation_is_answered_once_the_new_document_is_parsed() {
        let mut page = Page::new();
        page.begin(0);
        page.sends(10, "new", "/next", "Document");
        page.clicked(20);
        page.answered(900, "new");
        assert!(page.waits(1000));
        page.event(1000, "Page.domContentEventFired", &json!({}));
        assert!(page.waits(1100));
        page.ledger.open.get_mut("new").unwrap().loader = "new".into();
        let frame = json!({"frame": {"id": "top", "loaderId": "new"}});
        page.event(1200, "Page.frameNavigated", &frame);
        assert!(page.waits(1300));
        page.event(1400, "Page.domContentEventFired", &json!({}));
        assert!(!page.waits(1400));
    }

    #[test]
    fn a_fallback_waits_for_whatever_is_open() {
        let mut page = Page::new();
        page.asks(0, "data", "/data");
        page.begin(100);
        assert!(page.ledger.await_all_open(page.at(600)).1);
        assert!(page.waits(1000));
        page.answered(2000, "data");
        assert!(!page.waits(2100));
        assert!(!page.ledger.await_all_open(page.at(2200)).1);
        assert!(!page.waits(2200));
    }
}
