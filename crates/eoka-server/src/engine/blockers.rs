use futures_util::future::BoxFuture;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use eoka::cdp::{CdpEvent, Transport};
use eoka::Page;
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{ActionStatus, Answer, ErrorContext, ErrorDetail};
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};

use crate::sync::lock;

pub const NAVIGATION_GRACE: Duration = Duration::from_secs(5);
pub const READ_LIMIT: Duration = Duration::from_secs(15);
const PROBE_LIMIT: Duration = Duration::from_millis(400);
const PROBE_REUSE: Duration = Duration::from_secs(1);
const CONTROL_LIMIT: Duration = Duration::from_secs(2);
const CHROME_ANSWER_LIMIT: Duration = Duration::from_secs(1);
const SETTLE_LIMIT: Duration = Duration::from_secs(1);
const RECENTLY_STOPPED: Duration = Duration::from_secs(5);
const TRACKED_FRAMES: usize = 256;
const TRACKED_TABS: usize = 1024;

#[derive(Clone, Debug)]
pub struct Dialog {
    pub kind: String,
    pub message: String,
    pub url: String,
    pub since: Instant,
}

#[derive(Clone, Debug)]
pub struct Navigation {
    pub url: Option<String>,
    pub since: Instant,
}

#[derive(Clone, Debug)]
pub enum Blocker {
    Dialog(Dialog),
    Navigation(Navigation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Free,
    Gate,
    Observe,
    Capture,
    Read,
    Script,
    Wait,
    Navigate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    NotStarted,
    ReadInterrupted,
    ActionInterrupted,
}

impl Policy {
    pub fn interrupted(self) -> Stage {
        match self {
            Policy::Read | Policy::Wait | Policy::Capture | Policy::Observe => {
                Stage::ReadInterrupted
            }
            _ => Stage::ActionInterrupted,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Catalog,
    Cli,
    Mcp,
    Sidecar,
}

static SURFACE: OnceLock<Surface> = OnceLock::new();

pub fn set_surface(surface: Surface) {
    let _ = SURFACE.set(surface);
}

fn surface() -> Surface {
    SURFACE.get().copied().unwrap_or(Surface::Catalog)
}

#[derive(Clone, Copy)]
pub struct Remedies<'a> {
    surface: Surface,
    session: Option<&'a str>,
}

impl<'a> Remedies<'a> {
    pub fn new(session: Option<&'a str>) -> Self {
        Self {
            surface: surface(),
            session,
        }
    }

    pub fn for_surface(surface: Surface, session: Option<&'a str>) -> Self {
        Self { surface, session }
    }

    fn command(&self, cli: &str, mcp: &str, catalog: &str) -> String {
        match self.surface {
            Surface::Cli => match self.session.filter(|name| *name != "default") {
                Some(name) => format!("`eoka --session {} {cli}`", eoka_protocol::shell_word(name)),
                None => format!("`eoka {cli}`"),
            },
            Surface::Mcp => format!("`{mcp}`"),
            Surface::Catalog | Surface::Sidecar => format!("`{catalog}`"),
        }
    }

    pub fn name(&self, command: &str, arguments: &Value) -> String {
        let command = match command {
            "action_command" => arguments["command"].as_str().unwrap_or(command),
            command => command,
        };
        let operation = eoka_protocol::operation_by_cmd(command);
        match self.surface {
            Surface::Cli => operation.map_or_else(
                || command.replace('.', " ").replace('_', "-"),
                eoka_protocol::OperationSpec::cli_command,
            ),
            Surface::Catalog | Surface::Sidecar => operation
                .map_or(command, |operation| operation.path)
                .to_owned(),
            Surface::Mcp => command.to_owned(),
        }
    }

    pub fn network_follow_ups(&self, since: u64) -> Vec<String> {
        match self.surface {
            Surface::Cli => vec![
                format!("eoka network log --since {since} --compact"),
                "eoka network show <id> --body".into(),
                "eoka network har /tmp/session.har".into(),
            ],
            Surface::Mcp => vec![
                format!("network_log with since {since} and compact true"),
                "network_show with id and body true".into(),
                "network_export with path".into(),
            ],
            Surface::Catalog | Surface::Sidecar => vec![
                format!("network.log with since {since} and compact true"),
                "network.show with id and body true".into(),
                "network.export with path".into(),
            ],
        }
    }

    pub fn network_start(&self) -> Vec<String> {
        match self.surface {
            Surface::Cli => vec![
                "eoka network record start".into(),
                "eoka network log --since 0 --compact".into(),
            ],
            Surface::Mcp => vec![
                "network_record_start".into(),
                "network_log with since 0 and compact true".into(),
            ],
            Surface::Catalog | Surface::Sidecar => vec![
                "network.record.start".into(),
                "network.log with since 0 and compact true".into(),
            ],
        }
    }

    pub fn accept(&self) -> String {
        self.command("dialog accept", "accept_dialog", "dialog.accept")
    }

    pub fn dismiss(&self) -> String {
        self.command("dialog dismiss", "dismiss_dialog", "dialog.dismiss")
    }

    pub fn view(&self) -> String {
        self.command("view", "agent_observe", "agent.observe")
    }

    pub fn reload(&self) -> String {
        self.command("reload", "reload", "reload")
    }

    pub fn open(&self) -> String {
        self.command("open URL", "navigate", "open")
    }

    pub fn wait(&self) -> String {
        self.command(
            "wait --url TEXT --timeout 30000",
            "wait",
            "wait with url and timeout",
        )
    }

    pub fn new_tab(&self) -> String {
        if self.surface == Surface::Sidecar {
            return "`browser.new_page`".into();
        }
        self.command("tab new URL", "new_tab", "tab.new")
    }

    pub fn status(&self) -> String {
        if self.surface == Surface::Sidecar {
            return "`browser.tabs`".into();
        }
        self.command("status", "list_tabs", "tab.list")
    }

    pub fn tabs(&self) -> String {
        self.command("tab list", "list_tabs", "tab.list")
    }

    pub fn switch_tab(&self) -> String {
        self.command("tab switch ID", "switch_tab", "tab.switch")
    }

    pub fn option(&self, name: &str) -> String {
        match self.surface {
            Surface::Cli => format!("--{}", name.replace('_', "-")),
            Surface::Mcp | Surface::Catalog | Surface::Sidecar => format!("`{name}`"),
        }
    }

    pub fn param(&self) -> String {
        match self.surface {
            Surface::Cli => "--param NAME=VALUE".into(),
            Surface::Mcp | Surface::Catalog | Surface::Sidecar => "`params`".into(),
        }
    }

    pub fn step(&self) -> String {
        self.command("step", "agent_step", "agent.step")
    }

    pub fn script_save(&self) -> String {
        self.command("script save FILE", "script_save", "script.save")
    }

    pub fn operation(&self, id: &str) -> String {
        self.command(
            &format!("operations get {id}"),
            &format!("operation_wait with id {id}"),
            &format!("operations.get {id}"),
        )
    }
}

struct Ended {
    frame: String,
    navigation: Navigation,
    committed: bool,
    at: Instant,
}

#[derive(Default)]
struct SessionState {
    dialog: Option<Dialog>,
    navigations: HashMap<String, Navigation>,
    scheduled: HashSet<String>,
    ended: Option<Ended>,
    probed: Option<Instant>,
    verified: u64,
}

#[derive(Default)]
struct Sessions {
    states: HashMap<String, SessionState>,
    closings: closing::Closings,
    lost: u64,
}

impl Sessions {
    fn lost_events(&mut self) {
        self.lost = self.lost.wrapping_add(1);
        for state in self.states.values_mut() {
            state.probed = None;
        }
    }

    fn answered(&mut self, session: &str, since: Instant) -> bool {
        self.states.get_mut(session).is_some_and(|state| {
            state
                .dialog
                .take_if(|dialog| dialog.since == since)
                .is_some()
        })
    }

    fn unverified(&self, session: &str) -> bool {
        self.lost != self.states.get(session).map_or(0, |state| state.verified)
    }

    fn reverified(&mut self, session: &str, responsive: bool, now: Instant) {
        let lost = self.lost;
        let state = self.states.entry(session.to_owned()).or_default();
        if responsive {
            state.verified = lost;
            state.probed = None;
            state.dialog = None;
        } else {
            state.probed = Some(now);
        }
    }

    fn probed_recently(&self, session: &str) -> Option<Duration> {
        self.states
            .get(session)
            .and_then(|state| state.probed)
            .map(|probed| probed.elapsed())
            .filter(|elapsed| *elapsed < PROBE_REUSE)
    }

    fn apply(&mut self, session: Option<&str>, method: &str, params: &Value, now: Instant) -> bool {
        if method == "Target.detachedFromTarget" {
            if let Some(detached) = params["sessionId"].as_str() {
                self.states.remove(detached);
            }
        }
        if method.starts_with("Target.") {
            return self.closings.apply(session, method, params, now);
        }
        let Some(session) = session else {
            return false;
        };
        let changed = self.record(session, method, params, now);
        if changed {
            if let Some(state) = self.states.get_mut(session) {
                state.probed = None;
            }
        }
        changed
    }

    fn record(&mut self, session: &str, method: &str, params: &Value, now: Instant) -> bool {
        match method {
            "Page.javascriptDialogOpening" => {
                self.states.entry(session.to_owned()).or_default().dialog = Some(Dialog {
                    kind: params["type"].as_str().unwrap_or("alert").to_owned(),
                    message: params["message"].as_str().unwrap_or_default().to_owned(),
                    url: params["url"].as_str().unwrap_or_default().to_owned(),
                    since: now,
                });
                true
            }
            "Page.javascriptDialogClosed" => self
                .states
                .get_mut(session)
                .is_some_and(|state| state.dialog.take().is_some()),
            "Page.frameStartedLoading" | "Page.frameStartedNavigating" => {
                let Some(frame) = params["frameId"].as_str() else {
                    return false;
                };
                if params["navigationType"]
                    .as_str()
                    .is_some_and(|kind| kind.to_ascii_lowercase().contains("samedocument"))
                {
                    return false;
                }
                let state = self.states.entry(session.to_owned()).or_default();
                if state.navigations.len() >= TRACKED_FRAMES
                    && !state.navigations.contains_key(frame)
                {
                    return false;
                }
                let navigation = state
                    .navigations
                    .entry(frame.to_owned())
                    .or_insert(Navigation {
                        url: None,
                        since: now,
                    });
                if let Some(url) = params["url"].as_str() {
                    navigation.url = Some(url.to_owned());
                }
                true
            }
            "Page.frameRequestedNavigation" | "Page.frameScheduledNavigation" => {
                if let Some(frame) = params["frameId"].as_str() {
                    let state = self.states.entry(session.to_owned()).or_default();
                    state.scheduled.insert(frame.to_owned());
                }
                false
            }
            "Page.frameClearedScheduledNavigation" => {
                self.unschedule(session, params["frameId"].as_str());
                false
            }
            "Page.frameNavigated" => {
                self.unschedule(session, params["frame"]["id"].as_str());
                self.finish(session, params["frame"]["id"].as_str(), true, now)
            }
            "Page.frameDetached" => {
                self.unschedule(session, params["frameId"].as_str());
                self.finish(session, params["frameId"].as_str(), false, now)
            }
            "Page.frameStoppedLoading" => {
                self.finish(session, params["frameId"].as_str(), false, now)
            }
            _ => false,
        }
    }

    fn unschedule(&mut self, session: &str, frame: Option<&str>) {
        if let (Some(frame), Some(state)) = (frame, self.states.get_mut(session)) {
            state.scheduled.remove(frame);
        }
    }

    fn leaving(&self, session: &str, target: &str) -> bool {
        self.unverified(session)
            || self.states.get(session).is_some_and(|state| {
                state.scheduled.contains(target) || state.navigations.contains_key(target)
            })
    }

    fn finish(
        &mut self,
        session: &str,
        frame: Option<&str>,
        committed: bool,
        now: Instant,
    ) -> bool {
        let (Some(frame), Some(state)) = (frame, self.states.get_mut(session)) else {
            return false;
        };
        let Some(navigation) = state.navigations.remove(frame) else {
            return false;
        };
        state.ended = Some(Ended {
            frame: frame.to_owned(),
            navigation,
            committed,
            at: now,
        });
        true
    }

    fn stopped(&self, session: &str, target: &str, within: Duration) -> Option<Navigation> {
        self.states
            .get(session)?
            .ended
            .as_ref()
            .filter(|ended| {
                ended.frame == target && !ended.committed && ended.at.elapsed() <= within
            })
            .map(|ended| ended.navigation.clone())
    }

    fn current(&self, session: &str, target: &str) -> Option<Blocker> {
        let state = self.states.get(session)?;
        if let Some(dialog) = &state.dialog {
            return Some(Blocker::Dialog(dialog.clone()));
        }
        state
            .navigations
            .get(target)
            .cloned()
            .map(Blocker::Navigation)
    }

    fn clear(&mut self, session: &str, target: &str) {
        if let Some(state) = self.states.get_mut(session) {
            state.dialog = None;
            state.navigations.remove(target);
        }
    }
}

struct Watcher {
    transport: Weak<Transport>,
    sessions: Mutex<Sessions>,
    changed: watch::Sender<u64>,
}

impl Watcher {
    fn sessions(&self) -> std::sync::MutexGuard<'_, Sessions> {
        lock(&self.sessions)
    }

    fn bump(&self) {
        self.changed
            .send_modify(|version| *version = version.wrapping_add(1));
    }
}

fn registry() -> &'static Mutex<HashMap<usize, Arc<Watcher>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<usize, Arc<Watcher>>>> = OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

fn watcher(page: &Page) -> Arc<Watcher> {
    let transport = page.session().transport();
    let key = Arc::as_ptr(transport) as usize;
    let mut registry = lock(registry());
    if let Some(existing) = registry.get(&key) {
        if existing
            .transport
            .upgrade()
            .is_some_and(|live| Arc::ptr_eq(&live, transport))
        {
            return existing.clone();
        }
    }
    let watcher = Arc::new(Watcher {
        transport: Arc::downgrade(transport),
        sessions: Default::default(),
        changed: watch::channel(0).0,
    });
    registry.insert(key, watcher.clone());
    tokio::spawn(follow(key, watcher.clone(), transport.subscribe()));
    watcher
}

async fn follow(key: usize, watcher: Arc<Watcher>, mut events: broadcast::Receiver<Arc<CdpEvent>>) {
    loop {
        let message = events.recv().await;
        match message.as_deref() {
            Ok(CdpEvent {
                method,
                params,
                session_id,
                ..
            }) => {
                if !(method.starts_with("Page.") || closing::follows(method)) {
                    continue;
                }
                let changed = watcher.sessions().apply(
                    session_id.as_ref().map(eoka::SessionId::as_str),
                    method,
                    params,
                    Instant::now(),
                );
                if changed {
                    watcher.bump();
                }
            }
            Err(broadcast::error::RecvError::Lagged(_)) => {
                watcher.sessions().lost_events();
                watcher.bump();
            }
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
    let mut registry = lock(registry());
    if registry
        .get(&key)
        .is_some_and(|current| Arc::ptr_eq(current, &watcher))
    {
        registry.remove(&key);
    }
}

pub fn watch(page: &Page) {
    watcher(page);
}

pub async fn handle_dialog(page: &Page, response: eoka::DialogResponse) -> eoka::Result<()> {
    let open = match current(page) {
        Some(Blocker::Dialog(dialog)) => Some(dialog.since),
        _ => None,
    };
    page.handle_dialog(response).await?;
    let watcher = watcher(page);
    let cleared = open.is_some_and(|since| {
        watcher
            .sessions()
            .answered(page.session().session_id().as_str(), since)
    });
    if cleared {
        watcher.bump();
    }
    Ok(())
}

pub fn current(page: &Page) -> Option<Blocker> {
    watcher(page).sessions().current(
        page.session().session_id().as_str(),
        page.target_id().as_str(),
    )
}

pub fn leaving(page: &Page) -> bool {
    watcher(page).sessions().leaving(
        page.session().session_id().as_str(),
        page.target_id().as_str(),
    )
}

pub fn stopped_recently(page: &Page, within: Duration) -> Option<Navigation> {
    watcher(page).sessions().stopped(
        page.session().session_id().as_str(),
        page.target_id().as_str(),
        within,
    )
}

fn clear(page: &Page) {
    let watcher = watcher(page);
    watcher.sessions().clear(
        page.session().session_id().as_str(),
        page.target_id().as_str(),
    );
    watcher.bump();
}

async fn probe(page: &Page) -> Option<eoka::Result<Value>> {
    tokio::time::timeout(
        PROBE_LIMIT,
        page.session().send::<_, Value>(
            "Runtime.evaluate",
            &json!({"expression":"1","returnByValue":true}),
        ),
    )
    .await
    .ok()
}

async fn responsive(page: &Page) -> bool {
    matches!(probe(page).await, Some(Ok(_)))
}

async fn chrome_answers(page: &Page) -> bool {
    let nothing = json!({});
    let asked = page
        .session()
        .send::<_, Value>("Browser.getVersion", &nothing);
    tokio::time::timeout(CHROME_ANSWER_LIMIT, asked)
        .await
        .is_ok_and(|answer| answer.is_ok())
}

pub(crate) async fn chrome_silent(page: &Page) {
    loop {
        tokio::time::sleep(CHROME_ANSWER_LIMIT).await;
        if !chrome_answers(page).await {
            return;
        }
    }
}

async fn reverify(page: &Page) {
    let watcher = watcher(page);
    let session = page.session().session_id().as_str();
    {
        let sessions = watcher.sessions();
        if !sessions.unverified(session) || sessions.probed_recently(session).is_some() {
            return;
        }
    }
    let responsive = responsive(page).await;
    watcher
        .sessions()
        .reverified(session, responsive, Instant::now());
    if responsive {
        watcher.bump();
    }
}

pub async fn dialog(page: &Page) -> Option<Dialog> {
    reverify(page).await;
    match current(page)? {
        Blocker::Dialog(dialog) => Some(dialog),
        Blocker::Navigation(_) => None,
    }
}

pub fn confirmed(page: &Page, grace: Duration) -> BoxFuture<'_, Option<Blocker>> {
    Box::pin(async move {
        reverify(page).await;
        let blocker = match current(page)? {
            Blocker::Navigation(navigation) if navigation.since.elapsed() < grace => return None,
            blocker => blocker,
        };
        let session = page.session().session_id().as_str();
        let watcher = watcher(page);
        let fresh = watcher.sessions().probed_recently(session).is_some();
        let heard =
            matches!(blocker, Blocker::Dialog(_)) && !watcher.sessions().unverified(session);
        if fresh || heard {
            return Some(blocker);
        }
        if responsive(page).await {
            clear(page);
            return None;
        }
        if let Some(state) = watcher.sessions().states.get_mut(session) {
            state.probed = Some(Instant::now());
        }
        Some(blocker)
    })
}

pub fn interrupted(page: &Page, navigation: bool) -> BoxFuture<'_, Blocker> {
    Box::pin(async move {
        let watcher = watcher(page);
        let mut changes = watcher.changed.subscribe();
        loop {
            let pause = match current(page) {
                Some(Blocker::Dialog(_)) => Some(Duration::ZERO),
                Some(Blocker::Navigation(pending)) if navigation => {
                    Some(NAVIGATION_GRACE.saturating_sub(pending.since.elapsed()))
                }
                _ => None,
            }
            .or_else(|| {
                let sessions = watcher.sessions();
                let session = page.session().session_id().as_str();
                sessions.unverified(session).then(|| {
                    sessions
                        .probed_recently(session)
                        .map_or(Duration::ZERO, |elapsed| {
                            PROBE_REUSE.saturating_sub(elapsed)
                        })
                })
            });
            let due = async {
                match pause {
                    Some(pause) => tokio::time::sleep(pause).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = due => {
                    match confirmed(page, NAVIGATION_GRACE).await {
                        Some(Blocker::Navigation(_)) if !navigation => {}
                        Some(blocker) => return blocker,
                        None => {}
                    }
                }
                _ = changes.changed() => {}
            }
        }
    })
}

mod closing;
mod control;
mod explain;

pub use closing::*;
pub use control::*;
pub use explain::*;

#[cfg(test)]
mod tests;
