use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::*;

type Viewer = WebSocketStream<MaybeTlsStream<TcpStream>>;

enum Do {
    FailFirst,
    AnswerAll,
    Emit(Value),
}

struct SlowChrome {
    transport: Arc<eoka::cdp::Transport>,
    seen: Arc<Mutex<Vec<Value>>>,
    steps: mpsc::UnboundedSender<Do>,
    task: JoinHandle<()>,
}

impl Drop for SlowChrome {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl SlowChrome {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (steps, mut next_step) = mpsc::unbounded_channel();
        let log = seen.clone();
        let task = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
            let mut unanswered: Vec<Value> = Vec::new();
            let mut answering = false;
            loop {
                let replies = tokio::select! {
                    Some(step) = next_step.recv() => match step {
                        Do::FailFirst => vec![json!({
                            "id": unanswered.remove(0),
                            "error": {"code": -32000, "message": "input failed"},
                        })],
                        Do::AnswerAll => {
                            answering = true;
                            unanswered.drain(..).map(|id| json!({"id": id, "result": {}})).collect()
                        }
                        Do::Emit(event) => vec![event],
                    },
                    message = ws.next() => {
                        let Some(Ok(Message::Text(text))) = message else { break };
                        let command: Value = serde_json::from_str(&text).unwrap();
                        log.lock().unwrap().push(command.clone());
                        let method = command["method"].as_str().unwrap();
                        if !answering && (method.starts_with("Input.") || method == "Page.screencastFrameAck") {
                            unanswered.push(command["id"].clone());
                            continue;
                        }
                        let target = command["params"]["targetId"].as_str().unwrap_or_default();
                        vec![json!({"id": command["id"], "result": {"sessionId": format!("session-{target}")}})]
                    }
                };
                for reply in replies {
                    ws.send(Message::text(reply.to_string())).await.unwrap();
                }
            }
        });
        let transport = eoka::cdp::Transport::connect(
            &url,
            Duration::from_secs(30),
            eoka::cdp::CommandFilter::BlockDetectable,
        )
        .await
        .unwrap();
        Self {
            transport: Arc::new(transport),
            seen,
            steps,
            task,
        }
    }

    fn focus(&self, target: &str) -> Option<Focus> {
        Some(Focus {
            transport: self.transport.clone(),
            target_id: target.to_owned(),
        })
    }

    fn step(&self, step: Do) {
        self.steps.send(step).ok().unwrap();
    }

    fn acked(&self, number: u64) -> bool {
        self.commands("Page.screencastFrameAck")
            .iter()
            .any(|ack| ack["params"]["sessionId"] == number)
    }

    fn frame(&self, number: u64) {
        self.sized_frame(number, 1);
    }

    fn sized_frame(&self, number: u64, size: usize) {
        self.step(Do::Emit(json!({
            "method": "Page.screencastFrame",
            "sessionId": "session-one",
            "params": {"sessionId": number, "data": "x".repeat(size), "metadata": {}},
        })));
    }

    fn commands(&self, prefix: &str) -> Vec<Value> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|command| command["method"].as_str().unwrap().starts_with(prefix))
            .cloned()
            .collect()
    }

    fn input(&self) -> Vec<String> {
        self.commands("Input.")
            .iter()
            .map(|command| {
                let params = &command["params"];
                let kind = params["type"].as_str().unwrap();
                match params["key"].as_str() {
                    Some(key) => format!("{kind} {key}"),
                    None => format!("{kind} {}", params["x"]),
                }
            })
            .collect()
    }

    async fn sees(&self, prefix: &str, count: usize) {
        until(&format!("{count} {prefix} commands"), || {
            self.commands(prefix).len() >= count
        })
        .await;
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never happened: {what}"));
}

struct Takeover {
    chrome: SlowChrome,
    running: Running,
}

impl Takeover {
    async fn start() -> Self {
        let chrome = SlowChrome::start().await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = Running::open(listener, port, true);
        running.focus.send_replace(chrome.focus("one"));
        Self { chrome, running }
    }

    async fn viewer(&self) -> Viewer {
        let shared = &self.running.shared;
        let url = format!("ws://127.0.0.1:{}/ws?token={}", shared.port, shared.token);
        let viewer = tokio_tungstenite::connect_async(url).await.unwrap().0;
        self.chrome.sees("Page.startScreencast", 1).await;
        viewer
    }

    async fn with_viewer() -> (Self, Viewer) {
        let takeover = Self::start().await;
        let viewer = takeover.viewer().await;
        (takeover, viewer)
    }
}

async fn first_unacked_frame(takeover: &Takeover) -> u64 {
    for number in 1..=60 {
        takeover.chrome.sized_frame(number, 1024 * 1024);
        let acked = async {
            while !takeover.chrome.acked(number) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        if tokio::time::timeout(Duration::from_millis(500), acked)
            .await
            .is_err()
        {
            return number;
        }
    }
    panic!("every frame was acknowledged although nobody reads them");
}

async fn send(viewer: &mut Viewer, message: Value) {
    viewer
        .send(Message::text(message.to_string()))
        .await
        .unwrap();
}

async fn mouse(viewer: &mut Viewer, kind: &str, x: u32) {
    let button = if matches!(kind, "mousePressed" | "mouseReleased") {
        "left"
    } else {
        "none"
    };
    send(
        viewer,
        json!({"t": "mouse", "type": kind, "x": f64::from(x), "y": 1.0, "button": button}),
    )
    .await;
}

async fn key(viewer: &mut Viewer, kind: &str, key: &str) {
    send(viewer, json!({"t": "key", "type": kind, "key": key})).await;
}

fn typed(text: &str) -> Vec<String> {
    text.chars()
        .flat_map(|ch| [format!("keyDown {ch}"), format!("keyUp {ch}")])
        .collect()
}

#[tokio::test]
async fn a_click_after_many_moves_waits_for_no_reply_and_follows_the_last_move() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    for x in 0..60 {
        mouse(&mut viewer, "mouseMoved", x).await;
    }
    mouse(&mut viewer, "mousePressed", 60).await;
    mouse(&mut viewer, "mouseReleased", 61).await;
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_MOVES_IN_FLIGHT + 3)
        .await;
    let mut expected: Vec<String> = (0..pipeline::MAX_MOVES_IN_FLIGHT)
        .map(|x| format!("mouseMoved {x}.0"))
        .collect();
    expected.extend(
        ["mouseMoved 59.0", "mousePressed 60.0", "mouseReleased 61.0"].map(ToOwned::to_owned),
    );
    assert_eq!(takeover.chrome.input(), expected);
}

#[tokio::test]
async fn a_long_paste_is_typed_whole_and_in_order_with_a_bounded_number_in_flight() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    let text: String = ('a'..='z').cycle().take(100).collect();
    send(&mut viewer, json!({"t": "text", "text": text})).await;
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_IN_FLIGHT)
        .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(takeover.chrome.input().len(), pipeline::MAX_IN_FLIGHT);
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Input.", 200).await;
    assert_eq!(takeover.chrome.input(), typed(&text));
}

#[tokio::test]
async fn buttons_wheels_and_keys_all_arrive_in_the_order_they_were_made() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    let mut expected = Vec::new();
    for x in 0..30 {
        for kind in ["mouseMoved", "mouseWheel", "mousePressed", "mouseReleased"] {
            mouse(&mut viewer, kind, x).await;
            expected.push(format!("{kind} {x}.0"));
        }
        for kind in ["down", "up"] {
            key(&mut viewer, kind, "k").await;
        }
        expected.extend(typed("k"));
    }
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Input.", expected.len()).await;
    assert_eq!(takeover.chrome.input(), expected);
}

#[tokio::test]
async fn a_key_waits_until_the_click_that_may_move_focus_is_answered() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    mouse(&mut viewer, "mousePressed", 1).await;
    mouse(&mut viewer, "mouseReleased", 1).await;
    key(&mut viewer, "down", "k").await;
    takeover.chrome.sees("Input.", 2).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(takeover.chrome.input().len(), 2);
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Input.", 3).await;
}

#[tokio::test]
async fn a_failed_key_stops_the_rest_of_its_paste_but_not_later_input() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    send(&mut viewer, json!({"t": "text", "text": "x".repeat(100)})).await;
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_IN_FLIGHT)
        .await;
    takeover.chrome.step(Do::FailFirst);
    for kind in ["down", "up"] {
        key(&mut viewer, kind, "z").await;
    }
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_IN_FLIGHT + 1)
        .await;
    takeover.chrome.step(Do::AnswerAll);
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_IN_FLIGHT + 2)
        .await;
    let input = takeover.chrome.input();
    assert_eq!(&input[pipeline::MAX_IN_FLIGHT..], typed("z"));
}

#[tokio::test]
async fn ending_control_releases_what_is_still_held() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    key(&mut viewer, "down", "Shift").await;
    mouse(&mut viewer, "mousePressed", 5).await;
    mouse(&mut viewer, "mouseMoved", 9).await;
    takeover.chrome.sees("Input.", 3).await;
    takeover
        .running
        .shared
        .status
        .send_modify(|status| status.control = false);
    takeover.chrome.sees("Input.", 5).await;
    assert_eq!(
        takeover.chrome.input()[3..],
        ["keyUp Shift", "mouseReleased 9.0"]
    );
}

#[tokio::test]
async fn a_leaving_viewer_releases_only_its_own_keys() {
    let (takeover, mut first) = Takeover::with_viewer().await;
    let mut second = takeover.viewer().await;
    key(&mut first, "down", "a").await;
    takeover.chrome.sees("Input.", 1).await;
    key(&mut second, "down", "b").await;
    takeover.chrome.sees("Input.", 2).await;
    first.close(None).await.unwrap();
    takeover.chrome.sees("Input.", 3).await;
    key(&mut second, "up", "b").await;
    takeover.chrome.sees("Input.", 4).await;
    assert_eq!(takeover.chrome.input()[2..], ["keyUp a", "keyUp b"]);
}

#[tokio::test]
async fn the_last_viewer_leaving_still_delivers_its_paste_before_detaching() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    let text = "y".repeat(100);
    send(&mut viewer, json!({"t": "text", "text": text})).await;
    viewer.close(None).await.unwrap();
    takeover
        .chrome
        .sees("Input.", pipeline::MAX_IN_FLIGHT)
        .await;
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Target.detachFromTarget", 1).await;
    assert_eq!(takeover.chrome.input(), typed(&text));
}

#[tokio::test]
async fn switching_tabs_finishes_and_releases_input_on_the_old_tab_first() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    mouse(&mut viewer, "mousePressed", 3).await;
    key(&mut viewer, "down", "k").await;
    takeover.chrome.sees("Input.", 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    takeover
        .running
        .focus
        .send_replace(takeover.chrome.focus("two"));
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Page.startScreencast", 2).await;
    mouse(&mut viewer, "mouseMoved", 8).await;
    takeover.chrome.sees("Input.", 5).await;
    let sent: Vec<(String, String)> = takeover
        .chrome
        .commands("Input.")
        .iter()
        .map(|command| {
            (
                command["sessionId"].as_str().unwrap().to_owned(),
                command["params"]["type"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected = [
        ("session-one", "mousePressed"),
        ("session-one", "keyDown"),
        ("session-one", "mouseReleased"),
        ("session-one", "keyUp"),
        ("session-two", "mouseMoved"),
    ]
    .map(|(session, kind)| (session.to_owned(), kind.to_owned()));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn unanswered_frame_acks_block_neither_later_acks_nor_input() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    for number in 1..=3 {
        takeover.chrome.frame(number);
    }
    takeover.chrome.sees("Page.screencastFrameAck", 3).await;
    mouse(&mut viewer, "mousePressed", 1).await;
    takeover.chrome.sees("Input.", 1).await;
}

#[tokio::test]
async fn frames_stop_while_no_viewer_takes_them_and_resume_with_one_that_does() {
    let (takeover, _stopped_reading) = Takeover::with_viewer().await;
    let unacked = first_unacked_frame(&takeover).await;
    let mut reading = takeover.viewer().await;
    let reads = tokio::spawn(async move { while let Some(Ok(_)) = reading.next().await {} });
    for number in unacked..unacked + 5 {
        if number > unacked {
            takeover.chrome.frame(number);
        }
        until("an acknowledged frame", || takeover.chrome.acked(number)).await;
    }
    reads.abort();
}

#[tokio::test]
async fn a_viewer_that_stays_stalled_is_dropped() {
    let (takeover, _stopped_reading) = Takeover::with_viewer().await;
    first_unacked_frame(&takeover).await;
    assert_eq!(*takeover.running.shared.viewers.borrow(), 1);
    tokio::time::pause();
    tokio::time::advance(server::VIEWER_STALL_TIMEOUT).await;
    tokio::time::resume();
    until("the stalled viewer is dropped", || {
        *takeover.running.shared.viewers.borrow() == 0
    })
    .await;
}
