use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::{Barrier, Notify};

const PATIENCE: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(150);

#[derive(Clone)]
struct Fake {
    started: Arc<std::sync::Mutex<Vec<String>>>,
    finished: Arc<std::sync::Mutex<Vec<String>>>,
    rendezvous: Arc<Barrier>,
    gate: Arc<Notify>,
    closed: Arc<AtomicBool>,
    shutdowns: Arc<AtomicUsize>,
}

impl Fake {
    fn new() -> Self {
        Self {
            started: Default::default(),
            finished: Default::default(),
            rendezvous: Arc::new(Barrier::new(2)),
            gate: Arc::new(Notify::new()),
            closed: Default::default(),
            shutdowns: Default::default(),
        }
    }

    fn started(&self) -> Vec<String> {
        self.started.lock().unwrap().clone()
    }

    fn finished(&self) -> Vec<String> {
        self.finished.lock().unwrap().clone()
    }
}

impl Backend for Fake {
    async fn dispatch(&self, method: &str, params: Value) -> Result<Value, ServerError> {
        let label = params["label"].as_str().unwrap_or(method).to_owned();
        self.started.lock().unwrap().push(label.clone());
        match params["behaviour"].as_str().unwrap_or("answer") {
            "never" => std::future::pending::<()>().await,
            "rendezvous" => {
                self.rendezvous.wait().await;
            }
            "gate" => self.gate.notified().await,
            "sleep" => {
                tokio::time::sleep(Duration::from_millis(params["ms"].as_u64().unwrap())).await;
            }
            "close" => self.closed.store(true, Ordering::Release),
            _ => {}
        }
        self.finished.lock().unwrap().push(label.clone());
        Ok(json!({ "label": label }))
    }

    fn overtakes(&self, request: &Request) -> bool {
        request.params["overtakes"] == true
    }

    fn should_shutdown(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    async fn shutdown(&self) -> Result<(), ServerError> {
        self.shutdowns.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
}

struct Harness {
    fake: Fake,
    jobs: mpsc::Sender<Job>,
    cancels: mpsc::UnboundedSender<Value>,
    responses: mpsc::Receiver<Outgoing>,
    stop: watch::Sender<bool>,
    permits: Arc<Semaphore>,
    worker: tokio::task::JoinHandle<Result<(), ServerError>>,
}

impl Harness {
    fn start() -> Self {
        let fake = Fake::new();
        let (jobs, job_receiver) = mpsc::channel(MAX_IN_FLIGHT);
        let (cancels, cancel_receiver) = mpsc::unbounded_channel();
        let (output, responses) = mpsc::channel(MAX_IN_FLIGHT + 1);
        let (stop, shutdown) = watch::channel(false);
        let worker = tokio::spawn(worker(
            fake.clone(),
            job_receiver,
            cancel_receiver,
            output,
            shutdown,
            stop.clone(),
        ));
        Self {
            fake,
            jobs,
            cancels,
            responses,
            stop,
            permits: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
            worker,
        }
    }

    fn send(&self, id: u64, method: &str, params: Value) {
        let request = Request {
            id: json!(id),
            method: method.to_owned(),
            params,
        };
        let job = Job {
            operation_id: operation_id(&request),
            request,
            permit: self.permits.clone().try_acquire_owned().unwrap(),
        };
        assert!(self.jobs.try_send(job).is_ok());
    }

    fn cancel(&self, id: u64) {
        assert!(self.cancels.send(json!(id)).is_ok());
    }

    async fn reply(&mut self) -> Value {
        let outgoing = tokio::time::timeout(PATIENCE, self.responses.recv())
            .await
            .expect("a response must arrive")
            .expect("the response queue must stay open");
        serde_json::to_value(&outgoing.response).unwrap()
    }

    async fn replies(&mut self, count: usize) -> Vec<Value> {
        let mut replies = Vec::new();
        for _ in 0..count {
            replies.push(self.reply().await);
        }
        replies.sort_by_key(|reply| reply["id"].as_u64());
        replies
    }

    async fn quiet(&mut self) {
        assert!(
            tokio::time::timeout(QUIET, self.responses.recv())
                .await
                .is_err(),
            "no response may arrive yet"
        );
    }

    async fn finish(self) -> Fake {
        self.stop.send_replace(true);
        tokio::time::timeout(PATIENCE, self.worker)
            .await
            .expect("the worker must stop")
            .unwrap()
            .unwrap();
        self.fake
    }
}

fn page(page: &str, label: &str, behaviour: &str) -> Value {
    json!({ "pageId": page, "label": label, "behaviour": behaviour })
}

#[tokio::test]
async fn requests_for_different_pages_are_in_flight_together() {
    let mut harness = Harness::start();
    harness.send(1, "eval", page("a", "a", "rendezvous"));
    harness.send(2, "eval", page("b", "b", "rendezvous"));
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["result"]["label"], "a");
    assert_eq!(replies[1]["result"]["label"], "b");
    harness.finish().await;
}

#[tokio::test]
async fn a_page_that_never_answers_delays_only_its_own_requests() {
    let mut harness = Harness::start();
    harness.send(1, "eval", page("a", "stuck", "never"));
    harness.send(2, "info", page("a", "behind stuck", "answer"));
    harness.send(3, "info", page("b", "other page", "answer"));
    harness.send(4, "browser.new_page", json!({ "label": "new page" }));
    harness.send(5, "browser.tabs", json!({ "label": "tabs" }));
    let replies = harness.replies(3).await;
    assert_eq!(
        replies
            .iter()
            .map(|reply| reply["id"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [3, 4, 5]
    );
    harness.quiet().await;
    assert!(!harness.fake.started().contains(&"behind stuck".to_owned()));
    harness.stop.send_replace(true);
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["error"]["code"], "Cancelled");
    assert_eq!(replies[1]["id"], 2);
    assert_eq!(replies[1]["error"]["code"], "ShuttingDown");
    let fake = harness.finish().await;
    assert_eq!(fake.shutdowns.load(Ordering::Acquire), 1);
}

#[tokio::test]
async fn a_cancelled_read_frees_its_page_and_actions_ignore_request_cancellation() {
    let mut harness = Harness::start();
    harness.send(1, "wait", page("a", "running wait", "never"));
    harness.send(2, "eval", page("a", "queued eval", "never"));
    harness.send(3, "info", page("a", "title", "answer"));
    let mut action = page("b", "action", "gate");
    action["operation_id"] = json!("op");
    harness.send(4, "actions.perform", action);
    harness.send(5, "mouse.down", page("c", "held input", "gate"));
    harness.quiet().await;
    harness.cancel(2);
    let queued = harness.reply().await;
    assert_eq!(queued["id"], 2);
    assert_eq!(queued["error"]["code"], "Cancelled");
    harness.cancel(1);
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["error"]["code"], "Cancelled");
    assert_eq!(replies[1]["result"]["label"], "title");
    harness.cancel(4);
    harness.cancel(5);
    harness.cancel(99);
    harness.quiet().await;
    harness.fake.gate.notify_waiters();
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["result"]["label"], "action");
    assert_eq!(replies[1]["result"]["label"], "held input");
    let fake = harness.finish().await;
    assert!(!fake.started().contains(&"queued eval".to_owned()));
}

#[tokio::test]
async fn a_request_that_clears_a_blocked_page_runs_while_that_page_is_stuck() {
    let mut harness = Harness::start();
    harness.send(1, "captcha.turnstile", page("a", "stuck", "never"));
    harness.send(2, "info", page("a", "queued", "answer"));
    harness.send(
        3,
        "dialog.accept",
        json!({ "pageId": "a", "label": "accept", "overtakes": true }),
    );
    let accepted = harness.reply().await;
    assert_eq!(accepted["id"], 3);
    assert_eq!(accepted["result"]["label"], "accept");
    harness.quiet().await;
    assert_eq!(harness.fake.started(), ["stuck", "accept"]);
    harness.finish().await;
}

#[tokio::test]
async fn one_page_runs_its_requests_in_admission_order() {
    let mut harness = Harness::start();
    for (id, ms) in [(1, 60), (2, 30), (3, 1), (4, 15), (5, 0)] {
        harness.send(
            id,
            "eval",
            json!({ "pageId": "a", "label": id.to_string(), "behaviour": "sleep", "ms": ms }),
        );
        harness.send(
            id + 10,
            "eval",
            json!({ "pageId": "b", "label": (id + 10).to_string(), "behaviour": "sleep", "ms": 60 - ms }),
        );
    }
    harness.replies(10).await;
    let fake = harness.finish().await;
    for order in [fake.started(), fake.finished()] {
        for lane in [["1", "2", "3", "4", "5"], ["11", "12", "13", "14", "15"]] {
            let seen: Vec<&str> = order
                .iter()
                .map(String::as_str)
                .filter(|label| lane.contains(label))
                .collect();
            assert_eq!(seen, lane);
        }
    }
}

#[tokio::test]
async fn browser_lifecycle_waits_for_earlier_requests_and_ends_the_session() {
    let mut harness = Harness::start();
    harness.send(1, "eval", page("a", "earlier", "gate"));
    harness.send(
        2,
        "browser.close",
        json!({ "label": "close", "behaviour": "close" }),
    );
    harness.send(3, "info", page("b", "later", "answer"));
    harness.quiet().await;
    assert_eq!(harness.fake.started(), ["earlier"]);
    harness.fake.gate.notify_one();
    let replies = harness.replies(3).await;
    assert_eq!(replies[0]["result"]["label"], "earlier");
    assert_eq!(replies[1]["result"]["label"], "close");
    assert_eq!(replies[2]["error"]["code"], "ShuttingDown");
    assert_eq!(harness.fake.started(), ["earlier", "close"]);
    let worker = tokio::time::timeout(PATIENCE, &mut harness.worker).await;
    assert!(matches!(worker, Ok(Ok(Ok(())))));
    assert!(*harness.stop.borrow());
    assert_eq!(harness.fake.shutdowns.load(Ordering::Acquire), 1);
}

#[tokio::test]
async fn a_fresh_operation_control_follows_only_its_own_admission() {
    let mut harness = Harness::start();
    let operation = "6e8b0670-a457-4ce1-8d21-f1e4cf8c8e9b";
    harness.send(
        1,
        "actions.perform",
        json!({ "pageId": "a", "operation_id": operation, "label": "admission", "behaviour": "gate" }),
    );
    harness.send(
        2,
        "operations.get",
        json!({ "id": operation, "label": "get" }),
    );
    harness.send(
        3,
        "operations.get",
        json!({ "id": "00000000-0000-4000-8000-000000000000", "label": "unrelated" }),
    );
    let unrelated = harness.reply().await;
    assert_eq!(unrelated["id"], 3);
    harness.quiet().await;
    assert_eq!(harness.fake.started(), ["admission", "unrelated"]);
    harness.fake.gate.notify_one();
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["result"]["label"], "admission");
    assert_eq!(replies[1]["result"]["label"], "get");
    assert_eq!(harness.fake.finished(), ["unrelated", "admission", "get"]);
    harness.finish().await;
}

#[tokio::test]
async fn shutdown_lets_protected_requests_finish_and_interrupts_the_rest() {
    let mut harness = Harness::start();
    harness.send(
        1,
        "actions.perform",
        json!({ "pageId": "a", "label": "admission", "behaviour": "gate" }),
    );
    harness.send(2, "eval", page("b", "ordinary", "never"));
    harness.send(
        3,
        "page.fill",
        json!({ "pageId": "c", "operation_id": "op", "label": "typed admission", "behaviour": "gate" }),
    );
    harness.send(4, "info", page("b", "queued", "answer"));
    while harness.fake.started().len() < 3 {
        tokio::task::yield_now().await;
    }
    harness.stop.send_replace(true);
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["id"], 2);
    assert_eq!(replies[0]["error"]["code"], "Cancelled");
    assert_eq!(replies[1]["id"], 4);
    assert_eq!(replies[1]["error"]["code"], "ShuttingDown");
    harness.quiet().await;
    assert_eq!(harness.fake.shutdowns.load(Ordering::Acquire), 0);
    harness.fake.gate.notify_waiters();
    let replies = harness.replies(2).await;
    assert_eq!(replies[0]["result"]["label"], "admission");
    assert_eq!(replies[1]["result"]["label"], "typed admission");
    let fake = harness.finish().await;
    assert_eq!(fake.shutdowns.load(Ordering::Acquire), 1);
}

struct SlotProbe {
    permits: Arc<Semaphore>,
    free_when_written: Arc<std::sync::Mutex<Vec<usize>>>,
}

impl AsyncWrite for SlotProbe {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        bytes: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        self.free_when_written
            .lock()
            .unwrap()
            .push(self.permits.available_permits());
        std::task::Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

#[tokio::test]
async fn an_in_flight_slot_is_free_before_its_response_reaches_the_client() {
    let permits = Arc::new(Semaphore::new(2));
    let free_when_written = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (responses, receiver) = mpsc::channel(4);
    for id in [1, 2] {
        let permit = permits.clone().try_acquire_owned().unwrap();
        let queued = Outgoing::new(json!(id), Ok(json!({})), None, Some(permit));
        assert!(responses.try_send(queued).is_ok());
    }
    assert_eq!(permits.available_permits(), 0);
    drop(responses);
    writer(
        SlotProbe {
            permits: permits.clone(),
            free_when_written: free_when_written.clone(),
        },
        receiver,
    )
    .await
    .unwrap();
    assert_eq!(*free_when_written.lock().unwrap(), [1, 2]);
}

async fn written(error: ServerError) -> Value {
    let (responses, receiver) = mpsc::channel(1);
    assert!(responses
        .try_send(Outgoing::new(json!(7), Err(error), None, None))
        .is_ok());
    drop(responses);
    let mut line = Vec::new();
    writer(&mut line, receiver).await.unwrap();
    serde_json::from_slice(&line).unwrap()
}

#[tokio::test]
async fn a_blocked_page_error_is_written_with_its_blocker() {
    let blocked = ServerError::blocked(
        eoka_protocol::ErrorDetail::new("dialog_open", "A JavaScript alert dialog is open"),
        Some(eoka_protocol::sidecar::PageBlocker::Dialog {
            dialog_type: "alert".into(),
            message: "are you sure?".into(),
            url: "https://example.test/".into(),
            elapsed_ms: 10,
        }),
    );
    let reply = written(blocked).await;
    assert_eq!(reply["id"], 7);
    assert_eq!(reply["error"]["code"], "DialogOpen");
    assert_eq!(reply["error"]["data"]["detail"]["code"], "dialog_open");
    assert_eq!(reply["error"]["data"]["blocker"]["kind"], "dialog");
    assert_eq!(
        reply["error"]["data"]["blocker"]["message"],
        "are you sure?"
    );
    let ordinary = written(ServerError::invalid_page("gone")).await;
    assert_eq!(ordinary["error"]["code"], "InvalidPage");
}

#[test]
fn requests_are_routed_by_the_page_they_address() {
    let request = |method: &str, params: Value| Request {
        id: json!(1),
        method: method.to_owned(),
        params,
    };
    for method in ["browser.launch", "browser.connect", "browser.close"] {
        assert_eq!(lane(&request(method, json!({}))), Lane::Barrier);
    }
    for method in [
        "info",
        "eval",
        "text",
        "browser.close_tab",
        "actions.perform",
        "agent.step",
        "recording.start",
        "console",
    ] {
        assert_eq!(
            lane(&request(method, json!({ "pageId": "tab" }))),
            Lane::Page("tab".into())
        );
    }
    for (method, params) in [
        ("browser.new_page", json!({})),
        ("browser.tabs", json!({})),
        ("info", json!({})),
        ("info", json!({ "pageId": 7 })),
        ("live.wait", json!({ "pageId": "tab" })),
    ] {
        assert_eq!(lane(&request(method, params)), Lane::Independent);
    }
}

const PIPE: usize = 64;
const STALL: Duration = Duration::from_secs(3600);
const HANG_UP: Duration = Duration::from_secs(5);

struct Client {
    input: tokio::io::DuplexStream,
    output: tokio::io::BufReader<tokio::io::DuplexStream>,
    server: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Client {
    async fn stalled(requests: usize) -> Self {
        let (input, server_input) = tokio::io::duplex(1 << 20);
        let (server_output, output) = tokio::io::duplex(PIPE);
        let server = tokio::spawn(serve(
            tokio::io::BufReader::new(server_input),
            server_output,
            AppState::new(),
        ));
        let mut client = Self {
            input,
            output: tokio::io::BufReader::new(output),
            server,
        };
        for id in 1..=requests {
            client.hello(id).await;
        }
        tokio::time::sleep(STALL).await;
        client
    }

    async fn send(&mut self, id: usize, method: &str, params: Value) {
        let mut line =
            serde_json::to_vec(&json!({"id": id, "method": method, "params": params})).unwrap();
        line.push(b'\n');
        self.input.write_all(&line).await.unwrap();
    }

    async fn hello(&mut self, id: usize) {
        let protocol = eoka_protocol::sidecar::PROTOCOL_VERSION;
        self.send(id, "server.hello", json!({ "protocol": protocol }))
            .await;
    }

    async fn reply(&mut self) -> Value {
        let mut line = String::new();
        tokio::io::AsyncBufReadExt::read_line(&mut self.output, &mut line)
            .await
            .unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn ended(server: tokio::task::JoinHandle<anyhow::Result<()>>) -> anyhow::Result<()> {
        tokio::time::timeout(HANG_UP, server)
            .await
            .expect("the server must stop promptly")
            .unwrap()
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_that_stops_reading_gets_every_reply_when_it_returns() {
    let mut client = Client::stalled(MAX_IN_FLIGHT).await;
    assert!(!client.server.is_finished());
    for id in 1..=MAX_IN_FLIGHT {
        let reply = client.reply().await;
        assert_eq!(reply["id"], id);
        assert!(reply.get("result").is_some(), "{reply}");
    }
    client.hello(MAX_IN_FLIGHT + 1).await;
    assert_eq!(client.reply().await["id"], MAX_IN_FLIGHT + 1);
    client
        .send(MAX_IN_FLIGHT + 2, "server.shutdown", json!({}))
        .await;
    assert_eq!(client.reply().await["result"], json!({}));
    Client::ended(client.server).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_client_that_vanishes_mid_reply_ends_the_server() {
    let Client {
        input,
        output,
        server,
    } = Client::stalled(2).await;
    assert!(!server.is_finished());
    drop(output);
    Client::ended(server).await.unwrap();
    drop(input);
}

#[tokio::test(start_paused = true)]
async fn closing_stdin_ends_the_server_while_replies_are_unread() {
    let Client {
        input,
        output,
        server,
    } = Client::stalled(2).await;
    assert!(!server.is_finished());
    drop(input);
    Client::ended(server).await.unwrap();
    drop(output);
}

#[tokio::test(start_paused = true)]
async fn shutdown_does_not_wait_for_a_client_that_stopped_reading() {
    let mut client = Client::stalled(2).await;
    assert!(!client.server.is_finished());
    client.send(3, "server.shutdown", json!({})).await;
    let error = Client::ended(client.server).await.unwrap_err();
    assert!(error.to_string().contains("response drain"), "{error}");
}
