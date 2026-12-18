mod api_tools;
mod blocked;
#[cfg(test)]
mod decoded;
mod error;
mod lean;
mod reply;
mod routes;
#[cfg(feature = "anti-captcha")]
mod solve_captcha;
#[cfg(test)]
mod surface;
#[cfg(test)]
mod through_client;

use eoka_server::engine::blockers::{self, Policy};
use rmcp::{
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext},
    model::*,
    tool_handler, ServerHandler,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Mutex;

use eoka_protocol::{DetailCode, OperationNeeds, OperationReply, Request as Operation};

use error::{internal, invalid};

#[derive(Clone)]
pub struct EokaServer {
    engine: Arc<Mutex<eoka_server::engine::Engine>>,
    running: Arc<std::sync::Mutex<Option<(String, std::time::Instant)>>>,
    busy_limit: std::time::Duration,
    turn: Arc<Mutex<()>>,
    headless: bool,
    tool_router: ToolRouter<EokaServer>,
    listing: Arc<routes::Listing>,
    downloads: eoka_server::downloads::DownloadManager,
    operations: eoka_server::operations::OperationManager,
    live: eoka_server::live::Live,
    home: Option<String>,
    last_call: Arc<std::sync::Mutex<std::time::Instant>>,
}

impl EokaServer {
    pub fn new() -> Self {
        Self::with(Self::listing_from_env(), None)
    }

    fn listing_from_env() -> routes::Listing {
        let every = std::env::var(eoka_protocol::env::MCP_ALL_TOOLS)
            .is_ok_and(|v| v != "false" && v != "0");
        let spec = if every {
            "all".to_owned()
        } else {
            std::env::var(eoka_protocol::env::MCP_TOOLS).unwrap_or_default()
        };
        routes::Listing::parse(&spec)
    }

    pub fn home(proxy: String) -> Self {
        Self::with(Self::listing_from_env(), Some(proxy))
    }

    pub async fn close_browser(&self) {
        cleanup_browser(&self.engine).await;
    }

    pub async fn close_browser_if_idle(&self, limit: std::time::Duration) {
        let Ok(_turn) = self.turn.try_lock() else {
            return;
        };
        let last_call = *self
            .last_call
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last_call.elapsed() >= limit {
            self.close_browser().await;
        }
    }

    #[cfg(test)]
    fn listing(include_opt_in: bool) -> Self {
        Self::with(routes::Listing::every(include_opt_in), None)
    }

    fn with(listing: routes::Listing, home: Option<String>) -> Self {
        let headless =
            std::env::var(eoka_protocol::env::HEADLESS).map_or(true, |v| v != "false" && v != "0");
        eoka_server::engine::blockers::set_surface(eoka_server::engine::blockers::Surface::Mcp);
        let session = if home.is_some() { "home" } else { "mcp" };
        let mut engine =
            eoka_server::engine::Engine::new(session, launch_spec(headless, None, false));
        engine.run_configs_with(eoka_runner::in_session());
        Self {
            operations: engine.operation_manager(),
            downloads: engine.download_manager(),
            live: engine.live(),
            engine: Arc::new(Mutex::new(engine)),
            running: Default::default(),
            busy_limit: blocked::BUSY_LIMIT,
            turn: Default::default(),
            headless,
            tool_router: routes::router(listing.opt_in),
            listing: Arc::new(listing),
            home,
            last_call: Arc::new(std::sync::Mutex::new(std::time::Instant::now())),
        }
    }

    async fn catalog_tool(
        &self,
        tool: &str,
        route: routes::Route,
        arguments: Option<JsonObject>,
    ) -> Result<CallToolResult, ErrorData> {
        let operation = route.operation;
        let given = Value::Object(arguments.unwrap_or_default());
        if let Some(error) = route.unknown_argument(&given) {
            return Ok(reply::tool_error(error));
        }
        let arguments = route.arguments(&given);
        let request = match eoka_protocol::request_from_cmd(operation.cmd, arguments.clone()) {
            Ok(request) => request,
            Err(error) => {
                return Ok(route
                    .missing_argument(&arguments)
                    .map_or_else(|| reply::unparsed(error), reply::tool_error))
            }
        };
        if let Err(error) = eoka_server::url_policy::ensure_args_allowed(&arguments) {
            return Ok(reply::tool_error(error));
        }
        if let Err(error) =
            eoka_server::file_policy::ensure_request_allowed(operation.cmd, &arguments)
        {
            return Ok(reply::tool_error(
                serde_json::to_string(&eoka_protocol::Response::err_detail(error.detail()))
                    .unwrap_or(error.message),
            ));
        }
        if operation.lock_free {
            return reply::envelope(self.query(operation.cmd, &arguments, &request).await);
        }
        if operation.auto_launch {
            if let Err(error) = self.ensure_browser().await? {
                return reply::envelope(Err(error));
            }
        }
        if operation.reply == OperationReply::Action {
            return self.action(tool, operation.cmd, arguments).await;
        }
        let (mut response, page) = self.respond(tool, request, operation.needs).await?;
        if let Ok(eoka_protocol::Reply::Script(result, _)) = &mut response {
            if result.status == eoka_protocol::OperationStatus::VerifiedComplete {
                result.observation = self.observe(tool).await?.ok();
            }
        }
        if operation.cmd == "open" {
            if let Ok(eoka_protocol::Reply::Action(record)) = &response {
                if record.status() == eoka_protocol::OperationStatus::VerifiedComplete {
                    return self.opened(tool, record.clone()).await;
                }
            }
        }
        match operation.reply {
            OperationReply::Envelope if matches!(operation.cmd, "agent_observe" | "agent_step") => {
                reply::agent(operation.cmd, response, arguments["mode"] == "explore")
            }
            OperationReply::Envelope if matches!(operation.cmd, "api_compile" | "api_list") => {
                reply::apis(response)
            }
            OperationReply::Envelope => reply::envelope(response),
            _ if operation.cmd == "scroll"
                && matches!(&response, Ok(reply) if reply.failure().is_some()) =>
            {
                reply::envelope(response)
            }
            OperationReply::Image => reply::image(response, page.as_ref()),
            OperationReply::Text => reply::text(response, page.as_ref()),
            _ => reply::unwrapped(response, page.as_ref()),
        }
    }

    async fn api_tool(
        &self,
        tool: &str,
        api: api_tools::ApiTool,
        arguments: Option<JsonObject>,
    ) -> Result<CallToolResult, ErrorData> {
        let _turn = match self.take_turn(tool).await {
            Ok(turn) => turn,
            Err(busy) => return Ok(busy),
        };
        if let Err(error) = self.ensure_browser().await? {
            return reply::envelope(Err(error));
        }
        let request = Operation::ApiCall(eoka_protocol::ApiCallArgs {
            name: api.api,
            endpoint: api.endpoint,
            args: arguments.unwrap_or_default(),
        });
        let (response, _) = self.respond(tool, request, OperationNeeds::Browser).await?;
        reply::envelope(response)
    }

    async fn observe(
        &self,
        tool: &str,
    ) -> Result<Result<eoka_protocol::AgentObservation, String>, ErrorData> {
        let (observed, _) = self
            .respond(
                tool,
                Operation::AgentObserve(eoka_protocol::AgentObserveArgs::default()),
                OperationNeeds::Page,
            )
            .await?;
        Ok(match observed {
            Ok(eoka_protocol::Reply::Data(data)) => {
                serde_json::from_value(data).map_err(|error| error.to_string())
            }
            Ok(_) => Err("unreadable page state".to_owned()),
            Err(error) => Err(error.message),
        })
    }

    async fn opened(
        &self,
        tool: &str,
        record: eoka_protocol::OperationRecord,
    ) -> Result<CallToolResult, ErrorData> {
        let observed = self.observe(tool).await?;
        let url = observed
            .as_ref()
            .ok()
            .and_then(|observation| observation.page.as_ref())
            .map(|page| page.url.clone());
        let kept = url
            .as_deref()
            .map(|url| eoka_server::script::library::list(Some(url)))
            .unwrap_or_default();
        let apis = url
            .as_deref()
            .map(|url| eoka_server::api::library::list(Some(url)))
            .unwrap_or_default();
        reply::text_ok(format!(
            "{}{}{}",
            eoka_protocol::opened_text(record, observed),
            eoka_protocol::kept_scripts_text(&kept, "run: script_run with name and params"),
            eoka_protocol::kept_apis_text(
                &apis,
                "call: the tool named <api>_<endpoint> with these params"
            )
        ))
    }

    async fn query(
        &self,
        cmd: &str,
        arguments: &Value,
        request: &Operation,
    ) -> eoka_protocol::Answer {
        let response = if let Some(response) = self.operations.query(cmd, arguments).await {
            response
        } else if let Some(response) = self.live.query(request).await {
            response
        } else {
            self.downloads.query(request).await.unwrap_or_else(|| {
                Err(eoka_protocol::ErrorDetail::new(
                    "unknown_command",
                    format!("Unknown command: {cmd}"),
                )
                .into())
            })
        };
        #[cfg(test)]
        decoded::record(cmd, &response);
        response
    }

    async fn action(
        &self,
        tool: &str,
        cmd: &str,
        mut arguments: Value,
    ) -> Result<CallToolResult, ErrorData> {
        let operation_id = arguments["operation_id"]
            .as_str()
            .map_or_else(reply::new_operation_id, str::to_owned);
        let unverified = reply::runs_unverified(cmd, &arguments);
        if unverified {
            arguments["exploratory"] = Value::Bool(true);
        }
        let request = if cmd == "action_perform" {
            arguments["operation_id"] = Value::String(operation_id);
            eoka_protocol::request_from_cmd(cmd, arguments).map_err(invalid)?
        } else {
            Operation::ActionCommand(eoka_protocol::ActionCommandArgs {
                operation_id,
                command: cmd.to_owned(),
                arguments,
            })
        };
        let (response, _) = self.respond(tool, request, OperationNeeds::Page).await?;
        reply::action(response, unverified)
    }

    async fn respond(
        &self,
        tool: &str,
        operation: Operation,
        needs: OperationNeeds,
    ) -> Result<(eoka_protocol::Answer, Option<eoka_server::eoka::Page>), ErrorData> {
        let engine = self.engine.clone();
        let spoken = tool.to_owned();
        #[cfg(test)]
        let cmd = operation.cmd();
        let answered = tokio::spawn(async move {
            let mut engine = engine.lock_owned().await;
            if needs != OperationNeeds::Nothing && !engine.is_open() {
                return Ok((Err(not_open(DetailCode::NoBrowserOpen, "browser")), None));
            }
            if needs == OperationNeeds::Page && engine.current_page().is_none() {
                return Ok((Err(not_open(DetailCode::NoActiveTab, "tab")), None));
            }
            let response = Box::pin(engine.answer_as(Some(&spoken), operation)).await;
            Ok((response, engine.current_page()))
        })
        .await
        .map_err(internal)?;
        let (response, page) = answered?;
        #[cfg(test)]
        decoded::record(cmd, &response);
        Ok((response, page))
    }

    async fn ensure_browser(
        &self,
    ) -> Result<Result<(), eoka_protocol::sidecar::ServerError>, ErrorData> {
        let mut engine = self.engine.lock().await;
        if !engine.is_open() {
            let proxy = match &self.home {
                Some(relay) => Some(relay.clone()),
                None => proxy_from_env().map_err(internal)?,
            };
            let spec = launch_spec(self.headless, proxy, self.home.is_some());
            return Ok(Box::pin(engine.launch_with(spec)).await);
        }
        Ok(Ok(()))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for EokaServer {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let tool = request.name.to_string();
        if routes::route(&tool).is_none() {
            if let Some(api) = api_tools::find(&tool, |name| self.tool_router.has_route(name)) {
                return self
                    .api_tool(&tool, api, request.arguments)
                    .await
                    .map(Into::into);
            }
        }
        if !self.listing.shows(&tool) {
            return Ok(reply::tool_error(format!(
                "{tool} is not enabled on this server. The person running it can enable it with {}=core,{tool} (`all` lists every tool).",
                eoka_protocol::env::MCP_TOOLS
            ))
            .into());
        }
        if routes::route(&tool).is_some_and(|route| route.operation.lock_free) {
            let context = ToolCallContext::new(self, request, context);
            return self.tool_router.call(context).await;
        }
        let arguments = request.arguments.clone().map_or(Value::Null, Value::Object);
        let policy = blocked::policy_for_tool(&tool, &arguments);
        let _turn = match self.take_turn(&tool).await {
            Ok(turn) => turn,
            Err(busy) => return Ok(busy.into()),
        };
        let page = self.engine.lock().await.current_page();
        if let Some(page) = &page {
            if let Some(refusal) = self.refuse_blocked(&tool, policy, page).await {
                return Ok(refusal.into());
            }
        }
        self.started(&tool);
        let peer = context.peer.clone();
        let context = ToolCallContext::new(self, request, context);
        let call = self.tool_router.call(context);
        let result = match &page {
            Some(page)
                if matches!(
                    policy,
                    Policy::Read | Policy::Script | Policy::Wait | Policy::Observe
                ) =>
            {
                match blockers::race(page, policy, None, true, call).await {
                    Ok(result) => result,
                    Err(stop) => Ok(blocked::stopped(&tool, policy, &stop).into()),
                }
            }
            _ => call.await,
        };
        self.finished();
        if tool == "api_compile"
            && matches!(&result, Ok(CallToolResponse::Complete(done)) if done.is_error != Some(true))
        {
            let _ = peer.notify_tool_list_changed().await;
        }
        self.explain_blocked(&tool, policy, result).await
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let cache_hints = context
            .protocol_version()
            .is_some_and(|version| version >= ProtocolVersion::V_2026_07_28);
        let mut result = ListToolsResult::with_all_items(
            self.tool_router
                .list_all()
                .into_iter()
                .filter(|tool| self.listing.shows(&tool.name))
                .chain(
                    api_tools::tools(|name| self.tool_router.has_route(name))
                        .into_iter()
                        .map(|api| api.tool),
                )
                .collect(),
        );
        result.ttl_ms = cache_hints.then_some(0);
        result.cache_scope = cache_hints.then_some(CacheScope::Public);
        Ok(result)
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .build(),
        )
            .with_protocol_version(ProtocolVersion::V_2026_07_28)
            .with_server_info(Implementation::new("eoka-tools", env!("CARGO_PKG_VERSION")))
            .with_instructions([
                "Browser automation in real Chrome.\n\n\
                 LOOP: navigate, then agent_observe to list controls with refs, then act with agent_step or click/fill/select/type_key.\n\
                 TARGETS: a ref from agent_observe, or a locator string: text:Submit, label:Email, placeholder:Email, role:button:Save, css:form button, id:btn. A bare action target is matched as text; targets inside expect need a prefix.\n\
                 VERIFY: actions take expect, a condition that is false now and true after the action, such as {kind:'url', value:'/done', contains:true} or {kind:'text', target:'css:#flash', value:'Welcome', contains:true}. Without it the action runs and is reported as not verified.\n\
                 RETRY: actions are never replayed. Send the same operation_id again to ask about an action instead of repeating it.\n\
                 BLOCKED: a reply with dialog_open, navigation_pending or navigation_timeout names the tool that clears it.\n\
                 REPLAY: after a task you may repeat, script_save with a name and keep:true stores the steps that succeeded. navigate lists the kept scripts for the site; script_run with that name and new params replays one without step-by-step calls.\n\
                 MORE TOOLS: this server lists a core set. EOKA_MCP_TOOLS=standard adds downloads, fetch, storage, frames and batch; EOKA_MCP_TOOLS=all also adds network capture and interception; EOKA_MCP_TOOLS=core,fetch adds single tools.\n\
                 FILES: ",
                &files_note(),
            ]
            .concat())
    }
}

fn file_roots() -> Option<Vec<std::path::PathBuf>> {
    match std::env::var_os(eoka_protocol::env::MCP_FILE_ROOTS) {
        Some(value) if value == "*" => None,
        Some(value) if !value.is_empty() => Some(std::env::split_paths(&value).collect()),
        _ => Some(vec![default_file_root()]),
    }
}

fn default_file_root() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .or_else(|| {
            cfg!(windows)
                .then(|| std::env::var_os("USERPROFILE"))
                .flatten()
                .filter(|home| !home.is_empty())
        })
        .map_or_else(
            || std::env::temp_dir().join("eoka-mcp-files"),
            |home| {
                std::path::PathBuf::from(home)
                    .join("Downloads")
                    .join("eoka")
            },
        )
}

fn listed(roots: &[std::path::PathBuf]) -> String {
    roots
        .iter()
        .map(|root| root.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn files_note() -> String {
    eoka_server::file_policy::roots().map_or_else(
        || "local file paths are not limited.".to_owned(),
        |roots| {
            format!(
                "tools read and write local files (downloads, state, scripts, uploads) only under {}; use absolute paths there.",
                listed(roots)
            )
        },
    )
}

async fn cleanup_browser(engine: &Arc<Mutex<eoka_server::engine::Engine>>) {
    let mut engine = engine.lock().await;
    if engine.is_open() {
        eprintln!("[eoka-mcp] closing browser...");
        let _ = Box::pin(engine.handle_as(None, Operation::Close)).await;
        eprintln!("[eoka-mcp] browser closed.");
    }
}

fn proxy_from_env() -> anyhow::Result<Option<String>> {
    let proxy = std::env::var(eoka_protocol::env::PROXY).ok();
    let proxy_file = std::env::var_os(eoka_protocol::env::PROXY_FILE).map(std::path::PathBuf::from);
    eoka_protocol::launch_spec::resolve_proxy_spec(proxy.as_deref(), proxy_file.as_deref())
        .map_err(anyhow::Error::msg)
}

fn launch_spec(
    headless: bool,
    proxy: Option<String>,
    persist: bool,
) -> eoka_protocol::launch_spec::LaunchSpec {
    eoka_protocol::launch_spec::LaunchSpec::Launch {
        headless,
        from_profile: None,
        clone_state_from: None,
        no_stealth: false,
        proxy,
        proxy_pool: Vec::new(),
        no_js: false,
        js_allow: Vec::new(),
        js_block: Vec::new(),
        persist,
        geo_align: false,
        auto_solve_cloudflare: std::env::var(eoka_protocol::env::AUTO_SOLVE_CLOUDFLARE)
            .is_ok_and(|value| value == "1" || value == "true"),
        sandbox: !eoka_protocol::env::no_sandbox(),
    }
}

#[cfg(unix)]
pub(crate) fn shutdown_signal() -> std::io::Result<impl std::future::Future<Output = &'static str>>
{
    use tokio::signal::unix::{signal, SignalKind};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => "SIGTERM",
            _ = interrupt.recv() => "SIGINT",
        }
    })
}

#[cfg(windows)]
pub(crate) fn shutdown_signal() -> std::io::Result<impl std::future::Future<Output = &'static str>>
{
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};
    let mut interrupt = ctrl_c()?;
    let mut brk = ctrl_break()?;
    let mut close = ctrl_close()?;
    let mut shutdown = ctrl_shutdown()?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => "Ctrl-C",
            _ = brk.recv() => "Ctrl-Break",
            _ = close.recv() => "console close",
            _ = shutdown.recv() => "system shutdown",
        }
    })
}

pub(crate) fn confine_files() -> anyhow::Result<()> {
    if let Some(roots) = file_roots() {
        let roots = eoka_server::file_policy::confine(&roots).map_err(|error| {
            anyhow::anyhow!(
                "cannot prepare the folders in {}: {error}",
                eoka_protocol::env::MCP_FILE_ROOTS
            )
        })?;
        eprintln!("[eoka-mcp] local files limited to: {}", listed(roots));
    }
    Ok(())
}

pub async fn run_server() -> anyhow::Result<()> {
    use rmcp::ServiceExt;

    confine_files()?;

    let server = EokaServer::new();
    let engine = Arc::clone(&server.engine);
    let signal_engine = Arc::clone(&engine);
    let shutdown = shutdown_signal()?;
    tokio::spawn(async move {
        let name = shutdown.await;
        eprintln!("[eoka-mcp] received {name}");
        cleanup_browser(&signal_engine).await;
        std::process::exit(0);
    });

    let service = server.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;

    eprintln!("[eoka-mcp] MCP connection closed, cleaning up.");
    cleanup_browser(&engine).await;
    Ok(())
}

fn not_open(code: DetailCode, what: &str) -> eoka_protocol::sidecar::ServerError {
    eoka_protocol::sidecar::ServerError::coded(code, format!("No {what} open. Use navigate first."))
}
