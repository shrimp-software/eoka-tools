mod agent;
mod api;
pub mod blockers;
mod captcha;
mod closed_tab;
mod commands;
mod downloads;
#[cfg(test)]
mod error_tests;
mod eval;
#[cfg(test)]
mod fetch_tests;
mod fetch_worker;
mod intercept;
mod intercept_files;
mod network;
mod network_ops;
#[cfg(test)]
mod network_sync_tests;
mod operations;
pub mod page_ops;
mod persist;
pub mod profile;
mod proxy_forward;
mod reconnect;
mod scope;
mod script;
mod script_policy;
pub mod shared_chrome;
pub(crate) mod state;
mod storage;
mod tab_load;
mod tabs;
mod target;
mod wasm;

use fetch_worker::*;
use futures_util::future::BoxFuture;
pub(crate) use page_ops::another_call_may_satisfy;
pub use reconnect::ConnectedChrome;
pub use scope::{Apart, Begun, PageScope, Prepared};
use storage::*;
pub use tab_load::{LoadedTab, TabLoad};

use eoka_protocol::{
    ActionCommandArgs, CaptchaInjectArgs, ClearFlagArgs, CloneFromArgs, ConsoleArgs,
    DeleteCookieArgs, EmulateArgs, FakeCameraArgs, HeadersArgs, IdArgs, InterceptAddArgs,
    InterceptLogRecord, LoadStateArgs, NetworkExportArgs, NetworkLogArgs, NetworkRecordStartArgs,
    NetworkShowArgs, NetworkWaitArgs, OpenArgs, PathArgs, PathStringArgs, RecordingIdArgs,
    RecordingStartArgs, ScreenshotArgs, ScriptMode, SetCookieArgs, SetStorageArgs, SnapshotArgs,
    StorageArgs, TabIdArgs, TabNewArgs, TargetArgs, TextArgs,
};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use crate::annotate;
use crate::recordings::RecordingControl;
use ::eoka_solvers::{build_captcha_inject_js, parse_captcha_inject_kind};
use base64::Engine as _;
use eoka::cdp::{CommandDispatch, RequestPause, Session as CdpSession};
use serde_json::{json, Value};

use crate::tabs::Tab;
use eoka_protocol::launch_spec::LaunchSpec;
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Answer, Reply, Request, Response, SessionHello, SessionMode};
use intercept::{InterceptState, SharedIntercept};
use network::{NetworkConfig, NetworkRecorder};
use persist::{
    capture_state, ensure_console_capture, read_console_capture, restore_cookies, restore_state,
    SavedState,
};
use script_policy::ScriptPolicyState;
use state::BrowserState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use target::{add_init_script, click_once, json_str, title_nonblocking, wait_for_stable};

#[doc(hidden)]
pub mod test_support {
    pub use super::intercept_files::FILE_SLOT;
}

pub(crate) trait Coded<T> {
    fn coded(self, code: eoka_protocol::DetailCode) -> Result<T, ServerError>;
}

impl<T, E: std::fmt::Display> Coded<T> for Result<T, E> {
    fn coded(self, code: eoka_protocol::DetailCode) -> Result<T, ServerError> {
        self.map_err(|error| ServerError::coded(code, error.to_string()))
    }
}

static HOST_VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

pub fn set_host_version(version: &'static str) {
    let _ = HOST_VERSION.set(version);
}

pub(crate) fn host_version() -> &'static str {
    HOST_VERSION
        .get()
        .copied()
        .unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Clone, Copy)]
enum FirstTab {
    Needed,
    Replaced,
}

pub struct Engine {
    spoken: Option<String>,
    agent: crate::agent::SharedAgentSession,
    operations: crate::operations::OperationManager,
    downloads: crate::downloads::DownloadManager,
    state: Option<BrowserState>,
    spec: LaunchSpec,
    session_name: String,
    intercept: InterceptState,
    script_policy: ScriptPolicyState,
    network: Option<NetworkRecorder>,
    fetch_worker: Option<FetchWorker>,
    fetch_dropped: std::sync::Arc<std::sync::atomic::AtomicU64>,
    fetch_sessions: HashMap<String, RoutedSession>,
    recordings: crate::recordings::RecordingManager,
    live: crate::live::Live,
    patch_binary: Option<bool>,
    runner: Option<crate::script::RunnerHook>,
    chrome: ConnectedChrome,
    loss: Option<reconnect::Loss>,
    feeds_camera: bool,
    loaded_page: Option<Result<eoka::Page, ServerError>>,
    api_tokens: api::ApiTokens,
    sync_next_selected: Arc<AtomicBool>,
}

impl Engine {
    pub fn new(session_name: impl Into<String>, spec: LaunchSpec) -> Self {
        let script_policy = match &spec {
            LaunchSpec::Launch {
                no_js,
                js_allow,
                js_block,
                ..
            } => ScriptPolicyState::new(
                if *no_js {
                    ScriptMode::BlockAll
                } else {
                    ScriptMode::AllowAll
                },
                script_policy::domain_rules(js_allow),
                script_policy::domain_rules(js_block),
            ),
            LaunchSpec::Connect { .. } | LaunchSpec::Reuse => ScriptPolicyState::default(),
        };
        let chrome = ConnectedChrome::of(&spec);
        Self {
            spoken: None,
            agent: Default::default(),
            operations: Default::default(),
            downloads: Default::default(),
            state: None,
            spec,
            session_name: session_name.into(),
            intercept: InterceptState::new(),
            script_policy,
            network: None,
            fetch_worker: None,
            fetch_dropped: Default::default(),
            fetch_sessions: HashMap::new(),
            recordings: Default::default(),
            live: Default::default(),
            patch_binary: None,
            runner: None,
            chrome,
            loss: None,
            feeds_camera: false,
            loaded_page: None,
            api_tokens: Default::default(),
            sync_next_selected: Default::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }

    pub fn run_configs_with(&mut self, runner: crate::script::RunnerHook) {
        self.runner = Some(runner);
    }

    pub fn patch_binary(&mut self, patch: bool) {
        self.patch_binary = Some(patch);
    }

    pub fn launch_with(&mut self, spec: LaunchSpec) -> BoxFuture<'_, Result<(), ServerError>> {
        Box::pin(async move {
            self.chrome = ConnectedChrome::of(&spec);
            self.spec = spec;
            self.ensure_browser_with(FirstTab::Needed).await
        })
    }

    pub fn adopt(
        session_name: impl Into<String>,
        browser: std::sync::Arc<eoka::Browser>,
        tabs: crate::tabs::Tabs,
        operations: crate::operations::OperationManager,
        recordings: crate::recordings::RecordingManager,
        agent: crate::agent::SharedAgentSession,
    ) -> Self {
        let mut engine = Self::new(session_name, LaunchSpec::Reuse);
        engine.operations = operations;
        engine.recordings = recordings;
        engine.agent = agent;
        engine.state = Some(BrowserState::adopted(browser, tabs));
        engine
    }

    pub async fn handle_on(
        &mut self,
        tab_id: &str,
        request: Request,
        spoken: Option<&str>,
    ) -> Answer {
        self.select(tab_id, &request).await?;
        self.answer_as(spoken, request).await
    }

    async fn select(&mut self, tab_id: &str, request: &Request) -> Result<(), ServerError> {
        let mut switched = self.sync_next_selected.swap(false, Ordering::SeqCst);
        if let Some(state) = self.state.as_mut() {
            switched |= state.current_tab_id.as_deref() != Some(tab_id);
            state.current_tab_id = Some(tab_id.to_owned());
        }
        if switched && matches!(request, Request::DialogAccept(_) | Request::DialogDismiss) {
            self.sync_next_selected.store(true, Ordering::SeqCst);
            self.sync_blocked_target_features().await?;
        } else if switched {
            self.sync_current_target_features().await?;
        }
        Ok(())
    }

    pub fn handle_as<'a>(
        &'a mut self,
        spoken: Option<&'a str>,
        request: Request,
    ) -> BoxFuture<'a, Response> {
        Box::pin(async move { Response::answered(self.answer_as(spoken, request).await) })
    }

    pub fn answer_as<'a>(
        &'a mut self,
        spoken: Option<&'a str>,
        request: Request,
    ) -> BoxFuture<'a, Answer> {
        Box::pin(async move {
            self.spoken = spoken.map(str::to_owned);
            let response = self.handle(request).await;
            self.spoken = None;
            response
        })
    }

    pub async fn release(&mut self) {
        self.stop_session_services().await;
        self.state = None;
    }

    async fn stop_session_services(&mut self) {
        self.live.stop().await;
        self.downloads.stop().await;
        if let Some(recorder) = self.network.take() {
            recorder.stop(&[]).await;
        }
        self.disable_all_fetch_sessions().await;
    }

    pub fn live(&self) -> crate::live::Live {
        self.live.clone()
    }

    pub fn is_recording(&self) -> bool {
        self.recordings.is_active()
    }

    pub async fn pages_to_rest(&self) -> Vec<eoka::Page> {
        match &self.state {
            Some(state) if state.may_rest() && !self.is_watched().await => state.tabs.pages(),
            _ => Vec::new(),
        }
    }

    pub async fn is_watched(&self) -> bool {
        self.recordings.is_active()
            || self.operations.is_active()
            || self.downloads.is_active()
            || self.live.is_running()
            || self.feeds_camera
            || !self.intercept.is_empty()
            || self.is_network_recording().await
    }

    async fn forget_lost_browser(&mut self) -> bool {
        let lost = self
            .state
            .as_ref()
            .is_some_and(|state| !state.is_connected());
        if lost {
            eprintln!(
                "[eoka] Chrome exited or its connection dropped; the next open relaunches it"
            );
            let tab = self
                .state
                .as_ref()
                .and_then(|state| state.current_tab_id.clone());
            self.release().await;
            self.note_loss(tab);
        }
        lost
    }

    async fn ensure_browser(&mut self) -> Result<(), ServerError> {
        if self.state.is_none() && self.loss.is_some() && self.spec.is_live() {
            return Err(no_browser());
        }
        self.ensure_browser_with(FirstTab::Needed).await
    }

    async fn ensure_browser_with(&mut self, first_tab: FirstTab) -> Result<(), ServerError> {
        if self.state.is_some() {
            return Ok(());
        }
        let mut state = match &self.spec {
            LaunchSpec::Reuse => {
                return Err(ServerError::coded(
                    eoka_protocol::DetailCode::SessionUnavailable,
                    "Daemon creation requires explicit launch configuration",
                ))
            }
            LaunchSpec::Connect { ws_url } => BrowserState::connected(ws_url).await?,
            LaunchSpec::Launch {
                headless,
                from_profile,
                clone_state_from,
                no_stealth,
                proxy,
                persist,
                geo_align,
                sandbox,
                ..
            } => {
                let persist_dir = if *persist {
                    Some(eoka_protocol::launch_spec::profile_dir(&self.session_name))
                } else {
                    None
                };
                let mut s = BrowserState::launched(
                    state::LaunchFlags {
                        headless: *headless,
                        no_stealth: *no_stealth,
                        geo_align: *geo_align,
                        sandbox: *sandbox,
                        patch_binary: self.patch_binary,
                    },
                    from_profile.as_deref(),
                    proxy.clone(),
                    persist_dir.as_deref(),
                )
                .await?;

                if let Some(source) = clone_state_from {
                    let saved = persist::clone_state_from_source(source).await?;
                    let restored = s.hydrate(&saved).await?;
                    eprintln!("[eoka]{}", restored.notice(&saved.url));
                }
                s
            }
        };

        if state.is_live && state.current_tab_id.is_none() {
            let asked = tokio::time::Instant::now();
            if let Ok(tabs) = state.list_tabs().await {
                if let Some(t) = tabs.into_iter().find(|t| !t.url.starts_with("devtools://")) {
                    let patience = match first_tab {
                        FirstTab::Needed => std::time::Duration::MAX,
                        FirstTab::Replaced => crate::state::attach_patience(asked.elapsed()),
                    };
                    let attaching = state.attach_existing_tab(t.id.as_str());
                    let _ = tokio::time::timeout(patience, attaching).await;
                }
            }
        }

        if matches!(
            self.spec,
            LaunchSpec::Launch {
                auto_solve_cloudflare: true,
                ..
            }
        ) {
            state.tabs.watch_cloudflare(
                crate::cloudflare::DEFAULT_WATCH_INTERVAL,
                crate::cloudflare::DEFAULT_SOLVE_TIMEOUT,
            );
        }
        self.chrome.joined(&state.browser);
        self.state = Some(state);
        self.loss = None;
        self.feeds_camera = false;
        Ok(())
    }

    fn script_enabled_for(&self, url: &str) -> Option<bool> {
        self.script_policy.is_active().then(|| {
            let host = url::Url::parse(url)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned));
            self.script_policy.resolve(host.as_deref().unwrap_or(""))
        })
    }

    fn require_state(&self) -> Result<&BrowserState, ServerError> {
        self.state.as_ref().ok_or_else(no_browser)
    }

    fn require_state_mut(&mut self) -> Result<&mut BrowserState, ServerError> {
        self.state.as_mut().ok_or_else(no_browser)
    }

    fn require_tab(&self) -> Result<Arc<Tab>, ServerError> {
        self.require_state()?.current_tab().ok_or_else(no_tab)
    }

    pub fn hello(&self) -> SessionHello {
        let mode = match self.spec {
            LaunchSpec::Launch { headless: true, .. } => SessionMode::Headless,
            LaunchSpec::Launch {
                headless: false, ..
            } => SessionMode::Headed,
            LaunchSpec::Connect { .. } => SessionMode::Connect,
            LaunchSpec::Reuse => SessionMode::Reuse,
        };
        SessionHello {
            protocol: eoka_protocol::sidecar::PROTOCOL_VERSION,
            server_version: host_version().to_owned(),
            session: self.session_name.clone(),
            mode,
            configuration_fingerprint: self.spec.configuration_fingerprint(),
            setting_fingerprints: self.spec.setting_fingerprints(),
            command_limit_ms: None,
            activity: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn tabs(&self) -> crate::tabs::Tabs {
        self.state
            .as_ref()
            .map(|state| state.tabs.clone())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) async fn respond(&mut self, request: Request) -> Response {
        Response::answered(self.handle(request).await)
    }

    pub fn handle(&mut self, request: Request) -> BoxFuture<'_, Answer> {
        self.handle_for(closed_tab::Asker::Caller, request)
    }

    fn handle_for(&mut self, asker: closed_tab::Asker, request: Request) -> BoxFuture<'_, Answer> {
        Box::pin(async move {
            let cmd = request.cmd();
            let args = &request.args_json();
            let policy = blockers::policy(cmd, args);
            self.follow_moved_chrome();
            let just_lost = self.forget_lost_browser().await;
            if self.may_reconnect(just_lost) {
                self.reconnect(&request).await;
            }
            self.notice_closed_tab(&request).await;
            let guard = self.guard();
            let before = guard.page.clone();
            let needs_the_tab =
                policy != blockers::Policy::Free && !matches!(request, Request::Open(_));
            let answer = if needs_the_tab && self.tab_closed_itself() {
                Err(no_tab())
            } else if let Some(refusal) = guard.refuse(cmd, args, policy).await {
                Err(refusal)
            } else {
                let answer = Box::pin(self.handle_command(request, args)).await;
                if self.forget_lost_browser().await {
                    return match self.loss_detail() {
                        Some(loss) => lost_mid_answer(answer, loss),
                        None => answer,
                    };
                }
                let guard = if guard.page.as_ref().is_some_and(blockers::closed) {
                    guard
                } else {
                    self.guard()
                };
                guard.diagnose(cmd, args, policy, answer).await
            };
            let answer = self
                .tell_closed_tab(asker, cmd, args, policy, before.as_ref(), answer)
                .await;
            self.live.follow(self.current_page().as_ref());
            self.settle_loss();
            match self.loss_detail() {
                Some(loss) => answer.map_err(|error| reconnect::explain_lost_browser(error, loss)),
                None => answer,
            }
        })
    }

    async fn handle_command(&mut self, request: Request, args: &Value) -> Answer {
        if matches!(request, Request::SessionHello) {
            return Reply::json(self.hello());
        }
        crate::url_policy::ensure_args_allowed(args).map_err(|error| {
            ServerError::coded(eoka_protocol::DetailCode::FileUrlBlocked, error)
        })?;
        let cmd = request.cmd();
        crate::file_policy::ensure_request_allowed(cmd, args)?;
        match request {
            Request::AgentObserve(observe) => {
                self.handle_agent(agent::AgentCall::Observe(observe)).await
            }
            Request::AgentStep(step) => self.handle_agent(agent::AgentCall::Step(step)).await,
            Request::ActionCommand(envelope) => self.action_command(envelope).await,
            Request::OperationGet(_)
            | Request::OperationList(_)
            | Request::OperationWait(_)
            | Request::OperationCancel(_)
            | Request::ScriptSave(_)
            | Request::ScriptList(_)
            | Request::ScriptShow
            | Request::ScriptClear => self
                .operations
                .query(cmd, args)
                .await
                .unwrap_or_else(|| Err(unknown_command(cmd))),
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => self
                .downloads
                .query(&query)
                .await
                .unwrap_or_else(|| Err(unknown_command(cmd))),
            Request::ScriptRun(run) => self.script_run(run).await,
            Request::ApiList(args) => Reply::json(crate::api::library::list(args.url.as_deref())),
            Request::ApiCompile(args) => self.api_compile(args).await,
            Request::ApiCall(args) => self.api_call(args).await,
            Request::ApiExport(args) => Reply::json(eoka_protocol::ApiExport {
                text: crate::api::export(&args.name, args.format)
                    .map_err(|message| crate::script::refused("api_invalid", message))?,
            }),
            Request::LiveStart(args) => {
                let page = self.require_tab()?.page.clone();
                Reply::json(self.live.start(&page, args.control).await?)
            }
            Request::Handoff(args) => {
                let page = self.require_tab()?.page.clone();
                Reply::json(self.live.handoff(&page, &args).await?)
            }
            Request::HandoffWait(args) => Reply::json(self.live.wait(&args).await?),
            Request::LiveStop => Reply::json(self.live.stop().await),
            Request::ActionPerform(_) => self.handle_action(cmd, args).await,
            Request::ActionBatch(batch) => self.action_batch(batch).await,
            action if action.is_convenience_action() => self.handle_action(cmd, args).await,
            Request::DownloadStart(start) => {
                self.downloads
                    .restore(crate::downloads::History::Latest)
                    .await?;
                self.cmd_download_start(start).await
            }
            Request::CaptchaDatadome(datadome) => self.cmd_captcha_datadome(datadome).await,
            page_command => {
                if matches!(page_command, Request::Close | Request::TabClose(_)) {
                    self.operations.stop().await;
                }
                self.dispatch_guarded(page_command, args).await
            }
        }
    }

    async fn action_command(&mut self, envelope: ActionCommandArgs) -> Answer {
        let command = envelope.command.as_str();
        if !crate::operations::commands::is_action(command) && command != "download_start" {
            return Err(ServerError::coded(
                eoka_protocol::DetailCode::UnknownCommand,
                "Invalid convenience action",
            ));
        }
        let mut arguments = envelope.arguments;
        if !arguments.is_object() {
            arguments = serde_json::json!({});
        }
        arguments["operation_id"] = Value::String(envelope.operation_id);
        if command == "download_start" {
            let start = serde_json::from_value(arguments).map_err(|error| {
                crate::downloads::rejected(crate::downloads::failure(
                    "invalid_input",
                    error.to_string(),
                ))
            })?;
            return self.cmd_download_start(start).await;
        }
        self.handle_action(command, &arguments).await
    }

    async fn dispatch(&mut self, request: Request) -> Answer {
        match request {
            request @ (scope::scoped_request!()) => {
                if matches!(request, Request::Snapshot(_) | Request::Emulate(_)) {
                    self.ensure_browser().await?;
                }
                self.scope().dispatch(request).await
            }
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => self.downloads.answer(&query).await,
            Request::Open(args) => self.cmd_open(&args).await,
            Request::RecordingStart(args) => self.cmd_recording_start(args).await,
            Request::RecordingGet(args) => {
                self.cmd_recording_control(RecordingControl::Get, &args)
                    .await
            }
            Request::RecordingStop(args) => {
                self.cmd_recording_control(RecordingControl::Stop, &args)
                    .await
            }
            Request::RecordingCancel(args) => {
                self.cmd_recording_control(RecordingControl::Cancel, &args)
                    .await
            }
            Request::CaptchaInject(args) => self.cmd_captcha_inject(&args).await,
            Request::DialogAccept(args) => {
                self.cmd_dialog(blockers::DialogAnswer::Accept {
                    prompt_text: args.prompt_text.as_deref(),
                })
                .await
            }
            Request::DialogDismiss => self.cmd_dialog(blockers::DialogAnswer::Dismiss).await,
            Request::LoadState(args) => self.cmd_load_state(&args).await,
            Request::TabList => self.cmd_tab_list().await,
            Request::TabNew(args) => self.cmd_tab_new(&args).await,
            Request::TabSwitch(args) => self.cmd_tab_switch(&args).await,
            Request::TabClose(args) => self.cmd_tab_close(&args).await,
            Request::TabAttach(args) => self.cmd_tab_attach(&args).await,
            Request::CloneFrom(args) => self.cmd_clone_from(&args).await,
            Request::FakeCamera(args) => self.cmd_fake_camera(&args).await,
            Request::InterceptAdd(args) => self.cmd_intercept_add(&args).await,
            Request::InterceptList => self.cmd_intercept_list().await,
            Request::InterceptRemove(args) => self.cmd_intercept_remove(&args).await,
            Request::InterceptLog(args) => self.cmd_intercept_log(&args).await,
            Request::JsMode(args) => self.cmd_js_mode(&args).await,
            Request::JsAllow(args) => self.cmd_js_allow(&args).await,
            Request::JsBlock(args) => self.cmd_js_block(&args).await,
            Request::JsRemove(args) => self.cmd_js_remove(&args).await,
            Request::JsList => self.cmd_js_list().await,
            Request::NetworkRecordStart(args) => self.cmd_network_record_start(&args).await,
            Request::NetworkRecordStop => self.cmd_network_record_stop().await,
            Request::NetworkRecordStatus => self.cmd_network_record_status().await,
            Request::NetworkLog(args) => self.cmd_network_log(&args).await,
            Request::NetworkShow(args) => self.cmd_network_show(&args).await,
            Request::NetworkReplay(args) => {
                let fetch = self.network_replay_fetch(args).await?;
                Box::pin(self.dispatch(Request::Fetch(fetch))).await
            }
            Request::NetworkExport(args) => self.cmd_network_export(&args).await,
            Request::NetworkWait(args) => self.cmd_network_wait(&args).await,
            Request::NetworkClear => self.cmd_network_clear().await,
            Request::Close => self.cmd_close().await,
            before_the_page @ (Request::SessionHello
            | Request::AgentObserve(_)
            | Request::AgentStep(_)
            | Request::ActionCommand(_)
            | Request::ActionPerform(_)
            | Request::OperationGet(_)
            | Request::OperationList(_)
            | Request::OperationWait(_)
            | Request::OperationCancel(_)
            | Request::ScriptSave(_)
            | Request::ScriptRun(_)
            | Request::ApiList(_)
            | Request::ApiCompile(_)
            | Request::ApiCall(_)
            | Request::ApiExport(_)
            | Request::LiveStart(_)
            | Request::LiveStop
            | Request::Handoff(_)
            | Request::HandoffWait(_)
            | Request::ScriptList(_)
            | Request::ScriptShow
            | Request::ScriptClear
            | Request::Click(_)
            | Request::DblClick(_)
            | Request::Fill(_)
            | Request::Select(_)
            | Request::Hover(_)
            | Request::Key(_)
            | Request::ActionBatch(_)
            | Request::Back(_)
            | Request::Forward(_)
            | Request::HistoryGo(_)
            | Request::Reload
            | Request::DownloadStart(_)
            | Request::CaptchaDatadome(_)
            | Request::Shutdown) => Err(unknown_command(before_the_page.cmd())),
        }
    }
}

fn unknown_command(cmd: &str) -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::UnknownCommand,
        format!("Unknown command: {cmd}"),
    )
}

fn lost_mid_command(mut error: ServerError, loss: eoka_protocol::ErrorDetail) -> ServerError {
    let detail = lost_detail(error.detail(), loss);
    replace_detail(&mut error, detail);
    error
}

pub(crate) fn replace_detail(error: &mut ServerError, detail: eoka_protocol::ErrorDetail) {
    if error
        .data
        .as_ref()
        .is_none_or(|data| data.receipt.is_none())
    {
        error.code = eoka_protocol::sidecar::ErrorCode::for_detail(&detail.code);
    }
    error.message.clone_from(&detail.message);
    error.data.get_or_insert_with(Default::default).detail = Some(detail);
}

fn lost_detail(
    cause: eoka_protocol::ErrorDetail,
    mut loss: eoka_protocol::ErrorDetail,
) -> eoka_protocol::ErrorDetail {
    let _ = write!(loss.message, " The command failed with: {}", cause.message);
    loss.context = cause.context;
    loss
}

fn lost_mid_answer(answer: Answer, loss: eoka_protocol::ErrorDetail) -> Answer {
    match answer {
        Err(error) => Err(lost_mid_command(error, loss)),
        Ok(Reply::Action(mut record)) => {
            if let Some(cause) = record.error.take() {
                let detail = lost_detail(cause, loss);
                record.error_code = Some(detail.code.clone());
                record.error = Some(detail);
            }
            Ok(Reply::Action(record))
        }
        Ok(Reply::Agent(mut result)) => {
            result.operation_error = result.operation_error.map(|cause| lost_detail(cause, loss));
            Ok(Reply::Agent(result))
        }
        answer => answer,
    }
}

fn no_browser() -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::NoBrowserOpen,
        "No browser open. Use 'open' first.",
    )
}

pub(crate) fn no_tab() -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::NoActiveTab,
        "No tab open. Use 'open' first.",
    )
}

async fn eval_json_or_string(page: &eoka::Page, js: &str) -> Result<Value, ServerError> {
    let result: String = page.eval(js).no_await().await?;
    Ok(serde_json::from_str(&result).unwrap_or(Value::String(result)))
}
async fn tab_summary(tab: &Tab) -> Result<(String, String), ServerError> {
    let url = tab.page.url().await?;
    let title = title_nonblocking(&tab.page).await;
    Ok((url, title))
}
