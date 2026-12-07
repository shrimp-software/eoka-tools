use super::*;
use crate::operations::commands;
use blockers::Guard;

macro_rules! scoped_request {
    () => {
        Request::Snapshot(_)
            | Request::Observe(_)
            | Request::Screenshot(_)
            | Request::Emulate(_)
            | Request::Find(_)
            | Request::Scroll(_)
            | Request::FrameEval(_)
            | Request::CaptchaDetect
            | Request::Cookies
            | Request::SetCookie(_)
            | Request::DeleteCookie(_)
            | Request::ClearCookies
            | Request::Storage(_)
            | Request::SetStorage(_)
            | Request::DumpStorage
            | Request::SaveState(_)
            | Request::Headers(_)
            | Request::Console(_)
            | Request::Errors(_)
            | Request::SpaInfo
            | Request::SpaNavigate(_)
            | Request::WasmInfo
            | Request::WasmRead(_)
            | Request::WasmWrite(_)
            | Request::WasmFind(_)
    };
}
pub(super) use scoped_request;

const FAILURE_REPORT_GRACE_MS: u64 = 2_000;

pub struct PageScope {
    tab: Option<Arc<Tab>>,
    viewport_only: bool,
    pub(super) agent: crate::agent::SharedAgentSession,
    pub(super) operations: crate::operations::OperationManager,
    session: String,
    spoken: Option<String>,
}

pub struct OpenPlan {
    args: OpenArgs,
    pub(super) url: String,
    saved: Option<SavedState>,
    seed: Option<String>,
    pub(super) script_enabled: Option<bool>,
}

impl OpenPlan {
    pub(super) fn new(args: &OpenArgs) -> Result<Self, EngineError> {
        let saved = args
            .load_state
            .as_deref()
            .map(read_saved_state_file)
            .transpose()?;
        let url = resolve_open_url_for_state(&args.url, saved.as_ref())?;
        let seed = saved
            .as_ref()
            .filter(|saved| state_should_prime_open(saved, &url))
            .and_then(build_storage_seed_js);
        Ok(Self {
            args: args.clone(),
            url,
            saved,
            seed,
            script_enabled: None,
        })
    }
}

pub enum Prepared {
    Nothing,
    Action(Result<Option<bool>, EngineError>),
    Open(Result<Box<OpenPlan>, EngineError>),
}

pub enum Begun {
    Answered(Response),
    Scoped(Box<PageScope>, Request, Prepared),
    NetworkWait(Guard, Option<NetworkRecorder>, NetworkWaitArgs),
    Downloads(Guard, crate::downloads::DownloadManager, Request),
    Detached(Guard, Request, Detached),
}

pub struct Detached(Work);

enum Work {
    LoadState(Arc<Tab>, Box<super::storage::LoadStatePlan>),
    #[cfg(feature = "datadome")]
    Datadome(Box<super::captcha::DatadomeRun>),
}

impl Detached {
    async fn run(self) -> Response {
        match self.0 {
            Work::LoadState(tab, plan) => plan
                .run(tab)
                .await
                .unwrap_or_else(EngineError::into_response),
            #[cfg(feature = "datadome")]
            Work::Datadome(run) => run.run().await,
        }
    }
}

impl Begun {
    pub async fn finish(self) -> Response {
        match self {
            Begun::Answered(response) => response,
            Begun::Scoped(scope, request, prepared) => scope.handle(request, prepared).await,
            Begun::NetworkWait(guard, recorder, args) => {
                let request = Request::NetworkWait(args.clone());
                guarded(&guard, &request, async {
                    guard
                        .run(
                            "network_wait",
                            &request.args_json(),
                            network_ops::wait(recorder.as_ref(), &args),
                        )
                        .await
                        .unwrap_or_else(EngineError::into_response)
                })
                .await
            }
            Begun::Downloads(guard, downloads, request) => {
                guarded(&guard, &request, async {
                    match downloads.query(&request).await {
                        Some(response) => response,
                        None => Response::coded(
                            eoka_protocol::DetailCode::UnknownCommand,
                            format!("Unknown command: {}", request.cmd()),
                        ),
                    }
                })
                .await
            }
            Begun::Detached(guard, request, work) => guarded(&guard, &request, work.run()).await,
        }
    }
}

async fn guarded(
    guard: &Guard,
    request: &Request,
    work: impl std::future::Future<Output = Response>,
) -> Response {
    let command = request.cmd();
    let args = &request.args_json();
    let policy = blockers::policy(command, args);
    if let Some(refusal) = guard.refuse(command, args, policy).await {
        return refusal;
    }
    let mut response = work.await;
    guard.diagnose(command, args, policy, &mut response).await;
    response
}

impl Engine {
    pub(super) fn scope_of(&self, tab: Option<Arc<Tab>>) -> PageScope {
        PageScope {
            tab,
            viewport_only: self
                .state
                .as_ref()
                .is_none_or(|state| state.config.viewport_only),
            agent: self.agent.clone(),
            operations: self.operations.clone(),
            session: self.session_name.clone(),
            spoken: self.spoken.clone(),
        }
    }

    pub(super) fn scope(&self) -> PageScope {
        self.scope_of(self.require_tab().ok())
    }

    pub(super) async fn reload_script(
        &mut self,
        cmd: &str,
        args: &Value,
    ) -> Result<Option<bool>, EngineError> {
        let reloads = cmd == "reload" || args["action"]["kind"] == "reload";
        if !reloads || !self.script_policy.is_active() {
            return Ok(None);
        }
        let page = self.require_tab()?.page.clone();
        let url = page.url().await?;
        Ok(self.open_script(&url))
    }

    pub async fn begin_on(
        &mut self,
        tab_id: &str,
        request: Request,
        spoken: Option<&str>,
    ) -> Begun {
        if !matches!(
            request,
            Request::Open(_)
                | Request::NetworkWait(_)
                | Request::DownloadList
                | Request::DownloadGet(_)
                | Request::DownloadWait(_)
                | Request::DownloadCancel(_)
                | Request::LoadState(_)
                | Request::CaptchaDatadome(_)
        ) && !request.is_convenience_action()
        {
            return Begun::Answered(self.handle_on(tab_id, request, spoken).await);
        }
        if let Err(error) = self.select(tab_id).await {
            return Begun::Answered(error.into_response());
        }
        self.spoken = spoken.map(str::to_owned);
        let begun = match request {
            Request::NetworkWait(args) => {
                Begun::NetworkWait(self.guard(), self.network.clone(), args)
            }
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => {
                Begun::Downloads(self.guard(), self.downloads.clone(), query)
            }
            Request::LoadState(args) => match self.detach_load_state(&args) {
                Ok(work) => Begun::Detached(self.guard(), Request::LoadState(args), work),
                Err(error) => Begun::Answered(error.into_response()),
            },
            Request::CaptchaDatadome(args) => self.detach_datadome(args),
            Request::Open(args) => {
                let plan = OpenPlan::new(&args).map(|mut plan| {
                    plan.script_enabled = self.open_script(&plan.url);
                    Box::new(plan)
                });
                Begun::Scoped(
                    Box::new(self.scope()),
                    Request::Open(args),
                    Prepared::Open(plan),
                )
            }
            action => {
                let script = self.reload_script(action.cmd(), &action.args_json()).await;
                Begun::Scoped(Box::new(self.scope()), action, Prepared::Action(script))
            }
        };
        self.spoken = None;
        begun
    }
}

impl Engine {
    fn detach_load_state(&self, args: &LoadStateArgs) -> Result<Detached, EngineError> {
        crate::url_policy::ensure_args_allowed(&serde_json::to_value(args).unwrap_or_default())
            .map_err(|error| {
                EngineError::coded(eoka_protocol::DetailCode::FileUrlBlocked, error)
            })?;
        let plan = super::storage::LoadStatePlan::new(args)?;
        Ok(Detached(Work::LoadState(
            self.require_tab()?,
            Box::new(plan),
        )))
    }

    #[cfg(feature = "datadome")]
    fn detach_datadome(&self, args: eoka_protocol::CaptchaDatadomeArgs) -> Begun {
        let request = Request::CaptchaDatadome(args.clone());
        match self.prepare_datadome(args) {
            Ok(run) => Begun::Detached(
                self.guard(),
                request,
                Detached(Work::Datadome(Box::new(run))),
            ),
            Err(refusal) => Begun::Answered(*refusal),
        }
    }

    #[cfg(not(feature = "datadome"))]
    #[expect(clippy::unused_self, reason = "same signature as the datadome build")]
    fn detach_datadome(&self, _args: eoka_protocol::CaptchaDatadomeArgs) -> Begun {
        Begun::Answered(crate::features::unavailable("datadome"))
    }
}

impl PageScope {
    pub fn on_tab(
        tab: Arc<Tab>,
        agent: crate::agent::SharedAgentSession,
        operations: crate::operations::OperationManager,
        session: &str,
        spoken: Option<&str>,
    ) -> Self {
        Self {
            tab: Some(tab),
            viewport_only: crate::ObserveConfig::default().viewport_only,
            agent,
            operations,
            session: session.to_owned(),
            spoken: spoken.map(str::to_owned),
        }
    }

    pub fn serves(request: &Request) -> bool {
        matches!(request, scoped_request!())
    }

    pub(super) fn require_tab(&self) -> Result<Arc<Tab>, EngineError> {
        self.tab.clone().ok_or_else(super::no_tab)
    }

    pub(super) fn tab_with_config(&self) -> Result<(Arc<Tab>, bool), EngineError> {
        Ok((self.require_tab()?, self.viewport_only))
    }

    fn guard(&self) -> Guard {
        Guard {
            operations: self.operations.clone(),
            page: self.tab.as_ref().map(|tab| tab.page.clone()),
            session: self.session.clone(),
            spoken: self.spoken.clone(),
            live: false,
        }
    }

    pub async fn handle(&self, request: Request, prepared: Prepared) -> Response {
        if let Some(tab) = &self.tab {
            tab.invalidate();
        }
        let cmd = request.cmd();
        let args = &request.args_json();
        let policy = blockers::policy(cmd, args);
        let guard = self.guard();
        if let Some(refusal) = guard.refuse(cmd, args, policy).await {
            return refusal;
        }
        let mut response = match crate::url_policy::ensure_args_allowed(args) {
            Err(error) => Response::coded(eoka_protocol::DetailCode::FileUrlBlocked, error),
            Ok(()) => match prepared {
                Prepared::Action(script) => Box::pin(self.perform(cmd, args, script)).await,
                Prepared::Open(plan) => {
                    let opened = async { self.open(*plan?).await };
                    match Box::pin(opened).await {
                        Ok(record) => Response::action_result(record),
                        Err(error) => error.into_response(),
                    }
                }
                Prepared::Nothing => guard
                    .run(cmd, args, Box::pin(self.dispatch(request)))
                    .await
                    .unwrap_or_else(EngineError::into_response),
            },
        };
        guard.diagnose(cmd, args, policy, &mut response).await;
        response
    }

    pub(super) async fn dispatch(&self, request: Request) -> Result<Response, EngineError> {
        match request {
            Request::Snapshot(args) => self.cmd_snapshot(&args).await,
            Request::Observe(args) => self.cmd_observe(&args).await,
            Request::Screenshot(args) => self.cmd_screenshot(args).await,
            Request::Emulate(args) => self.cmd_emulate(&args).await,
            Request::Find(args) => self.cmd_find(&args).await,
            Request::Scroll(args) => self.cmd_scroll(&args).await,
            Request::FrameEval(args) => {
                self.guard()
                    .script("frame_eval", self.cmd_frame_eval(&args))
                    .await
            }
            Request::CaptchaDetect => self.cmd_captcha_detect().await,
            Request::Cookies => self.cmd_cookies().await,
            Request::SetCookie(args) => self.cmd_set_cookie(&args).await,
            Request::DeleteCookie(args) => self.cmd_delete_cookie(&args).await,
            Request::ClearCookies => self.cmd_clear_cookies().await,
            Request::Storage(args) => self.cmd_storage(&args).await,
            Request::SetStorage(args) => self.cmd_set_storage(&args).await,
            Request::DumpStorage => self.cmd_dump_storage().await,
            Request::SaveState(args) => self.cmd_save_state(&args).await,
            Request::Headers(args) => self.cmd_headers(&args).await,
            Request::Console(args) => self.cmd_console(&args).await,
            Request::Errors(args) => self.cmd_errors(&args).await,
            Request::SpaInfo => self.cmd_spa_info().await,
            Request::SpaNavigate(args) => self.cmd_spa_navigate(&args).await,
            Request::WasmInfo => self.cmd_wasm_info().await,
            Request::WasmRead(args) => self.cmd_wasm_read(&args).await,
            Request::WasmWrite(args) => self.cmd_wasm_write(&args).await,
            Request::WasmFind(args) => self.cmd_wasm_find(&args).await,
            other => Err(EngineError::coded(
                eoka_protocol::DetailCode::UnknownCommand,
                format!("Unknown command: {}", other.cmd()),
            )),
        }
    }

    pub(super) async fn perform(
        &self,
        cmd: &str,
        args: &Value,
        script: Result<Option<bool>, EngineError>,
    ) -> Response {
        let args = &with_operation_id(args);
        let operation_id = || args["operation_id"].as_str().map(str::to_owned);
        let intercept = match nav_intercept(cmd, args) {
            Ok(intercept) => intercept,
            Err(error) => return commands::failure(error, operation_id()),
        };
        let result: anyhow::Result<_> = async {
            let tab = self
                .require_tab()
                .map_err(|error| anyhow::Error::new(error.0))?;
            let page = &tab.page;
            if let Some(enabled) = script.map_err(|error| anyhow::Error::new(error.0))? {
                page.set_javascript_enabled(enabled).await?;
            }
            if let Some(allow) = intercept {
                let id = args["operation_id"].as_str().unwrap_or_default();
                if self.operations.get(id).await.is_err() {
                    page.eval(&nav_intercept_script(allow))
                        .no_await()
                        .discard()
                        .await?;
                }
            }
            let budget = commands::options(args)?
                .timeout_ms
                .min(60_000)
                .saturating_add(FAILURE_REPORT_GRACE_MS);
            let record = self
                .agent
                .command(&self.operations, page, cmd, args.clone())
                .await?;
            if matches!(record.state, eoka_protocol::OperationState::Running) {
                blockers::wait_unless_dialog(&self.operations, page, &record.id, budget)
                    .await
                    .map_err(commands::uncertain)
            } else {
                Ok(record)
            }
        }
        .await;
        match result {
            Ok(record) => Response::action_result(record),
            Err(error) => commands::failure(error, operation_id()),
        }
    }

    pub(super) async fn open(
        &self,
        plan: OpenPlan,
    ) -> Result<eoka_protocol::OperationRecord, EngineError> {
        let OpenPlan {
            args,
            url,
            saved,
            seed,
            script_enabled,
        } = plan;
        let headers: Option<HashMap<String, String>> = args
            .headers
            .as_ref()
            .filter(|v| !v.is_null())
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        let operation_id = args
            .operation
            .operation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let options =
            crate::operations::commands::options(&serde_json::to_value(&args.operation)?)?;
        let budget = options.timeout_ms;
        let tab = self.require_tab()?;
        blockers::watch(&tab.page);
        if let Some(saved) = saved.as_ref() {
            restore_cookies(&tab.page, saved).await?;
        }
        if let Some(ua) = args.user_agent.as_deref() {
            tab.page.set_user_agent(ua).await?;
        }
        if args.bypass_csp {
            tab.page.set_bypass_csp(true).await?;
        }
        if let Some(ref h) = headers {
            tab.page.set_extra_headers(h.clone()).await?;
        }
        if let Some(js) = args.inject_js.as_deref() {
            let source = if std::path::Path::new(js)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("js"))
            {
                std::fs::read_to_string(js).map_err(|e| {
                    EngineError::coded(
                        eoka_protocol::DetailCode::InvalidInput,
                        format!("inject_js read error: {e}"),
                    )
                })?
            } else {
                js.to_string()
            };
            add_init_script(&tab.page, &source).await?;
        }
        let state_script_id = if let Some(source) = seed.as_deref() {
            let response = add_init_script(&tab.page, source).await?;
            response
                .get("identifier")
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            None
        };
        if let Some(enabled) = script_enabled {
            tab.page.set_javascript_enabled(enabled).await?;
        }
        tab.invalidate();
        let record = self
            .operations
            .submit_with(
                tab.page.clone(),
                operation_id.clone(),
                eoka::Action::Navigate {
                    url,
                    referrer: None,
                },
                options,
                crate::operations::Execution {
                    origin: Some(crate::script::Origin::new("open")),
                    ..Default::default()
                },
            )
            .await?;
        let nav_result = if matches!(record.state, eoka_protocol::OperationState::Running) {
            blockers::wait_unless_dialog(&self.operations, &tab.page, &operation_id, budget).await
        } else {
            Ok(record)
        };
        if let Some(identifier) = state_script_id {
            let _ = tab
                .page
                .session()
                .send::<_, Value>(
                    "Page.removeScriptToEvaluateOnNewDocument",
                    &json!({ "identifier": identifier }),
                )
                .await;
        }
        if headers.is_some() {
            let _ = tab.page.clear_extra_headers().await;
        }
        Ok(nav_result?)
    }
}

pub(super) fn with_operation_id(args: &Value) -> Value {
    let mut args = args.clone();
    if !args.is_object() {
        args = json!({});
    }
    if args["operation_id"].is_null() {
        args["operation_id"] = Value::String(uuid::Uuid::new_v4().to_string());
    }
    args
}

pub(super) fn nav_intercept(cmd: &str, args: &Value) -> anyhow::Result<Option<bool>> {
    if cmd != "click" || args["intercept_nav"].is_null() {
        return Ok(None);
    }
    if args["expect"].is_null() {
        anyhow::bail!("intercept_nav requires expect to verify the click outcome");
    }
    let mode: eoka_protocol::NavIntercept = serde_json::from_value(args["intercept_nav"].clone())?;
    Ok(Some(mode == eoka_protocol::NavIntercept::Allow))
}

fn nav_intercept_script(allow: bool) -> String {
    format!(
        r"(() => {{
            window.__eoka_nav = null;
            window.__eoka_allow_nav = {allow};
            if (window.__eoka_nav_installed) return;
            window.__eoka_nav_installed = true;
            for (const method of ['pushState', 'replaceState']) {{
                const original = history[method].bind(history);
                history[method] = function(state, title, url) {{
                    window.__eoka_nav = {{ method: 'history.' + method, url: String(url) }};
                    if (window.__eoka_allow_nav) return original(state, title, url);
                }};
            }}
        }})()"
    )
}
