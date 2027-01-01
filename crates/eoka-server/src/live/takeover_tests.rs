use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::*;

type Viewer = WebSocketStream<MaybeTlsStream<TcpStream>>;

enum Do {
    FailFirst,
    AnswerSent,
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
                        step @ (Do::AnswerSent | Do::AnswerAll) => {
                            answering |= matches!(step, Do::AnswerAll);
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
        self.viewer_with("").await
    }

    async fn viewer_with(&self, options: &str) -> Viewer {
        let shared = &self.running.shared;
        let url = format!(
            "ws://127.0.0.1:{}/ws?token={}{options}",
            shared.port, shared.token
        );
        let viewer = tokio_tungstenite::connect_async(url).await.unwrap().0;
        self.chrome.sees("Page.startScreencast", 1).await;
        viewer
    }

    async fn with_viewer() -> (Self, Viewer) {
        let takeover = Self::start().await;
        let viewer = takeover.viewer().await;
        (takeover, viewer)
    }

    async fn handed_to_person() -> (Self, Viewer) {
        let (takeover, viewer) = Self::with_viewer().await;
        takeover.open_handoff(1);
        (takeover, viewer)
    }

    fn open_handoff(&self, requested_at_ms: u64) {
        self.running.shared.status.send_modify(|status| {
            status.control = false;
            status.handoff = Some(Handoff {
                reason: "Log in".to_owned(),
                state: HandoffState::WithHuman,
                note: None,
                requested_at_ms,
                ended_at_ms: None,
            });
        });
    }

    fn with_person(&self) -> bool {
        self.running.shared.status.borrow().with_human()
    }

    async fn sent_after_a_pause(&self, count: usize) -> Vec<String> {
        self.chrome.sees("Input.", count).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.chrome.input()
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
async fn a_click_after_many_moves_takes_two_round_trips_and_follows_the_last_move() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    for x in 0..60 {
        mouse(&mut viewer, "mouseMoved", x).await;
    }
    mouse(&mut viewer, "mousePressed", 60).await;
    mouse(&mut viewer, "mouseReleased", 61).await;
    let mut expected: Vec<String> = (0..pipeline::MAX_IN_FLIGHT)
        .map(|x| format!("mouseMoved {x}.0"))
        .collect();
    assert_eq!(
        takeover.sent_after_a_pause(pipeline::MAX_IN_FLIGHT).await,
        expected
    );
    takeover.chrome.step(Do::AnswerSent);
    expected.push("mouseMoved 59.0".to_owned());
    assert_eq!(takeover.sent_after_a_pause(expected.len()).await, expected);
    takeover.chrome.step(Do::AnswerSent);
    expected.extend(["mousePressed 60.0", "mouseReleased 61.0"].map(ToOwned::to_owned));
    assert_eq!(takeover.sent_after_a_pause(expected.len()).await, expected);
}

#[tokio::test]
async fn each_pasted_character_waits_for_the_answer_to_the_one_before() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    let text: String = ('a'..='z').cycle().take(100).collect();
    send(&mut viewer, json!({"t": "text", "text": text})).await;
    assert_eq!(takeover.sent_after_a_pause(2).await, typed("a"));
    takeover.chrome.step(Do::AnswerSent);
    assert_eq!(takeover.sent_after_a_pause(4).await, typed("ab"));
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Input.", 200).await;
    assert_eq!(takeover.chrome.input(), typed(&text));
}

#[tokio::test]
async fn wheel_steps_share_a_round_trip_and_none_is_dropped() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    for x in 0..40 {
        mouse(&mut viewer, "mouseWheel", x).await;
    }
    takeover.sent_after_a_pause(pipeline::MAX_IN_FLIGHT).await;
    takeover.chrome.step(Do::AnswerAll);
    takeover.chrome.sees("Input.", 40).await;
    let expected: Vec<String> = (0..40).map(|x| format!("mouseWheel {x}.0")).collect();
    assert_eq!(takeover.chrome.input(), expected);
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
async fn nothing_follows_a_click_or_a_key_until_it_is_answered() {
    for next in ["mouseMoved", "mouseWheel", "mousePressed", "key"] {
        for first in ["click", "Enter", "Tab"] {
            let (takeover, mut viewer) = Takeover::with_viewer().await;
            if first == "click" {
                mouse(&mut viewer, "mousePressed", 1).await;
                mouse(&mut viewer, "mouseReleased", 1).await;
            } else {
                key(&mut viewer, "down", first).await;
                key(&mut viewer, "up", first).await;
            }
            if next == "key" {
                key(&mut viewer, "down", "k").await;
            } else {
                mouse(&mut viewer, next, 2).await;
            }
            let sent = takeover.sent_after_a_pause(2).await;
            assert_eq!(sent.len(), 2, "{next} overtook the answer to {first}");
            takeover.chrome.step(Do::AnswerAll);
            takeover.chrome.sees("Input.", 3).await;
        }
    }
}

#[tokio::test]
async fn only_the_release_of_the_key_in_flight_goes_ahead_of_its_answer() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    key(&mut viewer, "down", "a").await;
    key(&mut viewer, "up", "b").await;
    assert_eq!(takeover.sent_after_a_pause(1).await, ["keyDown a"]);
}

#[tokio::test]
async fn a_failed_key_stops_the_rest_of_its_paste_but_not_later_input() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    send(&mut viewer, json!({"t": "text", "text": "x".repeat(100)})).await;
    for kind in ["down", "up"] {
        key(&mut viewer, kind, "z").await;
    }
    takeover.sent_after_a_pause(2).await;
    takeover.chrome.step(Do::FailFirst);
    takeover.chrome.step(Do::AnswerAll);
    assert_eq!(takeover.sent_after_a_pause(4).await, typed("xz"));
}

#[tokio::test]
async fn handing_back_waits_for_the_paste_and_for_held_keys_to_be_released() {
    let (takeover, mut viewer) = Takeover::handed_to_person().await;
    key(&mut viewer, "down", "Shift").await;
    send(&mut viewer, json!({"t": "text", "text": "abc"})).await;
    send(&mut viewer, json!({"t": "handback", "note": "done"})).await;
    let expected = [
        &["rawKeyDown Shift".to_owned()][..],
        &typed("abc"),
        &["keyUp Shift".to_owned()],
    ]
    .concat();
    for sent in [1, 3, 5, 7, 8] {
        assert_eq!(
            takeover.sent_after_a_pause(sent).await,
            expected[..sent],
            "after {sent}"
        );
        assert!(
            takeover.with_person(),
            "handed back with {sent} sent and unanswered"
        );
        takeover.chrome.step(Do::AnswerSent);
    }
    until("the hand back", || !takeover.with_person()).await;
    let handoff = takeover.running.shared.status.borrow().handoff.clone();
    assert_eq!(handoff.unwrap().note.as_deref(), Some("done"));
    assert_eq!(takeover.chrome.input(), expected);
}

#[tokio::test]
async fn handing_back_drops_what_a_failing_page_has_not_taken() {
    let (takeover, mut viewer) = Takeover::handed_to_person().await;
    for name in ["a", "b", "c"] {
        key(&mut viewer, "down", name).await;
        key(&mut viewer, "up", name).await;
    }
    send(&mut viewer, json!({"t": "handback"})).await;
    takeover.sent_after_a_pause(2).await;
    takeover.chrome.step(Do::FailFirst);
    until("the hand back", || !takeover.with_person()).await;
    takeover.chrome.step(Do::AnswerAll);
    assert_eq!(takeover.sent_after_a_pause(2).await, typed("a"));
}

#[tokio::test]
async fn handing_back_still_ends_when_the_tab_goes_away_mid_paste() {
    let (takeover, mut viewer) = Takeover::handed_to_person().await;
    send(&mut viewer, json!({"t": "text", "text": "abc"})).await;
    send(&mut viewer, json!({"t": "handback"})).await;
    takeover.sent_after_a_pause(2).await;
    assert!(takeover.with_person());
    takeover.chrome.step(Do::Emit(json!({
        "method": "Target.detachedFromTarget",
        "params": {"sessionId": "session-one"},
    })));
    until("the hand back", || !takeover.with_person()).await;
}

#[tokio::test]
async fn a_late_hand_back_does_not_end_the_next_handoff() {
    let (takeover, mut viewer) = Takeover::handed_to_person().await;
    key(&mut viewer, "down", "a").await;
    key(&mut viewer, "up", "a").await;
    send(&mut viewer, json!({"t": "handback"})).await;
    takeover.sent_after_a_pause(2).await;
    takeover.open_handoff(2);
    takeover.chrome.step(Do::AnswerAll);
    key(&mut viewer, "down", "b").await;
    takeover.sent_after_a_pause(3).await;
    assert!(takeover.with_person());
}

#[tokio::test]
async fn nothing_unsent_is_typed_once_control_ends_or_the_view_stops() {
    for stop in [false, true] {
        let (takeover, mut viewer) = Takeover::with_viewer().await;
        send(&mut viewer, json!({"t": "text", "text": "abc"})).await;
        takeover.sent_after_a_pause(2).await;
        if stop {
            let live = Live {
                running: Arc::new(Mutex::new(Some(takeover.running))),
            };
            let chrome = takeover.chrome;
            let stopping = tokio::spawn(async move { live.stop().await });
            tokio::time::sleep(Duration::from_millis(50)).await;
            chrome.step(Do::AnswerAll);
            assert!(stopping.await.unwrap().stopped);
            assert_eq!(chrome.input(), typed("a"));
        } else {
            takeover
                .running
                .shared
                .status
                .send_modify(|status| status.control = false);
            tokio::time::sleep(Duration::from_millis(50)).await;
            takeover.chrome.step(Do::AnswerAll);
            assert_eq!(takeover.sent_after_a_pause(2).await, typed("a"));
        }
    }
}

#[tokio::test]
async fn ending_control_releases_what_is_still_held() {
    let (takeover, mut viewer) = Takeover::with_viewer().await;
    takeover.chrome.step(Do::AnswerAll);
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
    takeover.chrome.step(Do::AnswerAll);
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
    takeover.chrome.sees("Input.", 2).await;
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

async fn next_frame_within(viewer: &mut Viewer, limit: Duration) -> Option<u64> {
    tokio::time::timeout(limit, async {
        loop {
            let text = viewer.next().await.unwrap().unwrap().into_text().unwrap();
            let message: Value = serde_json::from_str(&text).unwrap();
            if message["t"] == "frame" {
                return message["n"].as_u64().unwrap();
            }
        }
    })
    .await
    .ok()
}

#[tokio::test]
async fn a_viewer_that_has_not_seen_a_picture_gets_the_newest_one_next() {
    let takeover = Takeover::start().await;
    let mut viewer = takeover.viewer_with("&seen=1").await;
    takeover.chrome.frame(1);
    let wait = Duration::from_secs(5);
    assert_eq!(next_frame_within(&mut viewer, wait).await, Some(1));
    for number in 2..=5 {
        takeover.chrome.frame(number);
    }
    until("the newest picture", || {
        takeover
            .running
            .shared
            .frames
            .borrow()
            .as_ref()
            .is_some_and(|frame| frame.number == 5)
    })
    .await;
    let early = next_frame_within(&mut viewer, Duration::from_millis(50)).await;
    assert_eq!(early, None);
    send(&mut viewer, json!({"t": "seen", "n": 1})).await;
    assert_eq!(next_frame_within(&mut viewer, wait).await, Some(5));
}

#[tokio::test]
async fn a_viewer_that_never_says_it_saw_a_picture_is_dropped() {
    let takeover = Takeover::start().await;
    let mut viewer = takeover.viewer_with("&seen=1").await;
    takeover.chrome.frame(1);
    next_frame_within(&mut viewer, Duration::from_secs(5)).await;
    tokio::time::pause();
    tokio::time::advance(server::PICTURE_ARRIVAL_TIMEOUT).await;
    tokio::time::resume();
    until("the stalled viewer is dropped", || {
        *takeover.running.shared.viewers.borrow() == 0
    })
    .await;
}

#[tokio::test]
async fn a_picture_that_takes_longer_than_a_stall_to_arrive_still_counts_as_seen() {
    let takeover = Takeover::start().await;
    let mut viewer = takeover.viewer_with("&seen=1").await;
    takeover.chrome.frame(1);
    let wait = Duration::from_secs(5);
    assert_eq!(next_frame_within(&mut viewer, wait).await, Some(1));
    tokio::time::pause();
    tokio::time::advance(server::VIEWER_STALL_TIMEOUT * 2).await;
    tokio::time::resume();
    send(&mut viewer, json!({"t": "seen", "n": 1})).await;
    takeover.chrome.frame(2);
    assert_eq!(next_frame_within(&mut viewer, wait).await, Some(2));
}
