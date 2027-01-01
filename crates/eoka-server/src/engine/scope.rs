use super::*;
use crate::operations::commands;
use blockers::Guard;

macro_rules! scoped_request {
    () => {
        Request::Text
            | Request::Read(_)
            | Request::Extract(_)
            | Request::Content
            | Request::Info
            | Request::GetText(_)
            | Request::GetAttribute(_)
            | Request::Exists(_)
            | Request::Frames
            | Request::ClickShadow(_)
            | Request::MouseDown(_)
            | Request::MouseMove(_)
            | Request::MouseUp(_)
            | Request::KeyDown(_)
            | Request::KeyUp(_)
            | Request::ReleaseAllInputs
            | Request::Wait(_)
            | Request::CaptchaTurnstile(_)
            | Request::Eval(_)
            | Request::Exec(_)
            | Request::Fetch(_)
            | Request::Snapshot(_)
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    Sidecar,
    Session,
}

pub struct PageScope {
    tab: Option<Arc<Tab>>,
    browser: Option<Arc<eoka::Browser>>,
    context: Option<Arc<eoka::BrowserContext>>,
    chrome: ConnectedChrome,
    caller: Caller,
    leaves_closed_tabs: bool,
    pub(super) agent: crate::agent::SharedAgentSession,
    pub(super) operations: crate::operations::OperationManager,
    session: String,
    spoken: Option<String>,
    turn: crate::runtime::Turn,
}

pub struct OpenPlan {
    args: OpenArgs,
    pub(super) url: String,
    saved: Option<SavedState>,
    seed: Option<String>,
    pub(super) script_enabled: Option<bool>,
}

impl OpenPlan {
    pub(super) fn new(args: &OpenArgs) -> Result<Self, ServerError> {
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
    Action(Result<Option<bool>, ServerError>),
    Open(Result<Box<OpenPlan>, ServerError>),
}

pub type Begun = std::pin::Pin<Box<dyn std::future::Future<Output = Answer> + Send>>;

pub struct Apart {
    pub page: eoka::Page,
    scope: PageScope,
    recorder: Option<NetworkRecorder>,
    request: Request,
}

impl Apart {
    pub async fn answer(self, pass: &crate::session_lanes::Pass) -> Answer {
        if matches!(self.request, Request::Eval(_)) {
            pass.turn().leave();
            return self.scope.handle(self.request, Prepared::Nothing).await;
        }
        let Request::NetworkWait(args) = self.request else {
            let scope = self.scope.taking(pass.turn());
            return scope.handle(self.request, Prepared::Nothing).await;
        };
        let args = from_now_on(self.recorder.as_ref(), args).await;
        pass.turn().leave();
        let answer = network_wait(self.scope.guard(), self.recorder, args).await;
        if self.scope.browser_lost() {
            return super::lost_mid_answer(answer, self.scope.loss());
        }
        answer
    }
}

async fn from_now_on(
    recorder: Option<&NetworkRecorder>,
    mut args: NetworkWaitArgs,
) -> NetworkWaitArgs {
    if let (Some(recorder), None, false) = (recorder, args.since, args.include_existing) {
        args.since = Some(recorder.high_water_id().await);
    }
    args
}

fn network_wait(guard: Guard, recorder: Option<NetworkRecorder>, args: NetworkWaitArgs) -> Begun {
    let request = Request::NetworkWait(args.clone());
    let arguments = request.args_json();
    let waiter = guard.clone();
    later(guard, request, async move {
        waiter
            .run(
                "network_wait",
                &arguments,
                network_ops::wait(recorder.as_ref(), &args),
            )
            .await
    })
}

fn answered(answer: Answer) -> Begun {
    Box::pin(std::future::ready(answer))
}

fn later(
    guard: Guard,
    request: Request,
    work: impl std::future::Future<Output = Answer> + Send + 'static,
) -> Begun {
    Box::pin(async move { guarded(&guard, &request, work).await })
}

fn allowed(command: &str, args: &Value) -> Result<(), ServerError> {
    crate::url_policy::ensure_args_allowed(args)
        .map_err(|error| ServerError::coded(eoka_protocol::DetailCode::FileUrlBlocked, error))
        .and_then(|()| crate::file_policy::ensure_request_allowed(command, args))
}

async fn call_api(
    mut client: super::api::ApiClient,
    arguments: Value,
    args: eoka_protocol::ApiCallArgs,
) -> Answer {
    allowed("api_call", &arguments)?;
    client.answer(&super::api::ApiCall::new(&args)?).await
}

async fn guarded(
    guard: &Guard,
    request: &Request,
    work: impl std::future::Future<Output = Answer>,
) -> Answer {
    let command = request.cmd();
    let args = &request.args_json();
    let policy = blockers::policy(command, args);
    if let Some(refusal) = guard.refuse(command, args, policy).await {
        return Err(refusal);
    }
    let answer = work.await;
    guard.diagnose(command, args, policy, answer).await
}

impl Engine {
    pub(super) fn scope_of(&self, tab: Option<Arc<Tab>>) -> PageScope {
        PageScope {
            tab,
            browser: self.state.as_ref().map(|state| state.browser.clone()),
            context: self
                .state
                .as_ref()
                .and_then(super::state::BrowserState::context),
            chrome: self.chrome.clone(),
            caller: Caller::Session,
            leaves_closed_tabs: self.leaves_closed_tabs(),
            agent: self.agent.clone(),
            operations: self.operations.clone(),
            session: self.session_name.clone(),
            spoken: self.spoken.clone(),
            turn: crate::runtime::Turn::default(),
        }
    }

    pub(super) fn scope(&self) -> PageScope {
        self.scope_of(self.require_tab().ok())
    }

    pub(super) async fn reload_script(
        &mut self,
        cmd: &str,
        args: &Value,
    ) -> Result<Option<bool>, ServerError> {
        let reloads = cmd == "reload" || args["action"]["kind"] == "reload";
        if !reloads || !self.script_policy.is_active() {
            return Ok(None);
        }
        let page = self.require_tab()?.page.clone();
        let url = page.url().await?;
        Ok(self.open_script(&url))
    }

    pub fn begin_apart(&mut self, request: &Request, spoken: Option<&str>) -> Option<Apart> {
        if !self.state.as_ref()?.is_connected() {
            return None;
        }
        self.leave_closed_tab();
        let page = self.current_page()?;
        self.spoken = spoken.map(str::to_owned);
        let scope = self.scope();
        self.spoken = None;
        Some(Apart {
            page,
            scope,
            recorder: self.network.clone(),
            request: request.clone(),
        })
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
                | Request::HandoffWait(_)
                | Request::DownloadList
                | Request::DownloadGet(_)
                | Request::DownloadWait(_)
                | Request::DownloadCancel(_)
                | Request::LoadState(_)
                | Request::CaptchaDatadome(_)
                | Request::ApiCall(_)
        ) && !request.is_convenience_action()
        {
            return answered(self.handle_on(tab_id, request, spoken).await);
        }
        if let Err(error) = self.select(tab_id, &request).await {
            return answered(Err(error));
        }
        self.spoken = spoken.map(str::to_owned);
        let begun = match request {
            Request::NetworkWait(args) => {
                let recorder = self.network.clone();
                let args = from_now_on(recorder.as_ref(), args).await;
                network_wait(self.guard(), recorder, args)
            }
            Request::HandoffWait(args) => {
                let live = self.live.clone();
                later(
                    self.guard(),
                    Request::HandoffWait(args.clone()),
                    async move { live.wait(&args).await.and_then(eoka_protocol::Reply::json) },
                )
            }
            query @ (Request::DownloadList
            | Request::DownloadGet(_)
            | Request::DownloadWait(_)
            | Request::DownloadCancel(_)) => {
                let downloads = self.downloads.clone();
                let work = query.clone();
                later(self.guard(), query, async move {
                    downloads
                        .query(&work)
                        .await
                        .unwrap_or_else(|| Err(super::unknown_command(work.cmd())))
                })
            }
            Request::LoadState(args) => match self.load_state_plan(&args) {
                Ok((tab, plan)) => later(self.guard(), Request::LoadState(args), plan.run(tab)),
                Err(error) => answered(Err(error)),
            },
            Request::CaptchaDatadome(args) => self.detach_datadome(args),
            Request::ApiCall(args) => match self.api_client() {
                Ok(client) => {
                    let request = Request::ApiCall(args.clone());
                    let work = call_api(client, request.args_json(), args);
                    later(self.guard(), request, work)
                }
                Err(error) => answered(Err(error)),
            },
            Request::Open(args) => {
                let args = self.resolve_open_url(args).await;
                let plan = OpenPlan::new(&args).map(|mut plan| {
                    plan.script_enabled = self.open_script(&plan.url);
                    Box::new(plan)
                });
                let scope = self.scope();
                Box::pin(async move {
                    scope
                        .handle(Request::Open(args), Prepared::Open(plan))
                        .await
                })
            }
            action => {
                let script = self.reload_script(action.cmd(), &action.args_json()).await;
                let scope = self.scope();
                Box::pin(async move { scope.handle(action, Prepared::Action(script)).await })
            }
        };
        self.spoken = None;
        begun
    }
}

impl Engine {
    fn load_state_plan(
        &self,
        args: &LoadStateArgs,
    ) -> Result<(Arc<Tab>, super::storage::LoadStatePlan), ServerError> {
        let plan = super::storage::LoadStatePlan::new(args)?;
        Ok((self.require_tab()?, plan))
    }

    #[cfg(feature = "datadome")]
    fn detach_datadome(&self, args: eoka_protocol::CaptchaDatadomeArgs) -> Begun {
        let request = Request::CaptchaDatadome(args.clone());
        match self.prepare_datadome(args) {
            Ok(run) => later(self.guard(), request, run.run()),
            Err(refusal) => answered(Err(refusal)),
        }
    }

    #[cfg(not(feature = "datadome"))]
    #[expect(clippy::unused_self, reason = "same signature as the datadome build")]
    fn detach_datadome(&self, _args: eoka_protocol::CaptchaDatadomeArgs) -> Begun {
        answered(Err(crate::features::unavailable("datadome")))
    }
}

impl PageScope {
    pub fn on_tab(
        tab: Arc<Tab>,
        browser: Arc<eoka::Browser>,
        agent: crate::agent::SharedAgentSession,
        operations: crate::operations::OperationManager,
        session: &str,
        spoken: Option<&str>,
    ) -> Self {
        Self {
            tab: Some(tab),
            browser: Some(browser),
            context: None,
            chrome: ConnectedChrome::default(),
            caller: Caller::Sidecar,
            leaves_closed_tabs: false,
            agent,
            operations,
            session: session.to_owned(),
            spoken: spoken.map(str::to_owned),
            turn: crate::runtime::Turn::default(),
        }
    }

    pub(crate) fn taking(mut self, turn: crate::runtime::Turn) -> Self {
        self.turn = turn;
        self
    }

    pub fn serves(request: &Request) -> bool {
        matches!(request, scoped_request!())
    }

    fn browser_lost(&self) -> bool {
        self.tab
            .as_ref()
            .is_some_and(|tab| tab.page.session().transport().is_closed())
    }

    fn loss(&self) -> eoka_protocol::ErrorDetail {
        if matches!(self.caller, Caller::Sidecar) {
            crate::state::browser_lost()
        } else if self.owns_page() {
            reconnect::launched_chrome_died()
        } else {
            self.chrome.tell_loss()
        }
    }

    fn owns_page(&self) -> bool {
        self.context.is_some()
            || self
                .browser
                .as_ref()
                .is_some_and(|browser| browser.owns_process())
    }

    pub(super) fn require_tab(&self) -> Result<Arc<Tab>, ServerError> {
        self.tab.clone().ok_or_else(super::no_tab)
    }

    fn guard(&self) -> Guard {
        Guard {
            operations: self.operations.clone(),
            page: self.tab.as_ref().map(|tab| tab.page.clone()),
            session: self.session.clone(),
            spoken: self.spoken.clone(),
            live: false,
            leaves_closed_tabs: self.leaves_closed_tabs,
        }
    }

    pub async fn handle(&self, request: Request, prepared: Prepared) -> Answer {
        let cmd = request.cmd();
        let args = &request.args_json();
        let policy = blockers::policy(cmd, args);
        let guard = self.guard();
        if let Some(refusal) = guard.refuse(cmd, args, policy).await {
            return Err(refusal);
        }
        let answer = match allowed(cmd, args) {
            Err(error) => Err(error),
            Ok(()) => match prepared {
                Prepared::Action(script) => Box::pin(self.perform(cmd, args, script)).await,
                Prepared::Open(plan) => {
                    let opened = async { self.open(*plan?).await };
                    Box::pin(opened).await.map(Reply::Action)
                }
                Prepared::Nothing => guard.run(cmd, args, Box::pin(self.dispatch(request))).await,
            },
        };
        if self.browser_lost() {
            return super::lost_mid_answer(answer, self.loss());
        }
        guard.diagnose(cmd, args, policy, answer).await
    }

    pub(super) async fn dispatch(&self, request: Request) -> Answer {
        match request {
            Request::Eval(args) => {
                let limit = match self.caller {
                    Caller::Sidecar => eval::SIDECAR_EVALUATION_BYTES,
                    Caller::Session => eval::SESSION_EVALUATION_BYTES,
                };
                eval::evaluate(&self.require_tab()?.page, &args, limit, &self.turn).await
            }
            Request::Exec(args) => eval::execute(&self.require_tab()?.page, &args).await,
            Request::Fetch(args) => {
                crate::url_policy::ensure_url_allowed(&args.url).map_err(|error| {
                    ServerError::coded(eoka_protocol::DetailCode::FileUrlBlocked, error)
                })?;
                let network = crate::browser_fetch::Network {
                    page: self.tab.as_ref().map(|tab| &tab.page),
                    browser: self.browser.as_deref(),
                    context: self.context.as_deref(),
                };
                crate::browser_fetch::fetch(network, args).await
            }
            Request::Read(args) => {
                Reply::json(crate::extract::read(&self.require_tab()?.page, args).await?)
            }
            Request::Extract(args) => {
                Reply::json(crate::extract::extract(&self.require_tab()?.page, args).await?)
            }
            Request::Snapshot(args) => self.cmd_snapshot(&args).await,
            Request::Screenshot(args) => {
                if let (Caller::Sidecar, Some(output)) = (self.caller, args.output.as_deref()) {
                    eoka_protocol::sidecar::validate_output_path(output)?;
                }
                self.cmd_screenshot(args).await
            }
            Request::Emulate(args) => self.cmd_emulate(&args).await,
            Request::Find(args) => self.cmd_find(&args).await,
            Request::Scroll(args) => self.cmd_scroll(&args).await,
            Request::FrameEval(args) => self.cmd_frame_eval(&args).await,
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
            Request::Wait(args) => {
                page_ops::wait(&self.require_tab()?.page, &args, &self.turn).await
            }
            page_request => page_ops::execute(&self.require_tab()?.page, page_request).await,
        }
    }

    pub(super) async fn perform(
        &self,
        cmd: &str,
        args: &Value,
        script: Result<Option<bool>, ServerError>,
    ) -> Answer {
        let args = &with_operation_id(args);
        let operation_id = || args["operation_id"].as_str().map(str::to_owned);
        let intercept =
            nav_intercept(cmd, args).map_err(|error| commands::failure(error, operation_id()))?;
        let result: anyhow::Result<_> = async {
            let tab = self.require_tab()?;
            let page = &tab.page;
            if let Some(enabled) = script? {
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
                blockers::wait_unless_dialog(
                    &self.operations,
                    page,
                    &record.id,
                    budget,
                    self.leaves_closed_tabs,
                )
                .await
                .map_err(commands::uncertain)
            } else {
                Ok(record)
            }
        }
        .await;
        result
            .map(Reply::Action)
            .map_err(|error| commands::failure(error, operation_id()))
    }

    pub(super) async fn open(
        &self,
        plan: OpenPlan,
    ) -> Result<eoka_protocol::OperationRecord, ServerError> {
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
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|error| {
                ServerError::coded(
                    eoka_protocol::DetailCode::InvalidInput,
                    format!("Invalid headers: {error}; pass an object of string values"),
                )
            })?;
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
        if let Some(ref once) = headers {
            let mut merged = tab.extra_headers();
            merged.extend(once.clone());
            tab.apply_headers(merged).await?;
        }
        if let Some(js) = args.inject_js.as_deref() {
            let source = if std::path::Path::new(js)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("js"))
            {
                std::fs::read_to_string(js).map_err(|e| {
                    ServerError::coded(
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
        let submitted = self.operations.submit_with(
            tab.page.clone(),
            operation_id.clone(),
            eoka::Action::navigate(url),
            options,
            crate::operations::Execution {
                origin: Some(crate::script::Origin::new("open")),
                ..Default::default()
            },
        );
        let record = if self.owns_page() {
            tokio::join!(tab.witness_documents(), submitted).1?
        } else {
            submitted.await?
        };
        let nav_result = if matches!(record.state, eoka_protocol::OperationState::Running) {
            blockers::wait_unless_dialog(
                &self.operations,
                &tab.page,
                &operation_id,
                budget,
                self.leaves_closed_tabs,
            )
            .await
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
            let _ = tab.apply_headers(tab.extra_headers()).await;
        }
        Ok(nav_result?)
    }
}

pub(super) fn with_operation_id(args: &Value) -> Value {
    let mut args = args.clone();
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn page_requests_need_no_engine_lock() {
        let serves = |cmd: &str, args: serde_json::Value| {
            super::PageScope::serves(&eoka_protocol::request_from_cmd(cmd, args).unwrap())
        };
        for (cmd, args) in [
            ("eval", json!({"code": "1"})),
            ("exec", json!({"code": "1"})),
            ("fetch", json!({"url": "https://a.test/"})),
            ("screenshot", json!({"annotate": true})),
            ("emulate", json!({})),
            ("frame_eval", json!({"frame": "iframe", "code": "1"})),
            ("text", json!({})),
            ("release_all_inputs", json!({})),
        ] {
            assert!(serves(cmd, args.clone()), "{cmd} {args}");
        }
        for (cmd, args) in [
            ("open", json!({"url": "https://a.test/"})),
            ("tab_list", json!({})),
        ] {
            assert!(!serves(cmd, args.clone()), "{cmd} {args}");
        }
    }
}
