use crate::ipc::{connect, ClientStream};
use std::process::Command as StdCommand;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::launch_spec::LaunchSpec;
use crate::session;
use eoka_protocol::wire;
use eoka_protocol::{
    CaptchaDatadomeArgs, CaptchaInjectArgs, CaptchaTurnstileArgs, ClearFlagArgs, CloneFromArgs,
    ConsoleArgs, DeleteCookieArgs, DomainArgs, EmulateArgs, FakeCameraArgs, FetchArgs, FillArgs,
    FrameEvalArgs, HeadersArgs, HeldKeyArgs, IdArgs, InterceptAddArgs, KeyArgs, LoadStateArgs,
    ModeArgs, MouseButtonArgs, MouseMoveArgs, NetworkExportArgs, NetworkLogArgs,
    NetworkRecordStartArgs, NetworkReplayArgs, NetworkShowArgs, NetworkWaitArgs, OpenArgs,
    PathArgs, PathStringArgs, Request, Response, ScreenshotArgs, ScriptArgs, SelectArgs,
    SetCookieArgs, SetStorageArgs, SnapshotArgs, StorageArgs, TabIdArgs, TabNewArgs, TargetArgs,
    TextArgs, WaitArgs, WasmFindArgs, WasmReadArgs, WasmWriteArgs,
};

macro_rules! forward_requests {
    ($(fn $name:ident($($arg:ident: $ty:ty)?) => $variant:ident;)*) => {
        $(
            pub async fn $name(&self $(, $arg: $ty)?) -> anyhow::Result<Response> {
                self.call(Request::$variant $(($arg))?).await
            }
        )*
    };
}

#[derive(Debug, Clone)]
pub struct EokaClient {
    session_name: String,
    spec: LaunchSpec,
    sending: Arc<Mutex<()>>,
}

impl EokaClient {
    pub fn new(session_name: impl Into<String>, spec: LaunchSpec) -> Self {
        Self {
            session_name: session_name.into(),
            spec,
            sending: Arc::default(),
        }
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    pub fn launch_spec(&self) -> &LaunchSpec {
        &self.spec
    }

    pub async fn call(&self, request: Request) -> anyhow::Result<Response> {
        let sending = self.sending.clone().lock_owned().await;
        send_in_turn(
            &self.session_name,
            request,
            self.spec.clone(),
            Some(sending),
        )
        .await
    }

    pub async fn operation(&self, id: impl Into<String>) -> anyhow::Result<Response> {
        self.call(Request::OperationGet(eoka_protocol::OperationIdArgs {
            id: id.into(),
        }))
        .await
    }

    pub async fn wait_operation(
        &self,
        id: impl Into<String>,
        timeout_ms: u64,
    ) -> anyhow::Result<Response> {
        self.call(Request::OperationWait(eoka_protocol::OperationWaitArgs {
            id: id.into(),
            timeout_ms,
        }))
        .await
    }

    pub async fn cancel_operation(&self, id: impl Into<String>) -> anyhow::Result<Response> {
        self.call(Request::OperationCancel(eoka_protocol::OperationIdArgs {
            id: id.into(),
        }))
        .await
    }

    forward_requests! {
        fn perform(request: eoka_protocol::ActionPerformArgs) => ActionPerform;
        fn agent_observe(args: eoka_protocol::AgentObserveArgs) => AgentObserve;
        fn agent_step(args: eoka_protocol::AgentStepArgs) => AgentStep;
        fn script_save(args: eoka_protocol::ScriptSaveArgs) => ScriptSave;
        fn script_run(args: eoka_protocol::ScriptRunArgs) => ScriptRun;
        fn script_show() => ScriptShow;
        fn script_clear() => ScriptClear;
        fn open(args: OpenArgs) => Open;
        fn back(args: eoka_protocol::ActionSettings) => Back;
        fn forward(args: eoka_protocol::ActionSettings) => Forward;
        fn reload() => Reload;
        fn snapshot(args: SnapshotArgs) => Snapshot;
        fn screenshot(args: ScreenshotArgs) => Screenshot;
        fn emulate(args: EmulateArgs) => Emulate;
        fn info() => Info;
        fn frames() => Frames;
        fn frame_eval(args: FrameEvalArgs) => FrameEval;
        fn text() => Text;
        fn find(args: TextArgs) => Find;
        fn click(args: eoka_protocol::ClickArgs) => Click;
        fn double_click(args: TargetArgs) => DblClick;
        fn fill(args: FillArgs) => Fill;
        fn select(args: SelectArgs) => Select;
        fn hover(args: TargetArgs) => Hover;
        fn key(args: KeyArgs) => Key;
        fn mouse_down(args: MouseButtonArgs) => MouseDown;
        fn mouse_move(args: MouseMoveArgs) => MouseMove;
        fn mouse_up(args: MouseButtonArgs) => MouseUp;
        fn key_down(args: HeldKeyArgs) => KeyDown;
        fn key_up(args: HeldKeyArgs) => KeyUp;
        fn release_all_inputs() => ReleaseAllInputs;
        fn scroll(args: TargetArgs) => Scroll;
        fn eval(args: ScriptArgs) => Eval;
        fn exec(args: ScriptArgs) => Exec;
        fn fetch(args: FetchArgs) => Fetch;
        fn download_start(args: eoka_protocol::DownloadStartArgs) => DownloadStart;
        fn download_list() => DownloadList;
        fn download_get(args: eoka_protocol::DownloadIdArgs) => DownloadGet;
        fn download_wait(args: eoka_protocol::DownloadWaitArgs) => DownloadWait;
        fn download_cancel(args: eoka_protocol::DownloadIdArgs) => DownloadCancel;
        fn cookies() => Cookies;
        fn set_cookie(args: SetCookieArgs) => SetCookie;
        fn delete_cookie(args: DeleteCookieArgs) => DeleteCookie;
        fn clear_cookies() => ClearCookies;
        fn storage(args: StorageArgs) => Storage;
        fn set_storage(args: SetStorageArgs) => SetStorage;
        fn dump_storage() => DumpStorage;
        fn save_state(args: PathArgs) => SaveState;
        fn load_state(args: LoadStateArgs) => LoadState;
        fn headers(args: HeadersArgs) => Headers;
        fn console(args: ConsoleArgs) => Console;
        fn errors(args: ClearFlagArgs) => Errors;
        fn tab_list() => TabList;
        fn tab_new(args: TabNewArgs) => TabNew;
        fn tab_switch(args: TabIdArgs) => TabSwitch;
        fn tab_close(args: TabIdArgs) => TabClose;
        fn tab_attach(args: TabIdArgs) => TabAttach;
        fn clone_from(args: CloneFromArgs) => CloneFrom;
        fn wait(args: WaitArgs) => Wait;
        fn spa_info() => SpaInfo;
        fn spa_navigate(args: PathStringArgs) => SpaNavigate;
        fn fake_camera(args: FakeCameraArgs) => FakeCamera;
        fn wasm_info() => WasmInfo;
        fn wasm_read(args: WasmReadArgs) => WasmRead;
        fn wasm_write(args: WasmWriteArgs) => WasmWrite;
        fn wasm_find(args: WasmFindArgs) => WasmFind;
        fn intercept_add(args: InterceptAddArgs) => InterceptAdd;
        fn intercept_list() => InterceptList;
        fn intercept_remove(args: IdArgs) => InterceptRemove;
        fn intercept_log(args: ClearFlagArgs) => InterceptLog;
        fn network_record_start(args: NetworkRecordStartArgs) => NetworkRecordStart;
        fn network_record_stop() => NetworkRecordStop;
        fn network_record_status() => NetworkRecordStatus;
        fn network_log(args: NetworkLogArgs) => NetworkLog;
        fn network_show(args: NetworkShowArgs) => NetworkShow;
        fn network_wait(args: NetworkWaitArgs) => NetworkWait;
        fn network_replay(args: NetworkReplayArgs) => NetworkReplay;
        fn network_export(args: NetworkExportArgs) => NetworkExport;
        fn network_clear() => NetworkClear;
        fn js_mode(args: ModeArgs) => JsMode;
        fn js_allow(args: DomainArgs) => JsAllow;
        fn js_block(args: DomainArgs) => JsBlock;
        fn js_remove(args: DomainArgs) => JsRemove;
        fn js_list() => JsList;
        fn close() => Close;
        fn shutdown() => Shutdown;
        fn captcha_datadome(args: CaptchaDatadomeArgs) => CaptchaDatadome;
        fn captcha_turnstile(args: CaptchaTurnstileArgs) => CaptchaTurnstile;
        fn captcha_inject(args: CaptchaInjectArgs) => CaptchaInject;
    }
}

pub async fn send_command(
    session_name: &str,
    request: Request,
    spec: LaunchSpec,
) -> anyhow::Result<Response> {
    send_in_turn(session_name, request, spec, None).await
}

type Sending = Option<OwnedMutexGuard<()>>;

async fn send_in_turn(
    session_name: &str,
    mut request: Request,
    spec: LaunchSpec,
    sending: Sending,
) -> anyhow::Result<Response> {
    let mut reply_limit = None;
    if !matches!(request, Request::SessionHello) {
        if let Ok(stream) = connect(session_name).await {
            let hello = match greet(stream, &spec).await {
                Ok(response) if response.ok => response.data.unwrap_or_default(),
                Ok(_) => return Ok(non_retryable_error("protocol_mismatch", "Daemon compatibility could not be verified. Upgrade explicitly; no browser was restarted and no action was sent.")),
                Err(Lost::Disconnected) => return Ok(other_version(session_name)),
                Err(Lost::Timeout(_)) => return Ok(silent_daemon(session_name)),
            };
            reply_limit = hello["commandLimitMs"].as_u64();
            let required_mode = match &spec {
                LaunchSpec::Launch { headless: true, .. } => Some("headless"),
                LaunchSpec::Launch {
                    headless: false, ..
                } => Some("headed"),
                LaunchSpec::Connect { .. } => Some("connect"),
                LaunchSpec::Reuse => None,
            };
            if let Some(setting) = conflicting_setting(&spec, &hello) {
                return Ok(non_retryable_error("session_configuration_conflict", &format!("Creation setting `{setting}` differs from the existing session. Omit it to reuse the session or choose a new session name.")));
            }
            if required_mode.is_some_and(|mode| hello["mode"] != mode) {
                return Ok(non_retryable_error("session_mode_conflict", "Existing session mode conflicts with the explicit launch mode. Omit launch flags to reuse it or choose a different session name."));
            }
        }
    }
    let operation_id = match &mut request {
        Request::Open(args) => Some(&mut args.operation.operation_id),
        Request::DownloadStart(args) => Some(&mut args.operation_id),
        Request::AgentStep(args) => Some(&mut args.operation_id),
        _ => None,
    };
    if let Some(id) = operation_id {
        id.get_or_insert_with(|| uuid::Uuid::new_v4().to_string());
    }
    if request.is_convenience_action()
        || matches!(
            request,
            Request::AgentStep(_)
                | Request::AgentObserve(_)
                | Request::ActionPerform(_)
                | Request::ActionCommand(_)
                | Request::OperationGet(_)
                | Request::OperationList(_)
                | Request::OperationWait(_)
                | Request::OperationCancel(_)
        )
    {
        return send_operation(session_name, request, &spec, reply_limit, sending).await;
    }
    if matches!(
        request,
        Request::DownloadStart(_)
            | Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)
    ) {
        return Ok(send_download(session_name, &request, &spec, reply_limit, sending).await);
    }
    if let Request::CaptchaDatadome(args) = request {
        return Ok(send_datadome(session_name, args, reply_limit, sending).await);
    }
    if matches!(request, Request::Frames | Request::FrameEval(_)) {
        return Ok(send_existing_session(
            session_name,
            &request,
            "frame_transport_error",
            reply_limit,
            sending,
        )
        .await);
    }
    send_command_once(session_name, request, &spec, reply_limit, sending).await
}

fn conflicting_setting(spec: &LaunchSpec, hello: &serde_json::Value) -> Option<String> {
    if !spec.has_creation_settings() {
        return None;
    }
    match serde_json::from_value(hello["settingFingerprints"].clone()) {
        Ok(running) => spec.conflicting_setting(&running).map(str::to_owned),
        Err(_) => (hello["configurationFingerprint"] != spec.configuration_fingerprint())
            .then(|| "launch options".to_owned()),
    }
}

#[cfg(not(test))]
const HELLO_LIMIT: Duration = Duration::from_secs(5);
#[cfg(test)]
const HELLO_LIMIT: Duration = Duration::from_millis(1000);
const STATUS_LIMIT: Duration = Duration::from_millis(1500);
#[cfg(not(test))]
const REPLY_MARGIN_MS: u64 = 15_000;
#[cfg(test)]
const REPLY_MARGIN_MS: u64 = 200;
const LAUNCH_MARGIN_MS: u64 = 30_000;
const UNKNOWN_COMMAND_LIMIT_MS: u64 = 90_000;

enum Lost {
    Timeout(Duration),
    Disconnected,
}

async fn greet(stream: ClientStream, spec: &LaunchSpec) -> Result<Response, Lost> {
    let LaunchSpec::Connect { ws_url } = spec else {
        return exchange(stream, None, HELLO_LIMIT, None).await;
    };
    let (reader, mut writer) = tokio::io::split(stream);
    let mut reader = tokio::io::BufReader::new(reader);
    let reply = async {
        wire::write_frame(&mut writer, &wire::hello_frame_for(ws_url)).await?;
        wire::read_frame(&mut reader).await
    };
    match tokio::time::timeout(HELLO_LIMIT, reply).await {
        Ok(Ok(Some(reply))) => Ok(wire::response(reply)),
        Ok(_) => Err(Lost::Disconnected),
        Err(_) => Err(Lost::Timeout(HELLO_LIMIT)),
    }
}

async fn exchange(
    stream: ClientStream,
    frame: Option<&serde_json::Value>,
    limit: Duration,
    sending: Sending,
) -> Result<Response, Lost> {
    let (reader, mut writer) = tokio::io::split(stream);
    let mut reader = tokio::io::BufReader::new(reader);
    let reply = async {
        let hello = wire::call(&mut reader, &mut writer, None).await?;
        let Some(frame) = frame.filter(|_| hello.ok) else {
            return Ok(hello);
        };
        wire::write_frame(&mut writer, frame).await?;
        drop(sending);
        let reply = wire::read_frame(&mut reader).await?;
        reply
            .map(wire::response)
            .ok_or_else(|| std::io::Error::other("connection closed"))
    };
    match tokio::time::timeout(limit, reply).await {
        Ok(Ok(response)) => Ok(response),
        Ok(Err(_)) => Err(Lost::Disconnected),
        Err(_) => Err(Lost::Timeout(limit)),
    }
}

fn configured_reply_ms() -> Option<u64> {
    std::env::var(eoka_protocol::env::REPLY_TIMEOUT_MS)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|limit| *limit > 0)
}

fn reply_budget(request: &Request, command_limit_ms: Option<u64>) -> Duration {
    let args = request.args_json();
    let number = |value: &serde_json::Value| value.as_u64();
    let own = match request {
        Request::SessionHello => return HELLO_LIMIT,
        Request::AgentStep(_) | Request::AgentObserve(_) => {
            return Duration::from_millis(
                number(&args["timeout_ms"]).unwrap_or(10_000).min(60_000) + 1_000,
            )
        }
        Request::Wait(_) => number(&args["ms"])
            .max(number(&args["timeout"]))
            .or(Some(10_000)),
        Request::NetworkWait(_) => number(&args["timeout"]).or(Some(10_000)),
        Request::OperationWait(_) | Request::DownloadWait(_) | Request::HandoffWait(_) => {
            number(&args["timeout_ms"]).or(Some(30_000))
        }
        Request::CaptchaDatadome(_) => number(&args["timeout_ms"])
            .map(|limit| limit.saturating_mul(number(&args["max_attempts"]).unwrap_or(1).max(1))),
        Request::CaptchaTurnstile(_) => number(&args["timeout_ms"]),
        Request::ScriptRun(_) => number(&args["timeout_ms"])
            .unwrap_or(300_000)
            .checked_add(LAUNCH_MARGIN_MS),
        Request::Open(_) => Some(
            number(&args["timeout_ms"])
                .unwrap_or(30_000)
                .saturating_add(LAUNCH_MARGIN_MS),
        ),
        Request::TabAttach(_) | Request::TabNew(_) => Some(30_000 + LAUNCH_MARGIN_MS),
        Request::ActionCommand(command) => Some(
            number(&command.arguments["timeout_ms"])
                .max(number(&command.arguments["start_timeout_ms"]))
                .unwrap_or(30_000),
        ),
        Request::ActionPerform(_) => Some(number(&args["options"]["timeout_ms"]).unwrap_or(30_000)),
        Request::Click(_)
        | Request::DblClick(_)
        | Request::Fill(_)
        | Request::Select(_)
        | Request::Hover(_)
        | Request::Key(_)
        | Request::Back(_)
        | Request::Forward(_)
        | Request::HistoryGo(_)
        | Request::Reload => Some(number(&args["timeout_ms"]).unwrap_or(30_000)),
        Request::DownloadStart(_) => number(&args["start_timeout_ms"]).or(Some(30_000)),
        _ => None,
    };
    let limit = own
        .or_else(configured_reply_ms)
        .or(command_limit_ms)
        .unwrap_or(UNKNOWN_COMMAND_LIMIT_MS);
    Duration::from_millis(limit.saturating_add(REPLY_MARGIN_MS))
}

fn session_flag(session_name: &str) -> String {
    if session_name == "default" {
        String::new()
    } else {
        format!("--session {} ", eoka_protocol::shell_word(session_name))
    }
}

fn other_version(session_name: &str) -> Response {
    let flag = session_flag(session_name);
    Response::err_detail(
        eoka_protocol::ErrorDetail::new(
            "protocol_mismatch",
            format!("Session `{session_name}` closed the connection without answering the handshake; it is most likely a daemon from another eoka version. No command was sent."),
        )
        .retryable(false)
        .hint(format!("`eoka update --kill-daemons` stops daemons from other versions, or `eoka {flag}kill` stops this one; both close its browser."))
        .context(not_attempted()),
    )
}

fn not_attempted() -> eoka_protocol::ErrorContext {
    eoka_protocol::ErrorContext {
        action_status: Some(eoka_protocol::ActionStatus::NotAttempted),
        ..Default::default()
    }
}

fn silent_daemon(session_name: &str) -> Response {
    let flag = session_flag(session_name);
    Response::err_detail(
        eoka_protocol::ErrorDetail::new(
            "daemon_unresponsive",
            format!(
                "Session `{session_name}` accepted the connection but did not answer within {:.1} s; its daemon is suspended, overloaded or shutting down. No command was sent.",
                HELLO_LIMIT.as_secs_f64()
            ),
        )
        .retryable(true)
        .hint(format!(
            "Check it with `eoka {flag}status`; the daemon log is {}. If it stays silent, `eoka {flag}kill` force-stops the daemon and closes its browser, losing page state.",
            session::log_path(session_name).display()
        ))
        .context(not_attempted()),
    )
}

pub async fn session_status(session_name: &str) -> Option<serde_json::Value> {
    let stream = connect(session_name).await.ok()?;
    exchange(stream, None, STATUS_LIMIT, None)
        .await
        .ok()
        .filter(|response| response.ok)
        .and_then(|response| response.data)
}

async fn daemon_activity(session_name: &str) -> (String, String) {
    let flag = session_flag(session_name);
    let status = format!("`eoka {flag}status` shows what the session is doing");
    let last_resort = format!(
        "As a last resort `eoka {flag}kill` force-stops the daemon and closes its browser, losing page state; the daemon log is {}.",
        session::log_path(session_name).display()
    );
    let Some(hello) = session_status(session_name).await else {
        if connect(session_name).await.is_err() {
            return (
                "Its daemon is no longer running: it crashed or was stopped.".into(),
                format!(
                    "`eoka {flag}open URL` starts the session again; its page state is gone. The daemon log is {}.",
                    session::log_path(session_name).display()
                ),
            );
        }
        return (
            "The daemon does not answer status probes either, so its process is suspended or overloaded.".into(),
            last_resort,
        );
    };
    let activity = &hello["activity"];
    let blocker = activity["blocker"]["hint"].as_str();
    let state = match activity["busy"]["cmd"].as_str() {
        Some(command) => format!(
            "The daemon is still running `{command}` ({:.1} s so far).",
            activity["busy"]["for_ms"].as_u64().unwrap_or_default() as f64 / 1000.0
        ),
        None if activity.is_object() => {
            "The daemon is idle again, so the reply was lost after the command ended.".into()
        }
        None => {
            "The daemon still answers status probes but does not report what it is running.".into()
        }
    };
    let hint = match blocker {
        Some(blocker) => format!("{blocker} {status}."),
        None => format!("{status}. {last_resort}"),
    };
    (state, hint)
}

async fn unanswered(session_name: &str, request: &Request, lost: Lost) -> Response {
    let command = request.cmd();
    let read_only = eoka_protocol::operation_by_cmd(command).is_some_and(|spec| spec.read_only);
    let (state, hint) = daemon_activity(session_name).await;
    let (code, cause) = match lost {
        Lost::Timeout(limit) => (
            "reply_timeout",
            format!(
                "No reply to `{command}` from session `{session_name}` within {:.1} s.",
                limit.as_secs_f64()
            ),
        ),
        Lost::Disconnected => (
            "transport_error",
            format!("Session `{session_name}` closed the connection before answering `{command}`."),
        ),
    };
    let consequence = if read_only {
        "Nothing was sent again."
    } else {
        "The command may have run; it was not sent again."
    };
    let detail = eoka_protocol::ErrorDetail::new(code, format!("{cause} {state} {consequence}"))
        .retryable(read_only)
        .hint(hint);
    Response::err_detail(if read_only {
        detail
    } else {
        detail.context(eoka_protocol::ErrorContext {
            action_status: Some(eoka_protocol::ActionStatus::MayHaveExecuted),
            ..Default::default()
        })
    })
}

fn no_session(session_name: &str) -> Response {
    let flag = session_flag(session_name);
    Response::err_detail(
        eoka_protocol::ErrorDetail::new(
            "session_unavailable",
            format!("No session named `{session_name}` is running; nothing was sent."),
        )
        .retryable(false)
        .hint(format!(
            "Start it with `eoka {flag}open URL`. `eoka sessions` lists the sessions that are running."
        )),
    )
}

fn non_retryable_error(code: &str, message: &str) -> Response {
    Response::err_detail(eoka_protocol::ErrorDetail::new(code, message).retryable(false))
}

async fn send_download(
    session_name: &str,
    request: &Request,
    spec: &LaunchSpec,
    reply_limit: Option<u64>,
    sending: Sending,
) -> Response {
    use eoka_protocol::{ActionStatus, ErrorContext};
    let id = match request {
        Request::DownloadStart(args) => args.operation_id.as_deref(),
        Request::DownloadWait(args) => Some(args.id.as_str()),
        Request::DownloadGet(args) | Request::DownloadCancel(args) => Some(args.id.as_str()),
        _ => None,
    };
    let starting = matches!(request, Request::DownloadStart(_));
    let job = |code: &str, action_status: Option<ActionStatus>| {
        let never_created = starting && action_status == Some(ActionStatus::NotAttempted);
        id.filter(|_| !never_created && code != "download_not_found")
            .map(str::to_owned)
    };
    let disconnected = |code, message, action_status| {
        Response::err_detail(
            eoka_protocol::ErrorDetail::new(code, message)
                .retryable(false)
                .context(ErrorContext {
                    download_id: job(code, Some(action_status)),
                    action_status: Some(action_status),
                    ..Default::default()
                }),
        )
    };
    let stream = match connect(session_name).await {
        Ok(stream) => stream,
        Err(_) if !matches!(request, Request::DownloadStart(_)) => {
            match start_daemon(session_name, spec).await {
                Ok(stream) => stream,
                Err(_) => {
                    return disconnected(
                        "session_unavailable",
                        "Could not open the download history service",
                        ActionStatus::NotAttempted,
                    )
                }
            }
        }
        Err(_) => return disconnected(
            "session_unavailable",
            "Existing session unavailable; open the intended page first. No daemon was launched.",
            ActionStatus::NotAttempted,
        ),
    };
    let wire = if let Request::DownloadStart(args) = request {
        Request::ActionCommand(eoka_protocol::ActionCommandArgs {
            operation_id: args.operation_id.clone().unwrap_or_default(),
            command: "download_start".into(),
            arguments: request.args_json(),
        })
    } else {
        request.clone()
    };
    let exchanged = exchange(
        stream,
        Some(&wire::request(&wire)),
        reply_budget(request, reply_limit),
        sending,
    )
    .await
    .ok();
    let mut response = match exchanged {
        Some(response) => response,
        None => disconnected(
            "download_transport_error",
            "Session transport failed; the action may have executed. Inspect download list before retrying. No restart or replay was attempted.",
            ActionStatus::MayHaveExecuted,
        ),
    };
    if let Some(error) = response.error_detail.as_mut() {
        let action_status = error
            .context
            .as_ref()
            .and_then(|context| context.action_status);
        if let Some(id) = job(&error.code, action_status) {
            error
                .context
                .get_or_insert_with(Default::default)
                .download_id
                .get_or_insert(id);
        }
    }
    response
}

async fn send_datadome(
    session_name: &str,
    args: CaptchaDatadomeArgs,
    reply_limit: Option<u64>,
    sending: Sending,
) -> Response {
    if let Err(message) = args.validate() {
        return non_retryable_error("invalid_input", message);
    }
    send_existing_session(
        session_name,
        &Request::CaptchaDatadome(args),
        "datadome_transport_error",
        reply_limit,
        sending,
    )
    .await
}

async fn send_existing_session(
    session_name: &str,
    request: &Request,
    transport_error: &str,
    reply_limit: Option<u64>,
    sending: Sending,
) -> Response {
    let Ok(stream) = connect(session_name).await else {
        return non_retryable_error(
            "session_unavailable",
            "Existing session unavailable; open the intended page first. No browser was launched.",
        );
    };
    let exchanged = exchange(
        stream,
        Some(&wire::request(request)),
        reply_budget(request, reply_limit),
        sending,
    )
    .await
    .ok();
    match exchanged {
        Some(response) => response,
        None => non_retryable_error(transport_error, "Session transport failed; the request may have executed. Inspect the existing page before retrying. No replay was attempted."),
    }
}

async fn send_command_once(
    session_name: &str,
    request: Request,
    spec: &LaunchSpec,
    reply_limit: Option<u64>,
    sending: Sending,
) -> anyhow::Result<Response> {
    let stream = match connect(session_name).await {
        Ok(s) => s,
        Err(_)
            if matches!(request, Request::Open(_) | Request::ScriptRun(_))
                || (matches!(request, Request::TabAttach(_))
                    && matches!(spec, LaunchSpec::Connect { .. })) =>
        {
            start_daemon(session_name, spec).await?
        }
        Err(_) => return Ok(no_session(session_name)),
    };

    let wire = wire::request(&request);
    Ok(
        match exchange(
            stream,
            Some(&wire),
            reply_budget(&request, reply_limit),
            sending,
        )
        .await
        {
            Ok(response) => response,
            Err(lost) => unanswered(session_name, &request, lost).await,
        },
    )
}

const DAEMON_POLL: Duration = Duration::from_millis(10);

async fn start_daemon(session_name: &str, spec: &LaunchSpec) -> anyhow::Result<ClientStream> {
    let (mut daemon, log) = launch_daemon(session_name, spec)?;
    let mut deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut exited = false;
    loop {
        tokio::time::sleep(DAEMON_POLL).await;
        if let Ok(stream) = connect(session_name).await {
            std::thread::spawn(move || daemon.wait());
            return Ok(stream);
        }
        if !exited && matches!(daemon.try_wait(), Ok(Some(_))) {
            exited = true;
            deadline = deadline.min(tokio::time::Instant::now() + Duration::from_secs(1));
        }
        if tokio::time::Instant::now() > deadline {
            let sock = session::socket_path(session_name);
            match exited.then(|| last_daemon_error(&log)).flatten() {
                Some(reason) => {
                    anyhow::bail!("Daemon failed to start: {reason} (log {})", log.display())
                }
                None => anyhow::bail!(
                    "Daemon failed to start (socket {} not found after 5s; log {})",
                    sock.display(),
                    log.display()
                ),
            }
        }
    }
}

fn last_daemon_error(log: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(log).ok()?;
    text.lines()
        .rev()
        .find_map(|line| line.strip_prefix("[eoka] daemon error: "))
        .map(str::to_owned)
}

static DAEMON_PROGRAM: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn serve_daemons_from(program: std::path::PathBuf) {
    let _ = DAEMON_PROGRAM.set(program);
}

fn daemon_program(
    host: Option<&std::path::PathBuf>,
    configured: Option<std::ffi::OsString>,
) -> std::path::PathBuf {
    host.cloned()
        .or_else(|| {
            configured
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from)
        })
        .unwrap_or_else(|| "eoka".into())
}

fn launch_daemon(
    session_name: &str,
    spec: &LaunchSpec,
) -> anyhow::Result<(std::process::Child, std::path::PathBuf)> {
    session::check_name(session_name).map_err(anyhow::Error::msg)?;
    session::ensure_runtime_dir()?;

    let program = daemon_program(
        DAEMON_PROGRAM.get(),
        std::env::var_os(eoka_protocol::env::BIN),
    );
    let mut cmd = StdCommand::new(&program);
    cmd.arg("--daemon").arg("--session").arg(session_name);
    let mut proxy_for_stdin = None;

    match spec {
        LaunchSpec::Reuse => {}
        LaunchSpec::Launch {
            headless,
            from_profile,
            clone_state_from,
            no_stealth,
            proxy,
            proxy_pool: _,
            no_js,
            js_allow,
            js_block,
            persist,
            geo_align,
            auto_solve_cloudflare,
            sandbox,
        } => {
            if !*headless {
                cmd.arg("--headed");
            }
            if let Some(p) = from_profile {
                cmd.arg("--from-profile").arg(p);
            }
            if let Some(s) = clone_state_from {
                cmd.arg("--clone-state-from").arg(s);
            }
            if *no_stealth {
                cmd.arg("--no-stealth");
            }
            if *persist {
                cmd.arg("--persist");
            }
            if *geo_align {
                cmd.arg("--geo-align");
            }
            cmd.env_remove(eoka_protocol::env::GEO_ALIGN)
                .env_remove(eoka_protocol::env::NO_GEO_ALIGN);
            if *auto_solve_cloudflare {
                cmd.arg("--auto-solve-cloudflare");
            }
            if !*sandbox {
                cmd.arg("--no-sandbox");
            }
            if let Some(p) = proxy {
                cmd.arg("--proxy-stdin");
                proxy_for_stdin = Some(p.clone());
            }
            if *no_js {
                cmd.arg("--no-js");
            }
            for domain in js_allow {
                cmd.arg("--js-allow").arg(domain);
            }
            for domain in js_block {
                cmd.arg("--js-block").arg(domain);
            }
        }
        LaunchSpec::Connect { ws_url } => {
            cmd.arg("--cdp").arg(ws_url);
        }
    }

    let (log_file, log_path) = session::open_daemon_log(session_name)?;

    cmd.stdin(if proxy_for_stdin.is_some() {
        std::process::Stdio::piped()
    } else {
        std::process::Stdio::null()
    })
    .stdout(std::process::Stdio::null())
    .stderr(log_file);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        keep_standard_handles_private();
        cmd.creation_flags(
            windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP
                | windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
    }

    let mut child = cmd.spawn().map_err(|error| {
        anyhow::anyhow!(
            "Could not start the Eoka daemon with `{}`: {error}. Install the eoka CLI or set EOKA_BIN to its path.",
            program.display()
        )
    })?;
    if let Some(proxy) = proxy_for_stdin {
        use std::io::Write;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow::anyhow!("Daemon stdin was not captured"))?;
        stdin.write_all(format!("{proxy}\n").as_bytes())?;
    }
    eprintln!(
        "[eoka] daemon starting (session={}, log={})",
        session_name,
        log_path.display()
    );
    Ok((child, log_path))
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "clears the inherit flag on this process's own standard handles"
)]
fn keep_standard_handles_private() {
    use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        unsafe {
            let handle = GetStdHandle(which);
            if !handle.is_null() {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

pub fn is_daemon_running(session_name: &str) -> bool {
    crate::ipc::is_listening(session_name)
}

#[cfg(unix)]
pub fn kill_daemon(session_name: &str) -> anyhow::Result<bool> {
    let sock = session::trusted_socket_path(session_name)?;
    let daemon_is_listening = crate::ipc::is_listening(session_name);
    let pid_path = session::pid_path(session_name);
    let original_pid = std::fs::read_to_string(&pid_path).ok();
    let pid = original_pid
        .as_deref()
        .filter(|_| daemon_is_listening)
        .and_then(|pid| pid.trim().parse::<libc::pid_t>().ok())
        .filter(|pid| *pid > 0);
    let killed = pid.is_some_and(|pid| signal(pid, libc::SIGTERM));
    if let Some(pid) = pid.filter(|_| killed) {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while std::fs::read_to_string(&pid_path).ok() == original_pid && is_running(pid) {
            if std::time::Instant::now() >= deadline {
                anyhow::bail!("Daemon is still shutting down; its socket was retained");
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let exited = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < exited && is_running(pid) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    if std::fs::read_to_string(&pid_path).ok() == original_pid {
        let _ = std::fs::remove_file(&sock);
        let _ = std::fs::remove_file(&pid_path);
    }
    Ok(killed)
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "kill has no memory-safety preconditions")]
fn signal(pid: libc::pid_t, signal: libc::c_int) -> bool {
    unsafe { libc::kill(pid, signal) == 0 }
}

#[cfg(unix)]
fn is_running(pid: libc::pid_t) -> bool {
    signal(pid, 0) && !is_zombie(pid)
}

#[cfg(target_os = "linux")]
fn is_zombie(pid: libc::pid_t) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| stat_shows_a_finished_process(&stat))
}

#[cfg(target_os = "linux")]
fn stat_shows_a_finished_process(stat: &str) -> bool {
    const THREADS_AFTER_STATE: usize = 16;
    let Some((_, fields)) = stat.rsplit_once(") ") else {
        return false;
    };
    let mut fields = fields.split(' ');
    let dead = matches!(fields.next(), Some("Z" | "X"));
    let threads = fields.nth(THREADS_AFTER_STATE);
    dead && matches!(threads, Some("0" | "1"))
}

#[cfg(all(unix, not(target_os = "linux")))]
fn is_zombie(_pid: libc::pid_t) -> bool {
    false
}

#[cfg(windows)]
pub fn kill_daemon(session_name: &str) -> anyhow::Result<bool> {
    let pid_path = session::pid_path(session_name);
    let original_pid = std::fs::read_to_string(&pid_path).ok();
    if !crate::ipc::is_listening(session_name) {
        if original_pid.is_some() {
            let _ = std::fs::remove_file(&pid_path);
        }
        return Ok(false);
    }
    let name = session_name.to_owned();
    let asked = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .is_ok_and(|runtime| {
                runtime.block_on(async {
                    let Ok(stream) = connect(&name).await else {
                        return false;
                    };
                    let frame = wire::request(&Request::Shutdown);
                    exchange(stream, Some(&frame), Duration::from_secs(15), None)
                        .await
                        .is_ok()
                })
            })
    })
    .join()
    .unwrap_or(false);
    if asked {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while std::fs::read_to_string(&pid_path).ok() == original_pid
            && crate::ipc::is_listening(session_name)
        {
            if std::time::Instant::now() >= deadline {
                anyhow::bail!("Daemon is still shutting down; its pipe was retained");
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    Ok(asked)
}

async fn send_operation(
    session_name: &str,
    request: Request,
    spec: &LaunchSpec,
    reply_limit: Option<u64>,
    sending: Sending,
) -> anyhow::Result<Response> {
    let args = request.args_json();
    let id = args["operation_id"]
        .as_str()
        .map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned);
    let wire = if request.is_convenience_action() {
        wire::request_frame(
            "action_command",
            serde_json::json!({"operation_id":id,"command":request.cmd(),"arguments":args}),
        )
    } else {
        let mut params = args;
        let queries_an_operation = request.cmd().starts_with("operation_");
        if !matches!(request, Request::AgentObserve(_))
            && !queries_an_operation
            && params.is_object()
        {
            params["operation_id"] = serde_json::json!(id);
        }
        wire::request_frame(request.cmd(), params)
    };
    let stream = match connect(session_name).await {
        Ok(stream) => stream,
        Err(_) if request.cmd().starts_with("operation_") => {
            start_daemon(session_name, spec).await?
        }
        Err(_) if matches!(request, Request::AgentObserve(_)) => {
            return Ok(no_session(session_name))
        }
        Err(_) => {
            let mut response = no_session(session_name);
            response.data = Some(serde_json::json!({"operation_id":id,"status":"not_dispatched"}));
            return Ok(response);
        }
    };
    let lost = match exchange(
        stream,
        Some(&wire),
        reply_budget(&request, reply_limit),
        sending,
    )
    .await
    {
        Ok(response) => return Ok(response),
        Err(lost) => lost,
    };
    let (state, hint) = daemon_activity(session_name).await;
    let cause = match lost {
        Lost::Timeout(limit) => format!("No reply within {:.1} s", limit.as_secs_f64()),
        Lost::Disconnected => "Connection lost".to_owned(),
    };
    if matches!(request, Request::AgentObserve(_)) {
        return Ok(Response::err_detail(
            eoka_protocol::ErrorDetail::new(
                "observation_transport_error",
                format!(
                    "{cause}: the observation is unavailable. {state} No action was requested."
                ),
            )
            .retryable(false)
            .hint(hint),
        ));
    }
    let mut response = Response::err_detail(eoka_protocol::ErrorDetail::new("operation_transport_error", format!("{cause}; inspect operation {id}. Its outcome is unknown. {state} No action was replayed.")).retryable(false).hint(hint).context(eoka_protocol::ErrorContext { operation_id: Some(id.clone()), phase: Some("transport".into()), action_status: Some(eoka_protocol::ActionStatus::MayHaveExecuted), ..Default::default() }));
    response.data = Some(serde_json::json!({"operation_id":id,"status":"outcome_unknown"}));
    Ok(response)
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
