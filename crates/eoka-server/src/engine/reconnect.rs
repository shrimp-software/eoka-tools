use super::*;
use eoka_protocol::{DetailCode, ErrorDetail};
use std::sync::{Mutex, PoisonError, Weak};
use std::time::Duration;

const QUIT_LIMIT: Duration = Duration::from_millis(300);
const QUIT_POLL: Duration = Duration::from_millis(10);
const RECONNECT_LIMIT: Duration = Duration::from_secs(5);

const CHROME_DIED: &str = "Chrome exited or its connection dropped (it crashed or was killed), so its tabs are gone. Open a URL to relaunch it.";
const CONNECTION_DROPPED: &str = "The connection to Chrome dropped: the link to it was cut, or Chrome exited. The next command connects again and goes on in the same tab if it is still open.";
const LOOK_FIRST: &str = "Look at the page first (`view` or `text`); that connects again. Emulation, extra headers and a network recording have to be set again.";
const TAB_GONE: &str = "Chrome is connected again, but the tab this session used is gone: it was closed, or Chrome was restarted.";
const OPEN_AGAIN: &str =
    "Open a URL, or list the tabs that are open (`tab list`) and switch to one.";
const START_CHROME: &str =
    "Start Chrome with remote debugging again, or restore the link to it, then run the command again.";

#[derive(Clone, Default)]
pub struct ConnectedChrome(Arc<Mutex<Chrome>>);

#[derive(Default)]
struct Chrome {
    ws_url: Option<String>,
    browser: Option<Weak<eoka::Browser>>,
    loss_is_known: bool,
}

impl Chrome {
    fn is_lost(&self) -> bool {
        self.browser.as_ref().is_some_and(|browser| {
            browser
                .upgrade()
                .is_none_or(|browser| !browser.is_connected())
        })
    }
}

impl ConnectedChrome {
    pub(super) fn of(spec: &LaunchSpec) -> Self {
        let chrome = Self::default();
        if let LaunchSpec::Connect { ws_url } = spec {
            chrome.locked().ws_url = Some(ws_url.clone());
        }
        chrome
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, Chrome> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn joined(&self, browser: &Arc<eoka::Browser>) {
        let mut chrome = self.locked();
        chrome.browser = Some(Arc::downgrade(browser));
        chrome.loss_is_known = false;
    }

    pub fn is_lost(&self) -> bool {
        let chrome = self.locked();
        chrome.ws_url.is_some() && chrome.is_lost()
    }

    pub fn move_to(&self, ws_url: &str) {
        let mut chrome = self.locked();
        let moved = chrome
            .ws_url
            .as_deref()
            .is_some_and(|known| known != ws_url);
        if moved && chrome.is_lost() {
            chrome.ws_url = Some(ws_url.to_owned());
            chrome.loss_is_known = true;
        }
    }

    pub(super) fn tell_loss(&self) -> ErrorDetail {
        let mut chrome = self.locked();
        chrome.loss_is_known = chrome.loss_is_known || chrome.is_lost();
        connection_dropped()
    }

    fn loss_is_known(&self) -> bool {
        self.locked().loss_is_known
    }

    pub fn spec(&self) -> Option<LaunchSpec> {
        let ws_url = self.locked().ws_url.clone()?;
        Some(LaunchSpec::Connect { ws_url })
    }
}

#[derive(Default)]
pub(super) struct Loss {
    tab: Option<String>,
    refusal: Option<String>,
}

fn no_answer() -> String {
    format!("no answer within {} s", RECONNECT_LIMIT.as_secs())
}

pub(super) fn launched_chrome_died() -> ErrorDetail {
    ErrorDetail::coded(DetailCode::BrowserLost, CHROME_DIED)
}

fn connection_dropped() -> ErrorDetail {
    ErrorDetail::new(DetailCode::BrowserLost.as_str(), CONNECTION_DROPPED)
        .hint(LOOK_FIRST)
        .explained()
}

impl Engine {
    pub fn connected_chrome(&self) -> ConnectedChrome {
        self.chrome.clone()
    }

    pub(super) fn follow_moved_chrome(&mut self) {
        if let Some(spec) = self.chrome.spec() {
            self.spec = spec;
        }
    }

    pub(super) fn may_reconnect(&self, just_lost: bool) -> bool {
        !just_lost || self.chrome.loss_is_known()
    }

    pub(super) fn note_loss(&mut self, tab: Option<String>) {
        self.loss = Some(Loss { tab, refusal: None });
    }

    pub(super) fn settle_loss(&mut self) {
        if self.current_page().is_some() {
            self.loss = None;
        }
    }

    pub(super) async fn reconnect(&mut self, request: &Request) {
        let LaunchSpec::Connect { ws_url } = &self.spec else {
            return;
        };
        if self.state.is_some()
            || matches!(
                request,
                Request::SessionHello | Request::Open(_) | Request::Close
            )
        {
            return;
        }
        let Some(loss) = self.loss.as_mut() else {
            return;
        };
        let connecting = BrowserState::connected(ws_url);
        let mut state = match tokio::time::timeout(RECONNECT_LIMIT, connecting).await {
            Ok(Ok(state)) => state,
            Ok(Err(error)) => {
                loss.refusal = Some(error.message);
                return;
            }
            Err(_) => {
                loss.refusal = Some(no_answer());
                return;
            }
        };
        if let Some(tab) = loss.tab.take() {
            let attaching = state.attach_existing_tab(&tab);
            let refusal = match tokio::time::timeout(RECONNECT_LIMIT, attaching).await {
                Err(_) => Some(no_answer()),
                Ok(Err(error)) if !state.is_connected() => Some(error.message),
                Ok(_) => None,
            };
            if refusal.is_some() {
                *loss = Loss {
                    tab: Some(tab),
                    refusal,
                };
                return;
            }
        }
        loss.refusal = None;
        self.chrome.joined(&state.browser);
        self.state = Some(state);
        if let Err(error) = self.sync_current_target_features().await {
            eprintln!("[eoka] could not carry interception to the reconnected tab: {error}");
        }
    }

    pub(super) async fn chrome_is_quitting(&self) -> bool {
        let Some(state) = self.state.as_ref() else {
            return false;
        };
        let listed = tokio::time::timeout(QUIT_LIMIT, state.list_tabs()).await;
        if matches!(listed, Ok(Ok(tabs)) if !tabs.is_empty()) {
            return false;
        }
        let deadline = tokio::time::Instant::now() + QUIT_LIMIT;
        while state.is_connected() && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(QUIT_POLL).await;
        }
        !state.is_connected()
    }

    pub(super) fn loss_detail(&self) -> Option<ErrorDetail> {
        let loss = self.loss.as_ref()?;
        if !self.spec.is_live() {
            return Some(launched_chrome_died());
        }
        if self.state.is_some() {
            return Some(
                ErrorDetail::new(DetailCode::BrowserLost.as_str(), TAB_GONE)
                    .hint(OPEN_AGAIN)
                    .explained(),
            );
        }
        Some(match &loss.refusal {
            None => connection_dropped(),
            Some(refusal) => ErrorDetail::new(
                DetailCode::BrowserLost.as_str(),
                format!("The connection to Chrome dropped and Chrome cannot be reached again: {refusal}."),
            )
            .hint(START_CHROME)
            .explained(),
        })
    }
}

pub(super) fn names_no_tab(error: &ServerError) -> bool {
    let code = error.detail().code;
    [DetailCode::NoBrowserOpen, DetailCode::NoActiveTab]
        .iter()
        .any(|missing| code == missing.as_str())
}

pub(super) fn explain_lost_browser(mut error: ServerError, mut loss: ErrorDetail) -> ServerError {
    if names_no_tab(&error) {
        loss.context = error.detail().context;
        replace_detail(&mut error, loss);
    }
    error
}
