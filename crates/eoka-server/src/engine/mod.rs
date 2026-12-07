mod agent;
pub mod blockers;
mod captcha;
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
mod operations;
pub mod page_ops;
mod persist;
pub mod profile;
mod proxy_forward;
mod scope;
mod script;
mod script_policy;
mod state;
mod storage;
mod tabs;
mod target;
mod wasm;

use fetch_worker::*;
pub use scope::{Begun, PageScope, Prepared};
use storage::*;

use eoka_protocol::{
    ActionCommandArgs, CaptchaInjectArgs, ClearFlagArgs, CloneFromArgs, ConsoleArgs,
    DeleteCookieArgs, EmulateArgs, FakeCameraArgs, FetchArgs, HeadersArgs, IdArgs,
    InterceptAddArgs, LoadStateArgs, NetworkExportArgs, NetworkLogArgs, NetworkRecordStartArgs,
    NetworkShowArgs, NetworkWaitArgs, ObserveArgs, OpenArgs, PathArgs, PathStringArgs,
    RecordingIdArgs, RecordingStartArgs, ScreenshotArgs, SetCookieArgs, SetStorageArgs,
    SnapshotArgs, StorageArgs, TabIdArgs, TabNewArgs, TargetArgs, TextArgs,
};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;

use crate::recordings::RecordingControl;
use crate::{annotate, observe, snapshot};
use ::eoka_solvers::{build_captcha_inject_js, parse_captcha_inject_kind};
use base64::Engine as _;
use eoka::cdp::{CommandDispatch, RequestPause, Session as CdpSession};
use serde_json::{json, Value};

use crate::tabs::Tab;
use eoka_protocol::launch_spec::LaunchSpec;
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Request, Response, SessionHello, SessionMode};
use intercept::{InterceptLogEntry, InterceptState, SharedIntercept};
use network::{NetworkConfig, NetworkRecorder};
use persist::{capture_state, ensure_console_capture, restore_cookies, restore_state, SavedState};
use script_policy::{ScriptPolicyMode, ScriptPolicyState};
use state::BrowserState;
use std::sync::Arc;
use target::{add_init_script, click_once, json_str, title_nonblocking, wait_for_stable};

#[doc(hidden)]
pub mod test_support {
    pub use super::intercept_files::FILE_SLOT;
}

fn recording_response(result: Result<Value, ServerError>) -> Result<Response, EngineError> {
    Ok(match result {
        Ok(record) => Response::ok(record),
        Err(error) => error_response(error),
    })
}

fn typed(value: impl serde::Serialize) -> Response {
    match serde_json::to_value(value) {
        Ok(value) => Response::ok(value),
        Err(error) => Response::coded(eoka_protocol::DetailCode::Serialization, error.to_string()),
    }
}

#[derive(Debug)]
pub struct EngineError(ServerError);

impl EngineError {
    pub(crate) fn coded(code: eoka_protocol::DetailCode, message: impl Into<String>) -> Self {
        Self(ServerError::coded(code, message))
    }

    fn into_response(self) -> Response {
        error_response(self.0)
    }
}

pub(crate) trait Coded<T> {
    fn coded(self, code: eoka_protocol::DetailCode) -> Result<T, EngineError>;
}

impl<T, E: std::fmt::Display> Coded<T> for Result<T, E> {
    fn coded(self, code: eoka_protocol::DetailCode) -> Result<T, EngineError> {
        self.map_err(|error| EngineError::coded(code, error.to_string()))
    }
}

pub(crate) fn error_response(error: ServerError) -> Response {
    Response::server_error(error)
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<eoka::Error> for EngineError {
    fn from(error: eoka::Error) -> Self {
        Self(error.into())
    }
}

impl From<ServerError> for EngineError {
    fn from(error: ServerError) -> Self {
        Self(error)
    }
}

impl From<anyhow::Error> for EngineError {
    fn from(error: anyhow::Error) -> Self {
        let error = match error.downcast::<eoka::Error>() {
            Ok(error) => return error.into(),
            Err(error) => error,
        };
        match error.downcast::<ServerError>() {
            Ok(error) => error.into(),
            Err(error) => Self::coded(eoka_protocol::DetailCode::EokaError, format!("{error:#}")),
        }
    }
}

impl From<serde_json::Error> for EngineError {
    fn from(error: serde_json::Error) -> Self {
        Self::coded(eoka_protocol::DetailCode::Serialization, error.to_string())
    }
}

impl From<std::io::Error> for EngineError {
    fn from(error: std::io::Error) -> Self {
        Self::coded(eoka_protocol::DetailCode::Io, error.to_string())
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
    fetch_sessions: HashMap<String, CdpSession>,
    recordings: crate::recordings::RecordingManager,
    patch_binary: Option<bool>,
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
                    ScriptPolicyMode::BlockAll
                } else {
                    ScriptPolicyMode::AllowAll
                },
                js_allow.clone(),
                js_block.clone(),
            ),
            LaunchSpec::Connect { .. } | LaunchSpec::Reuse => ScriptPolicyState::default(),
        };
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
            patch_binary: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }

    pub fn patch_binary(&mut self, patch: bool) {
        self.patch_binary = Some(patch);
    }

    pub async fn launch_with(&mut self, spec: LaunchSpec) -> Result<(), ServerError> {
        self.spec = spec;
        self.ensure_browser().await.map_err(|error| error.0)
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
    ) -> Response {
        if let Err(error) = self.select(tab_id).await {
            return error.into_response();
        }
        self.handle_as(spoken, request).await
    }

    async fn select(&mut self, tab_id: &str) -> Result<(), EngineError> {
        let mut switched = false;
        if let Some(state) = self.state.as_mut() {
            switched = state.current_tab_id.as_deref() != Some(tab_id);
            state.current_tab_id = Some(tab_id.to_owned());
        }
        if switched {
            self.sync_current_target_features().await?;
        }
        Ok(())
    }

    pub async fn handle_as(&mut self, spoken: Option<&str>, request: Request) -> Response {
        if let Some(tab) = self
            .state
            .as_ref()
            .and_then(state::BrowserState::current_tab)
        {
            tab.invalidate();
        }
        self.spoken = spoken.map(str::to_owned);
        let response = self.handle(request).await;
        self.spoken = None;
        response
    }

    pub async fn release(&mut self) {
        self.stop_session_services().await;
        self.state = None;
    }

    async fn stop_session_services(&mut self) {
        self.downloads.stop().await;
        if let Some(recorder) = self.network.take() {
            let _ = recorder.stop().await;
        }
        self.disable_all_fetch_sessions().await;
    }

    pub fn is_recording(&self) -> bool {
        self.recordings.is_active()
    }

    async fn ensure_browser(&mut self) -> Result<(), EngineError> {
        if self.state.is_some() {
            return Ok(());
        }
        let mut state = match &self.spec {
            LaunchSpec::Reuse => {
                return Err(EngineError::coded(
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
                    let url = saved.url.clone();
                    let tab = if url.is_empty() {
                        s.ensure_blank_tab().await?
                    } else {
                        s.ensure_tab(&url).await?
                    };
                    let _ = wait_for_stable(&tab.page).await;
                    let restored =
                        restore_state_and_maybe_reload(&tab, &saved, state_url_can_reload(&url))
                            .await?;
                    eprintln!("[eoka]{}", restored.notice(&saved.url));
                }
                s
            }
        };

        if state.is_live && state.current_tab_id.is_none() {
            if let Ok(tabs) = state.browser.tabs().await {
                if let Some(t) = tabs.into_iter().find(|t| !t.url.starts_with("devtools://")) {
                    let _ = state.attach_existing_tab(&t.id).await;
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
        self.state = Some(state);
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

    fn require_state(&self) -> Result<&BrowserState, EngineError> {
        self.state.as_ref().ok_or_else(no_browser)
    }

    fn require_state_mut(&mut self) -> Result<&mut BrowserState, EngineError> {
        self.state.as_mut().ok_or_else(no_browser)
    }

    fn require_tab(&self) -> Result<Arc<Tab>, EngineError> {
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
            command_limit_ms: None,
            activity: None,
        }
    }

    pub async fn handle(&mut self, request: Request) -> Response {
        let cmd = request.cmd();
        let args = &request.args_json();
        let policy = blockers::policy(cmd, args);
        if let Some(refusal) = self.guard().refuse(cmd, args, policy).await {
            refusal
        } else {
            let mut response = Box::pin(self.handle_command(request, args)).await;
            self.guard()
                .diagnose(cmd, args, policy, &mut response)
                .await;
            response
        }
    }

    async fn handle_command(&mut self, request: Request, args: &Value) -> Response {
        if matches!(request, Request::SessionHello) {
            return typed(self.hello());
        }
        if let Err(error) = crate::url_policy::ensure_args_allowed(args) {
            return Response::coded(eoka_protocol::DetailCode::FileUrlBlocked, error);
        }
        let cmd = request.cmd();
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
            | Request::ScriptShow
            | Request::ScriptClear => match self.operations.query(cmd, args).await {
                Some(response) => response,
                None => Response::coded(
                    eoka_protocol::DetailCode::UnknownCommand,
                    format!("Unknown command: {cmd}"),
                ),
            },
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => match self.downloads.query(&query).await {
                Some(response) => response,
                None => Response::coded(
                    eoka_protocol::DetailCode::UnknownCommand,
                    format!("Unknown command: {cmd}"),
                ),
            },
            Request::ScriptRun(run) => self.script_run(run).await,
            Request::ActionPerform(_) => self.handle_action(cmd, args).await,
            Request::ActionBatch(batch) => self.action_batch(batch).await,
            action if action.is_convenience_action() => self.handle_action(cmd, args).await,
            Request::DownloadStart(start) => {
                if let Err(error) = self.downloads.restore().await {
                    return Response::err_detail(error);
                }
                self.cmd_download_start(start).await
            }
            Request::CaptchaDatadome(datadome) => self.cmd_captcha_datadome(datadome).await,
            page_command => self.page_command(page_command, args).await,
        }
    }

    async fn action_command(&mut self, envelope: ActionCommandArgs) -> Response {
        let command = envelope.command.as_str();
        if (!crate::operations::commands::is_action(command) && command != "download_start")
            || command == "action_perform"
        {
            return Response::coded(
                eoka_protocol::DetailCode::UnknownCommand,
                "Invalid convenience action",
            );
        }
        let mut arguments = envelope.arguments;
        if !arguments.is_object() {
            arguments = serde_json::json!({});
        }
        arguments["operation_id"] = Value::String(envelope.operation_id);
        if command == "download_start" {
            return match serde_json::from_value(arguments) {
                Ok(start) => self.cmd_download_start(start).await,
                Err(error) => crate::downloads::rejected(crate::downloads::failure(
                    "invalid_input",
                    error.to_string(),
                )),
            };
        }
        self.handle_action(command, &arguments).await
    }

    async fn page_command(&mut self, request: Request, args: &Value) -> Response {
        if matches!(request, Request::Close | Request::TabClose(_)) {
            self.operations.stop().await;
        }
        match self.dispatch_guarded(request, args).await {
            Ok(resp) => resp,
            Err(e) => e.into_response(),
        }
    }

    async fn dispatch(&mut self, request: Request) -> Result<Response, EngineError> {
        match request {
            request @ (page_ops::page_request!()) => self.on_current_page(request).await,
            request @ (scope::scoped_request!()) => {
                if matches!(request, Request::Snapshot(_) | Request::Emulate(_)) {
                    self.ensure_browser().await?;
                }
                self.scope().dispatch(request).await
            }
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => Ok(self.downloads.answer(&query).await),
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
            Request::Eval(args) => self.script("eval", eval::Script::Eval(args)).await,
            Request::Exec(args) => self.script("exec", eval::Script::Exec(args)).await,
            Request::CaptchaInject(args) => self.cmd_captcha_inject(&args).await,
            Request::DialogAccept(args) => {
                self.cmd_dialog(blockers::DialogAnswer::Accept {
                    prompt_text: args.prompt_text.as_deref(),
                })
                .await
            }
            Request::DialogDismiss => self.cmd_dialog(blockers::DialogAnswer::Dismiss).await,
            Request::Fetch(args) => self.cmd_fetch(args).await,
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
            | Request::Shutdown) => Err(EngineError::coded(
                eoka_protocol::DetailCode::UnknownCommand,
                format!("Unknown command: {}", before_the_page.cmd()),
            )),
        }
    }

    async fn on_current_page(&mut self, request: Request) -> Result<Response, EngineError> {
        let page = self.require_tab()?.page.clone();
        Ok(page_ops::execute(&page, request).await?)
    }
}

fn no_browser() -> EngineError {
    EngineError::coded(
        eoka_protocol::DetailCode::NoBrowserOpen,
        "No browser open. Use 'open' first.",
    )
}

fn no_tab() -> EngineError {
    EngineError::coded(
        eoka_protocol::DetailCode::NoActiveTab,
        "No tab open. Use 'open' first.",
    )
}

async fn eval_json_or_string(page: &eoka::Page, js: &str) -> Result<Value, EngineError> {
    let result: String = page.eval(js).no_await().await?;
    Ok(serde_json::from_str(&result).unwrap_or(Value::String(result)))
}
async fn tab_summary(tab: &Tab) -> Result<(String, String), EngineError> {
    let url = tab.page.url().await?;
    let title = title_nonblocking(&tab.page).await;
    Ok((url, title))
}
