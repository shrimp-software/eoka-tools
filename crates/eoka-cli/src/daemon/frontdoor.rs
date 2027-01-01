use std::collections::VecDeque;
use std::future::Future;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eoka_protocol::sidecar::ServerError;
use eoka_protocol::wire;
use eoka_sdk::ipc::{Listener, ServerStream};
use eoka_server::downloads::DownloadManager;
use eoka_server::engine::blockers::{self, Blocker, Remedies, Surface};
use eoka_server::engine::{Apart, ConnectedChrome, Engine, LoadedTab, TabLoad};
use eoka_server::operations::OperationManager;
use eoka_server::rest::{Awake, Rest};
use eoka_server::session_lanes::{tab_loads_at_once, Admission, Pass, Place, SessionLanes};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader, ReadHalf, WriteHalf},
    sync::{mpsc, watch, OwnedSemaphorePermit, Semaphore},
    task::{JoinHandle, JoinSet},
};

use eoka_protocol::{Request, Response};

pub(super) type Reader = BufReader<ReadHalf<ServerStream>>;

pub(super) struct Admitted {
    pub reader: Reader,
    pub writer: Replier,
    pub request: Request,
    pub arguments: Value,
    pub turn: Turn,
    pub start: Start,
}

pub(super) struct Turn {
    permit: OwnedSemaphorePermit,
}

impl Turn {
    pub fn is_beside_other_tab_loads(&self) -> bool {
        self.permit.num_permits() < tab_loads_at_once()
    }
}

pub(super) enum Start {
    Now(Pass),
    Apart(Queued),
    TabLoad(Queued),
}

pub(super) struct Queued {
    place: Place,
    admission: Admission,
    name: String,
    deadline: tokio::time::Instant,
}

impl Queued {
    pub async fn ready(self) -> Pass {
        self.place.ready().await
    }

    async fn started(
        self,
        board: &Board,
        caller_left: impl Future<Output = ()>,
    ) -> Result<Pass, NotStarted> {
        tokio::select! {
            biased;
            () = board.lanes.stopping() => Err(NotStarted::Stopping),
            pass = self.place.ready() => Ok(pass),
            () = tokio::time::sleep_until(self.deadline) => {
                Err(NotStarted::Busy(self.name, self.admission))
            }
            () = caller_left => Err(NotStarted::CallerLeft),
        }
    }
}

enum NotStarted {
    Stopping,
    Busy(String, Admission),
    CallerLeft,
}

impl NotStarted {
    async fn into_error(self, board: &Board) -> ServerError {
        match self {
            Self::Stopping => stopped(),
            Self::Busy(name, admission) => {
                ServerError::from_detail(board.busy_detail(&name, Some(&admission)).await)
            }
            Self::CallerLeft => blockers::caller_left("tab_new"),
        }
    }

    async fn explain(self, board: &Board, writer: &mut Replier) {
        let _queued = Counted::new(&board.queued);
        let response = match self {
            Self::Stopping => Response::answered(Err(stopped())),
            Self::Busy(name, admission) => board.busy_response(&name, Some(&admission)).await,
            Self::CallerLeft => return,
        };
        reply(writer, response).await;
    }
}

pub(super) struct Replier {
    writer: WriteHalf<ServerStream>,
    id: Value,
    awake: Option<Awake>,
}

impl Replier {
    pub async fn send(&mut self, response: &Response) -> std::io::Result<()> {
        wire::write_frame(&mut self.writer, &wire::reply_frame(&self.id, response)).await
    }
}

struct Running {
    command: String,
    since: Instant,
}

pub(super) struct Board {
    session: String,
    hello: eoka_protocol::SessionHello,
    chrome: ConnectedChrome,
    queue_wait: Duration,
    turns: Arc<Semaphore>,
    loads_tabs_together: AtomicBool,
    pub lanes: SessionLanes,
    pub rest: Rest,
    running: Mutex<Option<Running>>,
    page: Mutex<Option<eoka::Page>>,
    last_request: Mutex<Instant>,
    queued: AtomicUsize,
    waiting: AtomicUsize,
}

struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self(counter)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn queue_wait() -> Duration {
    Duration::from_millis(
        std::env::var(eoka_protocol::env::QUEUE_WAIT_MS)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(5_000),
    )
}

impl Board {
    pub fn new(
        session: &str,
        hello: eoka_protocol::SessionHello,
        chrome: ConnectedChrome,
        rest: Rest,
    ) -> Arc<Self> {
        Arc::new(Self {
            session: session.to_owned(),
            hello,
            chrome,
            queue_wait: queue_wait(),
            turns: Arc::new(Semaphore::new(tab_loads_at_once())),
            loads_tabs_together: AtomicBool::new(false),
            lanes: Default::default(),
            rest,
            running: Mutex::new(None),
            page: Mutex::new(None),
            last_request: Mutex::new(Instant::now()),
            queued: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
        })
    }

    pub fn started(&self, command: &str, arguments: &Value) {
        *locked(&self.running) = Some(Running {
            command: self.remedies().name(command, arguments),
            since: Instant::now(),
        });
    }

    pub fn finished(&self, page: Option<eoka::Page>) {
        *locked(&self.running) = None;
        *locked(&self.page) = page;
    }

    pub fn load_tabs_together(&self, together: bool) {
        self.loads_tabs_together.store(together, Ordering::SeqCst);
    }

    fn permits(&self, request: &Request) -> u32 {
        let loads_a_tab = matches!(request, Request::TabNew(args) if args.url.is_some());
        if loads_a_tab && self.loads_tabs_together.load(Ordering::SeqCst) {
            1
        } else {
            tab_loads_at_once() as u32
        }
    }

    pub fn last_request(&self) -> Instant {
        *locked(&self.last_request)
    }

    pub fn has_waiters(&self) -> bool {
        self.waiting.load(Ordering::SeqCst) + self.queued.load(Ordering::SeqCst) > 0
    }

    fn remedies(&self) -> Remedies<'_> {
        Remedies::for_surface(Surface::Cli, Some(&self.session))
    }

    fn page(&self) -> Option<eoka::Page> {
        locked(&self.page).clone()
    }

    async fn blocker(&self) -> Option<Blocker> {
        let page = self.page()?;
        blockers::confirmed(&page, Duration::ZERO).await
    }

    fn busy(&self, delayed: Option<&Admission>) -> Option<(String, Duration)> {
        delayed
            .and_then(|admission| self.lanes.occupant(Some(admission)))
            .or_else(|| {
                locked(&self.running)
                    .as_ref()
                    .map(|running| (running.command.clone(), running.since.elapsed()))
            })
            .or_else(|| self.lanes.occupant(None))
    }

    async fn activity(&self) -> eoka_protocol::SessionActivity {
        let blocker = self.blocker().await;
        eoka_protocol::SessionActivity {
            busy: self
                .busy(None)
                .map(|(cmd, elapsed)| eoka_protocol::BusyCommand {
                    cmd,
                    for_ms: elapsed.as_millis() as u64,
                }),
            queued: self.queued.load(Ordering::SeqCst),
            blocker: blocker.map(|blocker| eoka_protocol::SessionBlocker {
                blocker: blocker.summary(),
                description: blocker.describe(),
                hint: blocker.remedy(&self.remedies()),
            }),
        }
    }

    async fn hello(&self) -> Value {
        let mut hello = self.hello.clone();
        hello.activity = Some(self.activity().await);
        if let Some(spec) = self.chrome.spec() {
            hello.configuration_fingerprint = spec.configuration_fingerprint();
            hello.setting_fingerprints = spec.setting_fingerprints();
        }
        let mut hello = serde_json::to_value(hello).unwrap_or_default();
        if self.chrome.is_lost() {
            hello["chromeLost"] = true.into();
        }
        hello
    }

    async fn busy_response(&self, command: &str, delayed: Option<&Admission>) -> Response {
        Response::err_detail(self.busy_detail(command, delayed).await)
    }

    async fn busy_detail(
        &self,
        command: &str,
        delayed: Option<&Admission>,
    ) -> eoka_protocol::ErrorDetail {
        let remedies = self.remedies();
        let waiting = self.queued.load(Ordering::SeqCst).saturating_sub(1);
        let others = match waiting {
            0 => String::new(),
            1 => "; 1 more command is queued".into(),
            many => format!("; {many} more commands are queued"),
        };
        let occupant = match self.busy(delayed) {
            Some((running, elapsed)) => format!(
                "`{running}` has been running for {:.1} s{others}",
                elapsed.as_secs_f64()
            ),
            None => format!("another command holds the browser{others}"),
        };
        let hint = match self.blocker().await {
            Some(blocker) => format!("{}. {}", blocker.describe(), blocker.remedy(&remedies)),
            None => format!(
                "Run it again once the running command returns; {} shows what the session is doing.",
                remedies.status()
            ),
        };
        eoka_protocol::ErrorDetail::new(
            "daemon_busy",
            format!(
                "Session `{}` is busy: {occupant}. `{command}` was not started.",
                self.session
            ),
        )
        .retryable(true)
        .hint(hint)
        .context(eoka_protocol::ErrorContext {
            action_status: Some(eoka_protocol::ActionStatus::NotAttempted),
            ..Default::default()
        })
    }
}

pub(super) async fn serve(
    mut listener: Listener,
    board: Arc<Board>,
    operations: OperationManager,
    downloads: DownloadManager,
    accepted: mpsc::Sender<Admitted>,
) {
    let mut connections = JoinSet::new();
    loop {
        let connection = tokio::select! {
            connection = listener.accept() => connection,
            _ = connections.join_next(), if !connections.is_empty() => continue,
        };
        let Ok(stream) = connection else { break };
        *locked(&board.last_request) = Instant::now();
        if connections.len() >= 256 {
            continue;
        }
        connections.spawn(connection_task(
            stream,
            board.clone(),
            operations.clone(),
            downloads.clone(),
            accepted.clone(),
        ));
    }
}

fn mismatch() -> Response {
    Response::err_detail(eoka_protocol::ErrorDetail::new(
        "protocol_mismatch",
        "Client and daemon protocols differ; upgrade explicitly. No browser was restarted and no command was dispatched.",
    ))
}

type Incoming = Result<wire::Incoming, (Value, ServerError)>;

async fn next_frame<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R) -> Option<Incoming> {
    let frame = tokio::time::timeout(Duration::from_secs(5), async {
        if reader
            .fill_buf()
            .await?
            .first()
            .is_some_and(|byte| *byte != b'{')
        {
            return Err(std::io::Error::other("not a session frame"));
        }
        wire::read_frame(reader).await
    })
    .await;
    match frame {
        Ok(Ok(Some(frame))) => Some(wire::incoming(frame)),
        _ => None,
    }
}

async fn refuse(writer: &mut Replier, id: &Value, error: &ServerError) {
    let _ = wire::write_frame(&mut writer.writer, &wire::error_frame(id, error)).await;
}

async fn admitted_frame(reader: &mut Reader, writer: &mut Replier) -> Option<wire::Incoming> {
    match next_frame(reader).await? {
        Ok(frame) => Some(frame),
        Err((id, error)) => {
            refuse(writer, &id, &error).await;
            None
        }
    }
}

async fn connection_task(
    stream: ServerStream,
    board: Arc<Board>,
    operations: OperationManager,
    downloads: DownloadManager,
    accepted: mpsc::Sender<Admitted>,
) {
    let (reader, writer) = tokio::io::split(stream);
    let mut reader = BufReader::new(reader);
    let mut writer = Replier {
        writer,
        id: Value::Null,
        awake: None,
    };
    let Some(hello) = admitted_frame(&mut reader, &mut writer).await else {
        return;
    };
    writer.id = hello.id.clone();
    if hello.method != wire::HELLO || !hello.protocol_matches() {
        reply(&mut writer, mismatch()).await;
        return;
    }
    if let Some(ws_url) = hello.params["cdp"].as_str() {
        board.chrome.move_to(ws_url);
    }
    reply(&mut writer, Response::ok(board.hello().await)).await;
    let Some(incoming) = admitted_frame(&mut reader, &mut writer).await else {
        return;
    };
    writer.id = incoming.id.clone();
    let request = match incoming.request() {
        Ok(request) => request,
        Err(error) => return refuse(&mut writer, &incoming.id, &error).await,
    };
    if matches!(request, Request::SessionHello) {
        reply(&mut writer, Response::ok(board.hello().await)).await;
        return;
    }
    let arguments = incoming.params;
    writer.awake = Some(board.rest.wake().await);
    if matches!(request, Request::OperationWait(_)) {
        if board.waiting.load(Ordering::SeqCst) >= 64 {
            reply(
                &mut writer,
                Response::err_detail(eoka_protocol::ErrorDetail::new(
                    "daemon_busy",
                    "Too many operation waiters; no action was admitted",
                )),
            )
            .await;
            return;
        }
        let _waiting = Counted::new(&board.waiting);
        tokio::select! {
            response = operations.query(request.cmd(), &arguments) => {
                if let Some(response) = response {
                    reply(&mut writer, Response::answered(response)).await;
                }
            }
            () = hung_up(&mut reader) => {}
        }
        return;
    }
    if let Some(response) = operations.query(request.cmd(), &arguments).await {
        reply(&mut writer, Response::answered(response)).await;
        return;
    }
    if DownloadManager::is_query(&request) {
        tokio::select! {
            response = downloads.query(&request) => {
                if let Some(response) = response {
                    reply(&mut writer, Response::answered(response)).await;
                }
            }
            () = hung_up(&mut reader) => {}
        }
        return;
    }
    let name = board.remedies().name(request.cmd(), &arguments);
    let mut budget = board.queue_wait;
    if matches!(request, Request::AgentObserve(_) | Request::AgentStep(_)) {
        if let Some(own) = arguments["timeout_ms"].as_u64() {
            budget = budget.min(Duration::from_millis(own));
        }
    }
    let deadline = tokio::time::Instant::now() + budget;
    let turns = board.turns.clone();
    let permits = board.permits(&request);
    let permit = if let Ok(permit) = turns.clone().try_acquire_many_owned(permits) {
        permit
    } else {
        if let Some(response) = handle_dialog(&board, &operations, &request, &arguments).await {
            reply(&mut writer, response).await;
            return;
        }
        let _queued = Counted::new(&board.queued);
        tokio::select! {
            Ok(permit) = turns.acquire_many_owned(permits) => permit,
            () = tokio::time::sleep_until(deadline) => {
                reply(&mut writer, board.busy_response(&name, None).await).await;
                return;
            }
            () = hung_up(&mut reader) => return,
        }
    };
    let page = board.page();
    let admission = Admission::of(
        &request,
        page.as_ref().map(|page| page.target_id().as_str()),
    );
    let queued = Queued {
        place: board.lanes.enter(admission.clone(), &name),
        admission,
        name,
        deadline,
    };
    let turn = Turn { permit };
    let start = if queued.admission.runs_apart() {
        Start::Apart(queued)
    } else if turn.is_beside_other_tab_loads() {
        Start::TabLoad(queued)
    } else {
        let started = {
            let _queued = Counted::new(&board.queued);
            queued.started(&board, hung_up(&mut reader)).await
        };
        match started {
            Ok(pass) => Start::Now(pass),
            Err(refusal) => return refusal.explain(&board, &mut writer).await,
        }
    };
    let _ = accepted
        .send(Admitted {
            reader,
            writer,
            request,
            arguments,
            turn,
            start,
        })
        .await;
}

pub(super) fn watch_caller(mut reader: Reader) -> (AbortOnDrop, watch::Receiver<bool>) {
    let (caller_left, left) = watch::channel(false);
    let watchdog = tokio::spawn(async move {
        hung_up(&mut reader).await;
        let _ = caller_left.send(true);
    });
    (AbortOnDrop(watchdog), left)
}

pub(super) struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn handle_dialog(
    board: &Board,
    operations: &OperationManager,
    request: &Request,
    arguments: &Value,
) -> Option<Response> {
    let accept = match request.cmd() {
        "dialog_accept" => true,
        "dialog_dismiss" => false,
        _ => return None,
    };
    let page = board.page()?;
    let prompt_text = arguments["prompt_text"].as_str();
    let handled = tokio::time::timeout(
        Duration::from_secs(5),
        blockers::answer(
            operations,
            &page,
            if accept {
                blockers::DialogAnswer::Accept { prompt_text }
            } else {
                blockers::DialogAnswer::Dismiss
            },
        ),
    )
    .await;
    Some(match handled {
        Ok(Ok(reply)) => Response::ok_text(reply),
        Ok(Err(error)) => Response::server_error(error),
        Err(_) => Response::coded(
            eoka_protocol::DetailCode::Timeout,
            "Timeout: the browser did not acknowledge the dialog command",
        ),
    })
}

pub(super) async fn answer_apart(
    board: Arc<Board>,
    mut reader: Reader,
    mut writer: Replier,
    queued: Queued,
    apart: Apart,
) {
    let name = queued.name.clone();
    let started = {
        let _queued = Counted::new(&board.queued);
        queued.started(&board, hung_up(&mut reader)).await
    };
    let pass = match started {
        Ok(pass) => pass,
        Err(refusal) => {
            drop(apart);
            return refusal.explain(&board, &mut writer).await;
        }
    };
    let (_watchdog, left) = watch_caller(reader);
    let answer = tokio::select! {
        biased;
        () = board.lanes.stopping() => Err(stopped()),
        answer = blockers::abandonable(left, apart.answer(&pass)) => answer,
    };
    if let Err(error) = writer.send(&Response::answered(answer)).await {
        eprintln!("[eoka] caller left before `{name}` answered: {error}");
    }
}

const STOP_LIMIT: Duration = Duration::from_secs(6);

pub(super) struct Command {
    pub writer: Replier,
    pub request: Request,
    pub arguments: Value,
    pub caller: (AbortOnDrop, watch::Receiver<bool>),
    pub pass: Option<Pass>,
    pub turn: Turn,
}

pub(super) struct LoadingTab {
    command: Command,
    load: Option<JoinHandle<LoadedTab>>,
}

pub(super) async fn begin_tab(
    handler: &mut Engine,
    board: &Arc<Board>,
    loading: &mut VecDeque<LoadingTab>,
    command: Command,
    queued: Queued,
    shutdown: &mut mpsc::Receiver<()>,
) -> ControlFlow<()> {
    let begin = async {
        match &command.request {
            Request::TabNew(args) => handler.begin_tab(args).await,
            _ => None,
        }
    };
    let (load, flow) = tokio::select! {
        load = begin => (load, ControlFlow::Continue(())),
        _ = shutdown.recv() => (None, ControlFlow::Break(())),
    };
    let left = command.caller.1.clone();
    loading.push_back(LoadingTab {
        load: load.map(|load| tokio::spawn(load_in_order(board.clone(), queued, left, load))),
        command,
    });
    flow
}

async fn load_in_order(
    board: Arc<Board>,
    queued: Queued,
    mut left: watch::Receiver<bool>,
    load: TabLoad,
) -> LoadedTab {
    let caller_left = async {
        let _ = left.wait_for(|left| *left).await;
    };
    let started = {
        let _queued = Counted::new(&board.queued);
        queued.started(&board, caller_left).await
    };
    match started {
        Ok(_pass) => load.await,
        Err(refusal) => LoadedTab::failed(refusal.into_error(&board).await),
    }
}

pub(super) async fn next_loaded(
    loading: &mut VecDeque<LoadingTab>,
) -> (Command, Option<LoadedTab>) {
    let loaded =
        match loading.front_mut().map(|tab| tab.load.as_mut()) {
            Some(Some(load)) => Some(load.await.unwrap_or_else(|error| {
                LoadedTab::failed(ServerError::internal(error.to_string()))
            })),
            Some(None) => None,
            None => std::future::pending().await,
        };
    match loading.pop_front() {
        Some(tab) => (tab.command, loaded),
        None => std::future::pending().await,
    }
}

pub(super) async fn answer(
    handler: &mut Engine,
    board: &Board,
    command: Command,
    loaded: Option<LoadedTab>,
    shutdown: &mut mpsc::Receiver<()>,
) -> ControlFlow<()> {
    let Command {
        mut writer,
        request,
        arguments,
        caller: (_watchdog, left),
        pass: _pass,
        turn: _turn,
    } = command;
    board.started(request.cmd(), &arguments);
    let work = async {
        match (request.clone(), loaded) {
            (Request::TabNew(args), Some(loaded)) => handler.land_tab(None, args, loaded).await,
            (request, _) => handler.handle(request).await,
        }
    };
    let answered = tokio::select! {
        answer = blockers::abandonable(left, work) => Some(answer),
        _ = shutdown.recv() => None,
    };
    let Some(answer) = answered else {
        eprintln!("[eoka] shutting down during `{}`", request.cmd());
        let _ = writer.send(&Response::answered(Err(stopped()))).await;
        return ControlFlow::Break(());
    };
    board.load_tabs_together(handler.loads_tabs_together().await);
    board.finished(handler.current_page());
    if let Err(error) = writer.send(&Response::answered(answer)).await {
        eprintln!(
            "[eoka] caller left before `{}` answered: {error}",
            request.cmd()
        );
    }
    ControlFlow::Continue(())
}

pub(super) async fn stop_loading(loading: &mut VecDeque<LoadingTab>) {
    for mut tab in loading.drain(..) {
        if let Some(load) = tab.load {
            load.abort();
            let _ = load.await;
        }
        reply(&mut tab.command.writer, Response::answered(Err(stopped()))).await;
    }
}

pub(super) async fn stop_apart(board: &Board, calls: &mut JoinSet<()>) {
    board.lanes.stop();
    let _ = tokio::time::timeout(STOP_LIMIT, async {
        while calls.join_next().await.is_some() {}
    })
    .await;
}

pub(super) fn stopped() -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::ShuttingDown,
        "The daemon was asked to stop before this command finished; its effect is unknown",
    )
}

pub(super) async fn hung_up(reader: &mut Reader) {
    let mut probe = [0u8; 1];
    let _ = reader.read(&mut probe).await;
}

async fn reply(writer: &mut Replier, response: Response) {
    match tokio::time::timeout(Duration::from_secs(5), writer.send(&response)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("[eoka] control response disconnected: {error}"),
        Err(_) => eprintln!("[eoka] control response timed out"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn board() -> Arc<Board> {
        let engine = eoka_server::engine::Engine::new("work", eoka_protocol::LaunchSpec::Reuse);
        Board::new(
            "work",
            engine.hello(),
            engine.connected_chrome(),
            Rest::default(),
        )
    }

    #[tokio::test]
    async fn hello_reports_what_the_session_is_doing() {
        let board = board();
        assert!(board.hello().await["activity"]["busy"].is_null());
        board.started("action_command", &json!({"command":"reload"}));
        let hello = board.hello().await;
        assert_eq!(
            hello["protocol"]["major"],
            eoka_protocol::sidecar::PROTOCOL_VERSION.major
        );
        assert_eq!(hello["activity"]["busy"]["cmd"], "reload");
        assert_eq!(hello["activity"]["queued"], 0);
        eoka_protocol::decode_result_for_cmd("session_hello", &hello).unwrap();
        board.finished(None);
        assert!(board.hello().await["activity"]["busy"].is_null());
    }

    #[tokio::test]
    async fn a_busy_refusal_names_the_running_command_and_the_next_step() {
        let board = board();
        board.started("agent_observe", &Value::Null);
        let _first = Counted::new(&board.queued);
        let _second = Counted::new(&board.queued);
        let response = board.busy_response("info", None).await;
        let detail = response.error_detail.unwrap();
        assert_eq!(detail.code, "daemon_busy");
        assert!(detail.message.contains("Session `work` is busy"));
        assert!(detail.message.contains("`view` has been running for"));
        assert!(detail.message.contains("1 more command is queued"));
        assert!(detail.message.contains("`info` was not started"));
        assert!(detail
            .hint
            .unwrap()
            .contains("`eoka --session work status`"));
        assert_eq!(
            detail.context.unwrap().action_status,
            Some(eoka_protocol::ActionStatus::NotAttempted)
        );
    }

    #[tokio::test]
    async fn a_client_from_another_version_is_dropped_at_once() {
        let (client, server) = tokio::io::duplex(1024);
        let (_client_read, mut client_write) = tokio::io::split(client);
        let length_prefixed = [&22u32.to_be_bytes()[..], br#"{"cmd":"session_hello"}"#].concat();
        tokio::io::AsyncWriteExt::write_all(&mut client_write, &length_prefixed)
            .await
            .unwrap();
        let (server_read, _server_write) = tokio::io::split(server);
        let mut reader = BufReader::new(server_read);
        let started = Instant::now();
        assert!(next_frame(&mut reader).await.is_none());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn queued_and_waiting_requests_keep_the_daemon_alive() {
        let board = board();
        assert!(!board.has_waiters());
        {
            let _queued = Counted::new(&board.queued);
            assert!(board.has_waiters());
        }
        assert!(!board.has_waiters());
    }
}
