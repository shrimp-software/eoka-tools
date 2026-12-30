mod api_tools;
mod arrival;
mod blocked;
#[cfg(test)]
mod decoded;
mod error;
mod lean;
mod limit;
#[cfg(test)]
mod parallel;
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

use eoka_server::engine::{Apart, LoadedTab};
use eoka_server::session_lanes::{Admission, Pass, Place, SessionLanes};
use error::{internal, invalid};

#[derive(Clone)]
pub struct EokaServer {
    engine: Arc<Mutex<eoka_server::engine::Engine>>,
    running: Arc<std::sync::Mutex<Option<(String, std::time::Instant)>>>,
    busy_limit: std::time::Duration,
    arrivals: arrival::Arrivals,
    lanes: SessionLanes,
    unread: Arc<std::sync::Mutex<Option<limit::Unread>>>,
    headless: bool,
    tool_router: ToolRouter<EokaServer>,
    listing: Arc<routes::Listing>,
    downloads: eoka_server::downloads::DownloadManager,
    operations: eoka_server::operations::OperationManager,
    live: eoka_server::live::Live,
    rest: eoka_server::rest::Rest,
}

impl EokaServer {
    pub fn new() -> Self {
        let every = std::env::var(eoka_protocol::env::MCP_ALL_TOOLS)
            .is_ok_and(|v| v != "false" && v != "0");
        let spec = if every {
            "all".to_owned()
        } else {
            std::env::var(eoka_protocol::env::MCP_TOOLS).unwrap_or_default()
        };
        Self::with(routes::Listing::parse(&spec))
    }

    #[cfg(test)]
    fn listing(include_opt_in: bool) -> Self {
        Self::with(routes::Listing::parse(if include_opt_in {
            "all"
        } else {
            "standard"
        }))
    }

    fn with(listing: routes::Listing) -> Self {
        let headless =
            std::env::var(eoka_protocol::env::HEADLESS).map_or(true, |v| v != "false" && v != "0");
        eoka_server::engine::blockers::set_surface(eoka_server::engine::blockers::Surface::Mcp);
        let mut engine = eoka_server::engine::Engine::new("mcp", launch_spec(headless, None));
        engine.run_configs_with(eoka_runner::in_session());
        Self {
            operations: engine.operation_manager(),
            downloads: engine.download_manager(),
            live: engine.live(),
            rest: Default::default(),
            engine: Arc::new(Mutex::new(engine)),
            running: Default::default(),
            busy_limit: blocked::BUSY_LIMIT,
            arrivals: Default::default(),
            lanes: Default::default(),
            unread: Default::default(),
            headless,
            tool_router: routes::router(listing.opt_in),
            listing: Arc::new(listing),
        }
    }

    async fn catalog_tool(
        &self,
        tool: &str,
        route: routes::Route,
        arguments: Option<JsonObject>,
    ) -> Result<CallToolResult, ErrorData> {
        let operation = route.operation;
        let Parsed {
            arguments,
            operation: request,
            limit,
        } = match parsed(route, arguments) {
            Ok(parsed) => parsed,
            Err(refusal) => return Ok(refusal),
        };
        if let Some(rest) = self.continued(tool, &arguments, limit.as_ref()) {
            return Ok(rest);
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
        presented(operation, &arguments, response, page.as_ref())
            .map(|result| self.limited(tool, &arguments, limit.as_ref(), result))
    }

    async fn api_tool(
        &self,
        tool: &str,
        api: api_tools::ApiTool,
        arguments: Option<JsonObject>,
        place: Place,
    ) -> Result<CallToolResult, ErrorData> {
        let deadline = tokio::time::Instant::now() + self.busy_limit;
        let everything = Admission::whole_session();
        let _turn = match self.started_in_time(tool, place, None, deadline).await {
            Ok(turn) => turn,
            Err(busy) => return Ok(busy),
        };
        let place = self.lanes.enter(everything.clone(), tool);
        let _pass = match self
            .started_in_time(tool, place, Some(&everything), deadline)
            .await
        {
            Ok(pass) => pass,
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
        reply::text_ok(eoka_server::opened_text(
            record,
            observed,
            "run: script_run with name and params",
            "call: the tool named <api>_<endpoint> with these params",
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
            .map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned);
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
            if needs == OperationNeeds::Page
                && engine.current_page().is_none()
                && !engine.tab_closed_itself()
            {
                return Ok((Err(not_open(DetailCode::NoActiveTab, "tab")), None));
            }
            let response = engine.answer_as(Some(&spoken), operation).await;
            Ok((response, engine.current_page()))
        })
        .await
        .map_err(internal)?;
        let (response, page) = answered?;
        #[cfg(test)]
        decoded::record(cmd, &response);
        Ok((response, page))
    }

    async fn run_apart(
        &self,
        tool: &str,
        route: routes::Route,
        asked: Parsed,
        apart: Apart,
        pass: Pass,
    ) -> Result<CallToolResponse, ErrorData> {
        let Parsed {
            arguments, limit, ..
        } = asked;
        let page = apart.page.clone();
        let work = apart.answer(&pass);
        let policy = blockers::policy(route.operation.cmd, &arguments);
        let answered = async {
            if let Some(refusal) = self.refuse_blocked(tool, policy, &page).await {
                return Ok(refusal.into());
            }
            if let Some(rest) = self.continued(tool, &arguments, limit.as_ref()) {
                return Ok(rest.into());
            }
            let answer = if stops_when_blocked(policy) {
                match blockers::race(&page, policy, None, true, work).await {
                    Ok(answer) => answer,
                    Err(stop) => return Ok(blocked::stopped(tool, policy, &stop).into()),
                }
            } else {
                work.await
            };
            #[cfg(test)]
            decoded::record(route.operation.cmd, &answer);
            presented(route.operation, &arguments, answer, Some(&page)).map(|result| {
                self.limited(tool, &arguments, limit.as_ref(), result)
                    .into()
            })
        };
        let result = tokio::select! {
            biased;
            () = self.lanes.stopping() => return Ok(blocked::shutting_down(tool).into()),
            result = answered => result,
        };
        self.explain_blocked(tool, policy, Some(page), result).await
    }

    async fn load_tab(
        &self,
        tool: &str,
        route: routes::Route,
        arguments: &Value,
        args: eoka_protocol::TabNewArgs,
        landing: Place,
        deadline: tokio::time::Instant,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(error) = self.ensure_browser().await? {
            return reply::envelope(Err(error));
        }
        let load = self.engine.lock().await.begin_tab(&args).await;
        let loaded = async {
            match load {
                Some(load) => {
                    let loaded = load.await;
                    Ok((Some(loaded), landing.ready().await))
                }
                None => self
                    .started_in_time(tool, landing, None, deadline)
                    .await
                    .map(|landing| (None, landing)),
            }
        };
        let turn = tokio::select! {
            biased;
            () = self.lanes.stopping() => return Ok(blocked::shutting_down(tool)),
            turn = loaded => turn,
        };
        let (loaded, _landing) = match turn {
            Ok(turn) => turn,
            Err(busy) => return Ok(busy),
        };
        self.started(tool);
        let answered = match loaded {
            Some(loaded) => self.land_tab(tool, args, loaded).await,
            None => {
                self.respond(tool, Operation::TabNew(args), route.operation.needs)
                    .await
            }
        };
        self.finished();
        let (answer, page) = answered?;
        presented(route.operation, arguments, answer, page.as_ref())
    }

    async fn land_tab(
        &self,
        tool: &str,
        args: eoka_protocol::TabNewArgs,
        loaded: LoadedTab,
    ) -> Result<(eoka_protocol::Answer, Option<eoka_server::eoka::Page>), ErrorData> {
        let engine = self.engine.clone();
        let spoken = tool.to_owned();
        let (answer, page) = tokio::spawn(async move {
            let mut engine = engine.lock_owned().await;
            let answer = Box::pin(engine.land_tab(Some(&spoken), args, loaded)).await;
            (answer, engine.current_page())
        })
        .await
        .map_err(internal)?;
        #[cfg(test)]
        decoded::record("tab_new", &answer);
        Ok((answer, page))
    }

    async fn listen<T, E, A>(
        self,
        transport: T,
    ) -> anyhow::Result<rmcp::service::RunningService<rmcp::RoleServer, Self>>
    where
        T: rmcp::transport::IntoTransport<rmcp::RoleServer, E, A>,
        E: std::error::Error + Send + Sync + 'static,
    {
        use rmcp::ServiceExt;
        let transport = arrival::InOrder {
            transport: transport.into_transport(),
            arrivals: self.arrivals.clone(),
        };
        let engine = Arc::downgrade(&self.engine);
        tokio::spawn(self.rest.clone().park_when_due(move || {
            let engine = engine.upgrade()?;
            Some(async move { engine.lock().await.pages_to_rest().await })
        }));
        Ok(self.serve(transport).await?)
    }

    async fn ensure_browser(
        &self,
    ) -> Result<Result<(), eoka_protocol::sidecar::ServerError>, ErrorData> {
        let mut engine = self.engine.lock().await;
        if !engine.is_open() {
            let proxy = proxy_from_env().map_err(internal)?;
            return Ok(engine.launch_with(launch_spec(self.headless, proxy)).await);
        }
        Ok(Ok(()))
    }
}

struct Parsed {
    arguments: Value,
    operation: Operation,
    limit: Option<limit::Limit>,
}

fn parsed(route: routes::Route, arguments: Option<JsonObject>) -> Result<Parsed, CallToolResult> {
    let given = Value::Object(arguments.unwrap_or_default());
    if let Some(error) = route.unknown_argument(&given) {
        return Err(reply::tool_error(error));
    }
    let mut arguments = route.arguments(&given);
    let limit =
        limit::Limit::take(route.operation.cmd, &mut arguments).map_err(reply::tool_error)?;
    let operation = eoka_protocol::request_from_cmd(route.operation.cmd, arguments.clone())
        .map_err(|error| {
            route
                .missing_argument(&arguments)
                .map_or_else(|| reply::unparsed(error), reply::tool_error)
        })?;
    eoka_server::url_policy::ensure_args_allowed(&arguments).map_err(reply::tool_error)?;
    eoka_server::file_policy::ensure_request_allowed(route.operation.cmd, &arguments)
        .map_err(|error| blocked::refusal(error.detail()))?;
    Ok(Parsed {
        arguments,
        operation,
        limit,
    })
}

fn presented(
    operation: &eoka_protocol::OperationSpec,
    arguments: &Value,
    response: eoka_protocol::Answer,
    page: Option<&eoka_server::eoka::Page>,
) -> Result<CallToolResult, ErrorData> {
    match operation.reply {
        OperationReply::Envelope if matches!(operation.cmd, "agent_observe" | "agent_step") => {
            let filtered = operation.cmd == "agent_observe"
                && serde_json::from_value::<eoka_protocol::AgentObserveArgs>(arguments.clone())
                    .is_ok_and(|args| args.filtered());
            reply::agent(
                operation.cmd,
                response,
                arguments["mode"] == "explore",
                filtered,
            )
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
        OperationReply::Image => reply::image(response, page),
        OperationReply::Text => reply::text(response, page),
        _ => reply::unwrapped(response, page),
    }
}

fn stops_when_blocked(policy: Policy) -> bool {
    matches!(
        policy,
        Policy::Read | Policy::Script | Policy::Wait | Policy::Observe
    )
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for EokaServer {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let tool = request.name.to_string();
        let arrival::Arrived {
            turn: place,
            landing,
        } = self.arrivals.of(&request, &context.extensions);
        let _awake = self.rest.wake().await;
        let route = routes::route(&tool);
        if route.is_none() {
            if let Some(api) = api_tools::find(&tool, |name| self.tool_router.has_route(name)) {
                return self
                    .api_tool(&tool, api, request.arguments, place)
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
        if route.is_some_and(|route| route.operation.lock_free) {
            drop(place);
            let context = ToolCallContext::new(self, request, context);
            return self.tool_router.call(context).await;
        }
        let arguments = request.arguments.clone().map_or(Value::Null, Value::Object);
        let policy = blocked::policy_for_tool(&tool, &arguments);
        let deadline = tokio::time::Instant::now() + self.busy_limit;
        let turn = match self.started_in_time(&tool, place, None, deadline).await {
            Ok(turn) => turn,
            Err(busy) => return Ok(busy.into()),
        };
        let asked = route.map(|route| (route, parsed(route, request.arguments.clone())));
        let (page, admission, apart, loads) = {
            let mut engine = self.engine.lock().await;
            if let Some((_, Ok(asked))) = &asked {
                engine.notice_closed_tab(&asked.operation).await;
            }
            let page = engine.current_page();
            let admission = match &asked {
                Some((_, Ok(asked))) => Admission::of(
                    &asked.operation,
                    page.as_ref().map(|page| page.target_id().as_str()),
                ),
                Some((_, Err(_))) => Admission::touching_nothing(),
                None => Admission::whole_session(),
            };
            let (apart, loads) = match asked {
                Some((route, Ok(asked))) if admission.runs_apart() => (
                    engine
                        .begin_apart(&asked.operation, Some(&tool))
                        .map(|apart| (route, asked, apart)),
                    None,
                ),
                asked => (None, asked),
            };
            (page, admission, apart, loads)
        };
        let place = self.lanes.enter(admission.clone(), &tool);
        let started = self.started_in_time(&tool, place, Some(&admission), deadline);
        if let Some((route, asked, apart)) = apart {
            drop(turn);
            return match started.await {
                Ok(pass) => {
                    self.forget_other_readings(&tool);
                    self.run_apart(&tool, route, asked, apart, pass).await
                }
                Err(busy) => Ok(busy.into()),
            };
        }
        let _pass = match started.await {
            Ok(pass) => pass,
            Err(busy) => return Ok(busy.into()),
        };
        self.forget_other_readings(&tool);
        if let (
            Some(landing),
            Some((
                route,
                Ok(Parsed {
                    arguments,
                    operation: Operation::TabNew(args),
                    ..
                }),
            )),
        ) = (landing, loads)
        {
            return self
                .load_tab(&tool, route, &arguments, args, landing, deadline)
                .await
                .map(Into::into);
        }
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
            Some(page) if stops_when_blocked(policy) => {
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
        let moved = page.as_ref().is_some_and(blockers::closed);
        let page = self.engine.lock().await.current_page();
        self.explain_blocked(&tool, policy, page.filter(|_| !moved), result)
            .await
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

async fn cleanup_browser(
    engine: &Arc<Mutex<eoka_server::engine::Engine>>,
    lanes: &SessionLanes,
) -> Pass {
    lanes.stop();
    let everything = lanes
        .enter(Admission::whole_session(), "close")
        .ready()
        .await;
    let mut engine = engine.lock().await;
    if engine.is_open() {
        eprintln!("[eoka-mcp] closing browser...");
        let _ = engine.handle_as(None, Operation::Close).await;
        eprintln!("[eoka-mcp] browser closed.");
    }
    everything
}

fn proxy_from_env() -> anyhow::Result<Option<String>> {
    let proxy = std::env::var(eoka_protocol::env::PROXY).ok();
    let proxy_file = std::env::var_os(eoka_protocol::env::PROXY_FILE).map(std::path::PathBuf::from);
    eoka_protocol::launch_spec::resolve_proxy_spec(proxy.as_deref(), proxy_file.as_deref())
        .map_err(anyhow::Error::msg)
}

fn launch_spec(headless: bool, proxy: Option<String>) -> eoka_protocol::launch_spec::LaunchSpec {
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
        persist: false,
        geo_align: false,
        auto_solve_cloudflare: std::env::var(eoka_protocol::env::AUTO_SOLVE_CLOUDFLARE)
            .is_ok_and(|value| value == "1" || value == "true"),
        sandbox: !eoka_protocol::env::no_sandbox(),
    }
}

pub async fn run_server() -> anyhow::Result<()> {
    if let Some(roots) = file_roots() {
        let roots = eoka_server::file_policy::confine(&roots).map_err(|error| {
            anyhow::anyhow!(
                "cannot prepare the folders in {}: {error}",
                eoka_protocol::env::MCP_FILE_ROOTS
            )
        })?;
        eprintln!("[eoka-mcp] local files limited to: {}", listed(roots));
    }

    let server = EokaServer::new();
    let engine = Arc::clone(&server.engine);
    let signal_engine = Arc::clone(&engine);
    let lanes = server.lanes.clone();
    let signal_lanes = lanes.clone();
    let shutdown = eoka_server::shutdown::signal()?;
    tokio::spawn(async move {
        let name = shutdown.await;
        eprintln!("[eoka-mcp] received {name}");
        let _closed = cleanup_browser(&signal_engine, &signal_lanes).await;
        std::process::exit(0);
    });

    let service = server.listen(rmcp::transport::stdio()).await?;
    service.waiting().await?;

    eprintln!("[eoka-mcp] MCP connection closed, cleaning up.");
    let _closed = cleanup_browser(&engine, &lanes).await;
    Ok(())
}

fn not_open(code: DetailCode, what: &str) -> eoka_protocol::sidecar::ServerError {
    eoka_protocol::sidecar::ServerError::coded(code, format!("No {what} open. Use navigate first."))
}
