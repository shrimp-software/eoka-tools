use super::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use tokio_tungstenite::tungstenite::Message;

const SOON: Duration = Duration::from_secs(20);
const LOOKUP: &str = "Target.getTargetInfo";

#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Answers,
    Stalls,
    Refuses,
    Closes,
    Crashes,
}

#[derive(Default)]
struct Script {
    tabs: Vec<String>,
    fates: HashMap<String, Fate>,
    sessions: HashMap<String, String>,
    seen: Vec<(String, String)>,
    parked: Vec<Value>,
}

impl Script {
    fn answer(&mut self, command: &Value) -> Option<Value> {
        let method = command["method"].as_str().unwrap();
        let session = command["sessionId"].as_str();
        let tab = session.map_or_else(
            || {
                command["params"]["targetId"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            },
            |session| self.sessions[session].clone(),
        );
        self.seen.push((method.to_owned(), tab.clone()));
        let mut result = json!({"result":match method {
            "Browser.getVersion" => json!({
                "protocolVersion":"1.3","product":"Chrome/156.0.0.0","revision":"","userAgent":"Fake","jsVersion":"",
            }),
            "Target.attachToTarget" => {
                let session = format!("session-{}", self.sessions.len());
                self.sessions.insert(session.clone(), tab.clone());
                json!({"sessionId":session})
            }
            LOOKUP => json!({"targetInfo":target_info(&tab)}),
            "Target.getTargets" => {
                json!({"targetInfos":self.tabs.iter().map(|id| target_info(id)).collect::<Vec<_>>()})
            }
            "Page.getFrameTree" => {
                json!({"frameTree":{"frame":{"id":tab,"loaderId":"loader","url":"about:blank"}}})
            }
            "Target.closeTarget" => {
                self.tabs.retain(|open| *open != tab);
                json!({"success":true})
            }
            _ => json!({}),
        }});
        let fate = self.fates.get(&tab).copied().unwrap_or(Fate::Answers);
        if session.is_some() && matches!(fate, Fate::Refuses | Fate::Closes) {
            if fate == Fate::Closes {
                self.tabs.retain(|open| *open != tab);
            }
            result = json!({"error":{"code":-32000,"message":"Not allowed"}});
        }
        if let (Some(session), Fate::Crashes) = (session, fate) {
            return Some(
                json!({"method":"Inspector.targetCrashed","params":{},"sessionId":session}),
            );
        }
        if method == LOOKUP && !self.tabs.contains(&tab) {
            result = json!({"error":{"code":-32602,"message":"No target with given id found"}});
        }
        result["id"] = command["id"].clone();
        if let Some(session) = session {
            result["sessionId"] = json!(session);
        }
        if method == "Target.attachToTarget" && fate == Fate::Stalls {
            self.parked.push(result);
            return None;
        }
        Some(result)
    }
}

fn target_info(id: &str) -> Value {
    json!({"targetId":id,"type":"page","title":id,"url":"about:blank","attached":true,"canAccessOpener":false})
}

struct FakeChrome {
    state: AppState,
    script: Arc<Mutex<Script>>,
    endpoint: String,
    replies: tokio::sync::mpsc::UnboundedSender<Value>,
    peer: tokio::task::JoinHandle<()>,
}

impl Drop for FakeChrome {
    fn drop(&mut self) {
        self.peer.abort();
    }
}

impl FakeChrome {
    async fn with_tabs(count: usize) -> Self {
        let chrome = Self::unconnected(count).await;
        let browser = Browser::connect(chrome.endpoint.as_str()).await.unwrap();
        chrome.state.set_browser(browser);
        chrome
    }

    async fn unconnected(count: usize) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let script = Arc::new(Mutex::new(Script {
            tabs: (0..count).map(tab_id).collect(),
            ..Script::default()
        }));
        let (replies, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<Value>();
        let peer = tokio::spawn({
            let script = script.clone();
            async move {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
                loop {
                    let reply = tokio::select! {
                        Some(reply) = outgoing.recv() => Some(reply),
                        message = socket.next() => match message {
                            Some(Ok(Message::Text(text))) => { lock(&script).answer(&serde_json::from_str(&text).unwrap()) }
                            Some(Ok(_)) => None,
                            _ => return,
                        },
                    };
                    if let Some(reply) = reply {
                        let sent = socket.send(Message::Text(reply.to_string().into())).await;
                        if sent.is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Self {
            state: AppState::new(),
            script,
            endpoint: format!("ws://{address}/devtools/browser/fake"),
            replies,
            peer,
        }
    }

    fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        lock(&self.script)
    }

    fn doom(&self, tab: usize, fate: Fate) {
        self.script().fates.insert(tab_id(tab), fate);
    }

    fn stall_all(&self) {
        let mut script = self.script();
        script.fates = script
            .tabs
            .iter()
            .map(|tab| (tab.clone(), Fate::Stalls))
            .collect();
    }

    fn release(&self) {
        let mut script = self.script();
        script.fates.clear();
        for reply in script.parked.drain(..) {
            self.replies.send(reply).unwrap();
        }
    }

    fn count(&self, method: &str) -> usize {
        self.script()
            .seen
            .iter()
            .filter(|(seen, _)| seen == method)
            .count()
    }

    fn attaches(&self, tab: usize) -> usize {
        let tab = tab_id(tab);
        self.script()
            .seen
            .iter()
            .filter(|(seen, target)| seen == LOOKUP && *target == tab)
            .count()
    }

    fn started(&self) -> usize {
        let script = self.script();
        let named = script.seen.iter().map(|(_, tab)| tab.as_str());
        named
            .filter(|tab| !tab.is_empty())
            .collect::<HashSet<_>>()
            .len()
    }

    fn stalled(&self) -> usize {
        let script = self.script();
        let sessions = script
            .parked
            .iter()
            .map(|reply| &reply["result"]["sessionId"]);
        sessions
            .map(|session| &script.sessions[session.as_str().unwrap()])
            .collect::<HashSet<_>>()
            .len()
    }

    async fn answer_everything_sent(&self) {
        soon(self.state.browser().unwrap().tabs()).await.unwrap();
    }

    async fn until(&self, what: &str, reached: impl Fn(&Self) -> bool) {
        self.until_within(SOON, what, reached).await;
    }

    async fn until_within(&self, limit: Duration, what: &str, reached: impl Fn(&Self) -> bool) {
        let waited = tokio::time::timeout(limit, async {
            while !reached(self) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
        waited.await.unwrap_or_else(|_| panic!("never saw {what}"));
    }

    fn listing(&self) -> tokio::task::JoinHandle<Result<Vec<String>, ServerError>> {
        let state = self.state.clone();
        tokio::spawn(async move {
            let tabs = state.reconcile_within(|_| SOON).await?;
            Ok(tabs
                .into_iter()
                .map(|tab| tab.info.id.to_string())
                .collect())
        })
    }

    async fn listed_at_once(&self) -> Vec<(String, bool)> {
        soon(self.state.reconcile_within(|_| Duration::ZERO))
            .await
            .unwrap()
            .into_iter()
            .map(|tab| (tab.info.id.to_string(), tab.unresponsive))
            .collect()
    }

    async fn with_stuck_tab(count: usize, stuck: usize, fate: Fate) -> Self {
        let chrome = Self::with_tabs(count).await;
        chrome.doom(stuck, fate);
        chrome.listed_at_once().await;
        chrome
            .until("every other tab", |chrome| {
                chrome.tracked().len() == count - 1
            })
            .await;
        chrome
    }

    async fn use_tab(&self, tab: usize) -> Result<Value, ServerError> {
        let params = json!({"pageId":tab_id(tab)});
        soon(crate::dispatch::dispatch_shared(
            &self.state,
            "release_all_inputs",
            params,
            crate::runtime::Turn::default(),
        ))
        .await
    }

    fn tracked(&self) -> HashSet<String> {
        self.state
            .shared
            .tabs
            .entries()
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }
}

fn tab_id(tab: usize) -> String {
    format!("tab-{tab}")
}

async fn soon<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(SOON, work).await.expect("it hung")
}

#[tokio::test]
async fn many_tabs_attach_together_within_the_limit_and_keep_their_order() {
    let tabs = ATTACHES_AT_ONCE * 2 + 3;
    let chrome = FakeChrome::with_tabs(tabs).await;
    chrome.stall_all();
    let listing = chrome.listing();
    chrome
        .until("a full batch of attachments", |chrome| {
            chrome.stalled() >= ATTACHES_AT_ONCE
        })
        .await;
    chrome.answer_everything_sent().await;
    assert_eq!(chrome.started(), ATTACHES_AT_ONCE);
    chrome.release();
    let listed = soon(listing).await.unwrap().unwrap();
    let expected: Vec<String> = (0..tabs).map(tab_id).collect();
    assert_eq!(listed, expected);
    let attachments = chrome.count("Target.attachToTarget");
    for tab in 0..tabs {
        assert_eq!(chrome.attaches(tab), 1, "{}", tab_id(tab));
    }
    assert_eq!(soon(chrome.listing()).await.unwrap().unwrap(), expected);
    assert_eq!(chrome.count("Target.attachToTarget"), attachments);
}

#[tokio::test]
async fn a_stalled_tab_holds_up_no_other_tab() {
    let tabs = ATTACHES_AT_ONCE * 2;
    let chrome = FakeChrome::with_tabs(tabs).await;
    chrome.doom(0, Fate::Stalls);
    let listing = chrome.listing();
    chrome
        .until("every other tab", |chrome| {
            chrome.tracked().len() == tabs - 1
        })
        .await;
    assert!(!listing.is_finished());
    chrome.release();
    assert_eq!(soon(listing).await.unwrap().unwrap().len(), tabs);
}

#[tokio::test]
async fn a_tab_that_closes_while_attaching_is_left_out() {
    let chrome = FakeChrome::with_tabs(5).await;
    chrome.doom(2, Fate::Closes);
    let listed = soon(chrome.listing()).await.unwrap().unwrap();
    assert_eq!(listed, [0, 1, 3, 4].map(tab_id));
    assert_eq!(chrome.tracked(), listed.into_iter().collect());
}

#[tokio::test]
async fn a_tab_that_refuses_fails_the_listing_and_a_retry_attaches_none_twice() {
    let tabs = ATTACHES_AT_ONCE * 3;
    let chrome = FakeChrome::with_tabs(tabs).await;
    chrome.doom(0, Fate::Refuses);
    let error = soon(chrome.listing()).await.unwrap().unwrap_err();
    assert!(error.message.contains("Not allowed"), "{}", error.message);
    assert!(!chrome.tracked().contains(&tab_id(0)));
    chrome.release();
    assert_eq!(soon(chrome.listing()).await.unwrap().unwrap().len(), tabs);
    for tab in 1..tabs {
        assert_eq!(chrome.attaches(tab), 1, "{}", tab_id(tab));
    }
}

#[tokio::test]
async fn a_popup_opened_during_the_listing_joins_the_next_one() {
    let chrome = FakeChrome::with_tabs(3).await;
    chrome.stall_all();
    let listing = chrome.listing();
    chrome
        .until("the attachments", |chrome| chrome.stalled() == 3)
        .await;
    chrome.script().tabs.push(tab_id(3));
    chrome.release();
    assert_eq!(soon(listing).await.unwrap().unwrap().len(), 3);
    assert_eq!(soon(chrome.listing()).await.unwrap().unwrap().len(), 4);
    for tab in 0..4 {
        assert_eq!(chrome.attaches(tab), 1, "{}", tab_id(tab));
    }
}

#[tokio::test]
async fn a_lost_connection_fails_the_listing_at_once() {
    let chrome = FakeChrome::with_tabs(ATTACHES_AT_ONCE * 2).await;
    chrome.stall_all();
    let listing = chrome.listing();
    chrome
        .until("the first attachments", |chrome| chrome.stalled() > 1)
        .await;
    chrome.peer.abort();
    assert!(soon(listing).await.unwrap().is_err());
    assert!(chrome.tracked().is_empty());
}

#[tokio::test]
async fn a_cancelled_listing_keeps_what_it_attached_and_frees_the_tab_list() {
    let chrome = FakeChrome::with_tabs(4).await;
    chrome.doom(3, Fate::Stalls);
    let listing = chrome.listing();
    chrome
        .until("three tabs", |chrome| chrome.tracked().len() == 3)
        .await;
    listing.abort();
    assert!(listing.await.unwrap_err().is_cancelled());
    chrome.release();
    assert_eq!(soon(chrome.listing()).await.unwrap().unwrap().len(), 4);
    for tab in 0..3 {
        assert_eq!(chrome.attaches(tab), 1, "{}", tab_id(tab));
    }
}

fn all_but_one_answer(count: usize, stuck: usize) -> Vec<(String, bool)> {
    (0..count).map(|tab| (tab_id(tab), tab == stuck)).collect()
}

#[tokio::test]
async fn a_stuck_tab_is_listed_as_unresponsive_until_it_recovers() {
    let tabs = ATTACHES_AT_ONCE + 4;
    let chrome = FakeChrome::with_stuck_tab(tabs, 2, Fate::Stalls).await;
    assert_eq!(chrome.listed_at_once().await, all_but_one_answer(tabs, 2));
    assert_eq!(chrome.attaches(2), 1);
    chrome.release();
    chrome
        .until("the recovered tab", |chrome| chrome.tracked().len() == tabs)
        .await;
    assert_eq!(
        chrome.listed_at_once().await,
        all_but_one_answer(tabs, tabs)
    );
    for tab in 0..tabs {
        assert_eq!(chrome.attaches(tab), 1, "{}", tab_id(tab));
    }
}

#[tokio::test]
async fn using_a_stuck_tab_waits_for_it_and_holds_up_no_other() {
    let chrome = FakeChrome::with_stuck_tab(3, 0, Fate::Stalls).await;
    let state = chrome.state.clone();
    let using = tokio::spawn(async move { state.attach_page(&tab_id(0)).await });
    chrome.use_tab(1).await.unwrap();
    assert!(!using.is_finished());
    chrome.release();
    let page = soon(using).await.unwrap().unwrap();
    assert_eq!(page.target_id().as_str(), tab_id(0));
    assert_eq!(chrome.attaches(0), 1);
}

#[tokio::test]
async fn a_crashed_tab_fails_only_its_own_use_and_is_attached_again_later() {
    let chrome = FakeChrome::with_stuck_tab(3, 1, Fate::Crashes).await;
    let error = chrome.use_tab(1).await.unwrap_err();
    assert_eq!(
        error.code,
        eoka_protocol::sidecar::ErrorCode::PageUnresponsive
    );
    assert!(error.message.contains(&tab_id(1)), "{}", error.message);
    assert_eq!(chrome.listed_at_once().await, all_but_one_answer(3, 1));
    chrome.use_tab(1).await.unwrap_err();
    chrome.release();
    chrome.use_tab(1).await.unwrap();
    assert_eq!(chrome.listed_at_once().await, all_but_one_answer(3, 3));
    let unknown = chrome.use_tab(9).await.unwrap_err();
    assert_eq!(unknown.code, eoka_protocol::sidecar::ErrorCode::InvalidPage);
}

#[tokio::test]
async fn a_stuck_tab_closes_without_answering() {
    let chrome = FakeChrome::with_stuck_tab(3, 1, Fate::Stalls).await;
    let params = json!({"pageId":tab_id(1)});
    let state = chrome.state.clone();
    let using = tokio::spawn(async move { state.attach_page(&tab_id(1)).await.map(drop) });
    tokio::task::yield_now().await;
    assert!(crate::dispatch::clears_a_blocked_page(
        &chrome.state,
        "browser.close_tab",
        &params
    ));
    let closing = crate::dispatch::dispatch_shared(
        &chrome.state,
        "browser.close_tab",
        params,
        crate::runtime::Turn::default(),
    );
    soon(closing).await.unwrap();
    assert!(soon(using).await.unwrap().is_err());
    let left = [0, 2].map(|tab| (tab_id(tab), false));
    assert_eq!(chrome.listed_at_once().await, left);
}

#[tokio::test]
async fn disconnecting_does_not_wait_for_a_stuck_tab() {
    let chrome = FakeChrome::with_stuck_tab(3, 1, Fate::Stalls).await;
    soon(chrome.state.cleanup_browser()).await.unwrap();
    assert!(!chrome.state.is_launched());
    assert!(chrome.tracked().is_empty());
}

#[tokio::test]
async fn attaching_a_named_tab_first_does_not_wait_out_a_stuck_neighbour() {
    let chrome = FakeChrome::unconnected(2).await;
    chrome.doom(0, Fate::Stalls);
    let mut engine = crate::engine::Engine::new(
        "stuck-neighbour",
        eoka_protocol::launch_spec::LaunchSpec::Connect {
            ws_url: chrome.endpoint.clone(),
        },
    );
    let request = eoka_protocol::Request::TabAttach(eoka_protocol::TabIdArgs { tab_id: tab_id(1) });
    let attaching = tokio::spawn(async move { engine.handle(request).await.map(drop) });
    let reached = chrome.until_within(Duration::from_secs(8), "the named tab", |chrome| {
        chrome.attaches(1) == 1
    });
    reached.await;
    attaching.abort();
}
