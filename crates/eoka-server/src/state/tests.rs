use super::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const SOON: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Script {
    seen: Vec<Value>,
    held: HashSet<&'static str>,
    parked: Vec<(&'static str, Value)>,
    targets: Vec<String>,
    created: usize,
    sessions: HashMap<String, String>,
}

impl Script {
    fn answer(&mut self, command: &Value) -> Value {
        let params = &command["params"];
        let target = params["targetId"].as_str().unwrap_or_default().to_owned();
        let result = match command["method"].as_str().unwrap() {
            "Browser.getVersion" => json!({
                "protocolVersion":"1.3","product":"Chrome/156.0.0.0","revision":"","userAgent":"Fake","jsVersion":"",
            }),
            "Target.createTarget" => {
                self.created += 1;
                let id = format!("target-{}", self.created);
                self.targets.push(id.clone());
                json!({"targetId":id})
            }
            "Target.attachToTarget" => {
                let session = format!("session-{}", self.sessions.len());
                self.sessions.insert(session.clone(), target);
                json!({"sessionId":session})
            }
            "Target.getTargetInfo" => json!({"targetInfo":target_info(&target)}),
            "Target.getTargets" => {
                let infos: Vec<Value> = self.targets.iter().map(|id| target_info(id)).collect();
                json!({"targetInfos":infos})
            }
            "Page.getFrameTree" => {
                let session = command["sessionId"].as_str().unwrap_or_default();
                let frame = self.sessions.get(session);
                json!({"frameTree":{"frame":{"id":frame,"loaderId":"loader","url":"about:blank"}}})
            }
            "Target.closeTarget" => {
                self.targets.retain(|id| *id != target);
                json!({"success":true})
            }
            _ => json!({}),
        };
        let mut reply = json!({"id":command["id"],"result":result});
        if let Some(session) = command.get("sessionId") {
            reply["sessionId"] = session.clone();
        }
        reply
    }
}

fn target_info(id: &str) -> Value {
    json!({"targetId":id,"type":"page","title":id,"url":"about:blank","attached":true,"canAccessOpener":false})
}

struct FakeChrome {
    state: AppState,
    script: Arc<Mutex<Script>>,
    replies: mpsc::UnboundedSender<Value>,
    changed: tokio::sync::watch::Receiver<usize>,
    peer: tokio::task::JoinHandle<()>,
}

impl Drop for FakeChrome {
    fn drop(&mut self) {
        self.peer.abort();
    }
}

impl FakeChrome {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "ws://{}/devtools/browser/fake",
            listener.local_addr().unwrap()
        );
        let script = Arc::new(Mutex::new(Script::default()));
        let (replies, mut outgoing) = mpsc::unbounded_channel::<Value>();
        let (count, changed) = tokio::sync::watch::channel(0);
        let peer = tokio::spawn({
            let script = script.clone();
            async move {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
                loop {
                    let reply = tokio::select! {
                        Some(reply) = outgoing.recv() => reply,
                        message = socket.next() => {
                            let Some(Ok(message)) = message else { return };
                            let Message::Text(text) = message else { continue };
                            let command: Value = serde_json::from_str(&text).unwrap();
                            let mut script = lock(&script);
                            script.seen.push(command.clone());
                            count.send_modify(|seen| *seen += 1);
                            let reply = script.answer(&command);
                            let held = script.held.iter().copied().find(|held| command["method"] == *held);
                            if let Some(held) = held {
                                script.parked.push((held, reply));
                                continue;
                            }
                            reply
                        }
                    };
                    if socket
                        .send(Message::Text(reply.to_string().into()))
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
        });
        let state = AppState::new();
        state.set_browser(Browser::connect(&url).await.unwrap());
        Self {
            state,
            script,
            replies,
            changed,
            peer,
        }
    }

    fn hold(&self, method: &'static str) {
        lock(&self.script).held.insert(method);
    }

    fn release(&self, method: &'static str) {
        let mut script = lock(&self.script);
        script.held.remove(method);
        for (held, reply) in std::mem::take(&mut script.parked) {
            if held == method {
                self.replies.send(reply).unwrap();
            } else {
                script.parked.push((held, reply));
            }
        }
    }

    fn count(&self, method: &str) -> usize {
        lock(&self.script)
            .seen
            .iter()
            .filter(|command| command["method"] == method)
            .count()
    }

    fn attachments(&self, target: &str) -> usize {
        lock(&self.script)
            .seen
            .iter()
            .filter(|command| {
                command["method"] == "Target.attachToTarget"
                    && command["params"]["targetId"] == target
            })
            .count()
    }

    async fn sees(&self, method: &str, count: usize) {
        let mut changed = self.changed.clone();
        tokio::time::timeout(SOON, async {
            while self.count(method) < count {
                changed.changed().await.unwrap();
            }
        })
        .await
        .unwrap_or_else(|_| {
            panic!(
                "saw {method} {} times, expected {count}",
                self.count(method)
            )
        });
    }

    fn spawn<T: Send + 'static, F: std::future::Future<Output = T> + Send + 'static>(
        &self,
        call: impl FnOnce(AppState) -> F,
    ) -> tokio::task::JoinHandle<T> {
        tokio::spawn(call(self.state.clone()))
    }

    async fn open(&self) -> String {
        self.state
            .open_page()
            .await
            .unwrap()
            .target_id()
            .to_string()
    }
}

async fn soon<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(SOON, work)
        .await
        .expect("the call waited on work it does not depend on")
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
}

#[tokio::test]
async fn pages_open_together_and_each_is_tracked_once() {
    let chrome = FakeChrome::start().await;
    chrome.hold("Target.attachToTarget");
    let opening: Vec<_> = (0..4)
        .map(|_| chrome.spawn(|state| async move { state.open_page().await }))
        .collect();
    chrome.sees("Target.createTarget", 4).await;
    chrome.release("Target.attachToTarget");
    let mut opened = HashSet::new();
    for page in opening {
        opened.insert(soon(page).await.unwrap().unwrap().target_id().to_string());
    }
    let tracked: HashSet<String> = chrome
        .state
        .pages()
        .iter()
        .map(|page| page.target_id().to_string())
        .collect();
    assert_eq!(opened.len(), 4);
    assert_eq!(tracked, opened);
}

#[tokio::test]
async fn pages_close_together() {
    let chrome = FakeChrome::start().await;
    let mut pages = Vec::new();
    for _ in 0..4 {
        pages.push(chrome.open().await);
    }
    chrome.hold("Target.closeTarget");
    let closing: Vec<_> = pages
        .into_iter()
        .map(|page| chrome.spawn(|state| async move { state.close_page(&page).await }))
        .collect();
    chrome.sees("Target.closeTarget", 4).await;
    assert_eq!(chrome.state.pages().len(), 4);
    chrome.release("Target.closeTarget");
    for closed in closing {
        soon(closed).await.unwrap().unwrap();
    }
    assert!(chrome.state.pages().is_empty());
}

#[tokio::test]
async fn listing_tabs_waits_for_opening_pages_and_attaches_none_twice() {
    let chrome = FakeChrome::start().await;
    let settled = chrome.open().await;
    let once = chrome.attachments(&settled);
    chrome.hold("Target.attachToTarget");
    let opening: Vec<_> = (0..2)
        .map(|_| chrome.spawn(|state| async move { state.open_page().await }))
        .collect();
    chrome.sees("Target.createTarget", 3).await;
    let listing = chrome.spawn(|state| async move { state.reconcile_pages().await });
    settle().await;
    let late = chrome.spawn(|state| async move { state.open_page().await });
    settle().await;
    assert_eq!(chrome.count("Target.getTargets"), 0);
    assert_eq!(chrome.count("Target.createTarget"), 3);
    chrome.release("Target.attachToTarget");
    let mut opened = vec![settled];
    for page in opening {
        opened.push(soon(page).await.unwrap().unwrap().target_id().to_string());
    }
    let listed: Vec<String> = soon(listing)
        .await
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|tab| tab.info.id.to_string())
        .collect();
    assert_eq!(listed.len(), 3);
    opened.push(soon(late).await.unwrap().unwrap().target_id().to_string());
    for page in &opened {
        assert_eq!(chrome.attachments(page), once, "{page}");
    }
    assert_eq!(chrome.state.pages().len(), 4);
}

#[tokio::test]
async fn attaching_an_open_page_does_not_wait_for_an_opening_one() {
    let chrome = FakeChrome::start().await;
    let page = chrome.open().await;
    chrome.hold("Target.attachToTarget");
    let opening = chrome.spawn(|state| async move { state.open_page().await });
    chrome.sees("Target.createTarget", 2).await;
    let attached = soon(chrome.state.attach_page(&page)).await.unwrap();
    assert_eq!(attached.target_id().as_str(), page);
    chrome.release("Target.attachToTarget");
    soon(opening).await.unwrap().unwrap();
}

#[tokio::test]
async fn two_attaches_of_a_popup_make_one_attachment() {
    let chrome = FakeChrome::start().await;
    let page = chrome.open().await;
    let once = chrome.attachments(&page);
    lock(&chrome.script).targets.push("popup".into());
    chrome.hold("Target.attachToTarget");
    let attaching: Vec<_> = (0..2)
        .map(|_| chrome.spawn(|state| async move { state.attach_page("popup").await }))
        .collect();
    chrome.sees("Target.attachToTarget", once + 1).await;
    chrome.release("Target.attachToTarget");
    for attached in attaching {
        soon(attached).await.unwrap().unwrap();
    }
    assert_eq!(chrome.attachments("popup"), once);
}

#[tokio::test]
async fn closing_a_page_that_is_still_opening_leaves_no_dead_tab() {
    let chrome = FakeChrome::start().await;
    chrome.hold("Target.attachToTarget");
    let opening = chrome.spawn(|state| async move { state.open_page().await });
    chrome.sees("Target.createTarget", 1).await;
    let closing = chrome.spawn(|state| async move { state.close_page("target-1").await });
    settle().await;
    assert_eq!(chrome.count("Target.closeTarget"), 0);
    chrome.release("Target.attachToTarget");
    soon(opening).await.unwrap().unwrap();
    soon(closing).await.unwrap().unwrap();
    assert!(chrome.state.pages().is_empty());
}

#[tokio::test]
async fn a_cancelled_open_frees_the_tab_list() {
    let chrome = FakeChrome::start().await;
    chrome.hold("Target.attachToTarget");
    let opening: Vec<_> = (0..2)
        .map(|_| chrome.spawn(|state| async move { state.open_page().await }))
        .collect();
    chrome.sees("Target.createTarget", 2).await;
    for open in opening {
        open.abort();
        assert!(open.await.err().unwrap().is_cancelled());
    }
    chrome.release("Target.attachToTarget");
    let listed = soon(chrome.state.reconcile_pages()).await.unwrap();
    assert_eq!(listed.len(), 2);
}

#[tokio::test]
async fn a_cancelled_listing_frees_new_pages() {
    let chrome = FakeChrome::start().await;
    chrome.hold("Target.getTargets");
    let listing = chrome.spawn(|state| async move { state.reconcile_pages().await.map(drop) });
    chrome.sees("Target.getTargets", 1).await;
    listing.abort();
    assert!(listing.await.unwrap_err().is_cancelled());
    soon(chrome.open()).await;
}

#[tokio::test]
async fn losing_the_browser_fails_every_opening_page_and_blocks_nothing() {
    let chrome = FakeChrome::start().await;
    chrome.hold("Target.attachToTarget");
    let opening: Vec<_> = (0..3)
        .map(|_| chrome.spawn(|state| async move { state.open_page().await }))
        .collect();
    chrome.sees("Target.createTarget", 3).await;
    chrome.peer.abort();
    for page in opening {
        assert!(soon(page).await.unwrap().is_err());
    }
    assert!(soon(chrome.state.reconcile_pages()).await.is_err());
    assert!(soon(chrome.state.open_page()).await.is_err());
    assert!(chrome.state.pages().is_empty());
}
