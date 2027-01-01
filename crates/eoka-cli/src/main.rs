mod batch;
mod captcha_cmd;
mod cli;
#[cfg(feature = "tack")]
mod code;
mod command_request;
mod daemon;
mod download_cmd;
#[cfg(test)]
mod help_coverage;
mod help_sections;
mod launch;
mod output;
mod script;
mod sessions;
mod skill;
#[cfg(test)]
mod skill_examples;
mod update;

use cli::{ApiAction, CaptchaAction, Cli, Command, ToolsAction};
#[cfg(feature = "tack")]
use eoka_protocol::OperationCapability;
use eoka_protocol::{LaunchSpec, Response, ResponseMeta, ToolManifestEntry};
use eoka_sdk::session;
#[cfg(feature = "tack")]
use eoka_tack::EokaToolFilter;
use serde_json::{json, Value};

fn parse_arguments() -> Cli {
    use clap::FromArgMatches;
    match help_sections::command()
        .try_get_matches()
        .and_then(|matches| Cli::from_arg_matches(&matches))
    {
        Ok(cli) => cli,
        Err(error) => {
            let wants_json =
                std::env::args().any(|argument| argument == "--agent" || argument == "--json");
            let shown = matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp
                    | clap::error::ErrorKind::DisplayVersion
                    | clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            );
            if wants_json && !shown {
                command_request::report_usage_errors_as_json(true);
                command_request::usage_error(error.render().to_string().trim_end());
            }
            error.exit()
        }
    }
}

#[tokio::main]
async fn main() {
    if let Some(directory) = eoka_server::engine::shared_chrome::host_directory_argument() {
        if let Err(error) = eoka_server::engine::shared_chrome::run_host(&directory).await {
            eprintln!("[eoka] shared Chrome: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Ok(program) = std::env::current_exe() {
        eoka_server::engine::shared_chrome::host_from(program.clone());
        eoka_sdk::serve_daemons_from(program);
    }
    let cli = parse_arguments();
    let agent_mode = cli.agent;
    let json_mode = cli.json || agent_mode;
    command_request::report_usage_errors_as_json(json_mode);
    let spec = launch::resolve_launch_spec(&cli).await;
    if cli.daemon {
        let spec = spec.unwrap_or_else(|e| {
            eprintln!("[eoka] {e}");
            std::process::exit(1);
        });
        if let Err(e) = daemon::run(
            &cli.session,
            spec,
            daemon::idle_timeout(),
            eoka_server::rest::Rest::default(),
        )
        .await
        {
            eprintln!("[eoka] daemon error: {e}");
            std::process::exit(1);
        }
        return;
    }
    let spec = match spec {
        Ok(s) => s,
        Err(e) => {
            let response = Response::err(e);
            if json_mode {
                output::print_response(&response, true);
            } else if let Some(error) = response.error {
                eprintln!("Error: {error}");
            }
            std::process::exit(1);
        }
    };
    let session = cli.session.as_str();

    let Some(command) = &cli.command else {
        if let Err(e) = help_sections::command().print_help() {
            eprintln!("Error: failed to print help: {e}");
            std::process::exit(1);
        }
        println!();
        return;
    };
    let meta = |cmd: &str| response_meta(session, cmd);
    match command {
        Command::Sessions => {
            sessions::print_sessions(json_mode).await;
            return;
        }
        Command::Captcha {
            action: CaptchaAction::Solve(args),
        } => {
            let response = captcha_cmd::solve_captcha_command(args, session, spec)
                .await
                .unwrap_or_else(Response::err)
                .with_meta(meta("captcha_solve"));
            return finish(&response, json_mode);
        }
        Command::Status => {
            let status = sessions::status(session).await;
            if json_mode {
                output::print_response(&Response::ok(status).with_meta(meta("status")), true);
            } else {
                print!("{}", sessions::status_text(&status));
            }
            return;
        }
        Command::Doctor => {
            let response = doctor_response(session, &spec).await;
            return finish(&response, json_mode);
        }
        Command::Update(args) => {
            let response = update::run(args).await.with_meta(meta("update"));
            return finish(&response, json_mode);
        }
        Command::Skill { action } => {
            let response = skill::run(action).with_meta(meta("skill"));
            return finish(&response, json_mode);
        }
        Command::Kill => {
            return report(
                eoka_sdk::kill_daemon(session),
                json_mode,
                meta("kill"),
                |killed| json!({"killed": killed, "session": session}),
                |killed| match killed {
                    true => format!("Daemon killed (session={session})"),
                    false => format!("No daemon running (session={session})"),
                },
            )
        }
        Command::CdpUrl { port } => {
            let url = match (port, spec) {
                (Some(port), _) => eoka::cdp::discover_browser_ws("127.0.0.1", *port)
                    .map_err(|error| error.to_string()),
                (None, LaunchSpec::Connect { ws_url }) => Ok(ws_url),
                (None, _) => eoka_protocol::launch_spec::auto_connect().map(|(_, url)| url),
            };
            return report(
                url,
                json_mode,
                meta("cdp_url"),
                |url| json!(url),
                String::clone,
            );
        }
        #[cfg(not(feature = "tack"))]
        Command::Tack { raw_json, .. } => {
            let response = Response::err_detail(
                eoka_protocol::ErrorDetail::new(
                    "feature_unavailable",
                    eoka_server::features::unavailable_message("tack"),
                )
                .retryable(false),
            )
            .with_meta(meta("tack"));
            return finish(&response, json_mode || *raw_json);
        }
        #[cfg(feature = "tack")]
        Command::Tack {
            code,
            file,
            timeout_ms,
            raw_json,
            all_tools,
            capabilities,
        } => {
            let response = match tack_filter(*all_tools, capabilities) {
                Ok(filter) => code::run_code_command(
                    session,
                    spec,
                    code.as_deref(),
                    file.as_deref(),
                    *timeout_ms,
                    *raw_json,
                    filter,
                )
                .await
                .unwrap_or_else(Response::err),
                Err(error) => Response::err(error),
            }
            .with_meta(meta("tack"));
            return finish(&response, json_mode || *raw_json);
        }
        Command::Tools {
            action: ToolsAction::Manifest { all },
        } => {
            print_tools_manifest(*all, json_mode);
            return;
        }
        Command::Batch { input, file, bail } => {
            let response =
                batch::run_batch(session, spec, input.as_deref(), file.as_deref(), *bail)
                    .await
                    .unwrap_or_else(Response::err)
                    .with_meta(meta("batch"));
            return finish(&response, json_mode);
        }
        Command::Script { action } => {
            let code = script::run(
                action,
                session,
                spec,
                json_mode,
                agent_mode && !cli.json,
                meta("script"),
            )
            .await;
            std::process::exit(code);
        }
        Command::Api {
            action: ApiAction::List(args),
        } => {
            let list = eoka_server::api::library::list(args.url.as_deref());
            return finish(
                &Response::ok(json!(list)).with_meta(meta("api_list")),
                json_mode,
            );
        }
        Command::Api {
            action: ApiAction::Export(args),
        } => {
            let response = match eoka_server::api::export(&args.name, args.format) {
                Ok(text) => Response::ok(json!(eoka_protocol::ApiExport { text })),
                Err(message) => Response::err_detail(
                    eoka_protocol::ErrorDetail::new("api_invalid", message).retryable(false),
                ),
            };
            return finish(&response.with_meta(meta("api_export")), json_mode);
        }
        Command::Download(args) => {
            let response =
                download_cmd::run(args, session, spec, json_mode, cli.operation_id.clone())
                    .await
                    .with_meta(meta("download"));
            return finish(&response, json_mode);
        }
        _ => {}
    }

    let expect = cli.expect.as_deref().map(|raw| {
        serde_json::from_str(raw).unwrap_or_else(|error| {
            command_request::usage_error(format!("Invalid --expect: {error}"))
        })
    });
    let piece = match command {
        Command::Snapshot(snapshot) => snapshot_piece(snapshot, &cli),
        _ => None,
    };
    let request = command_request::with_action_settings(
        command_request::command_to_request(command),
        eoka_protocol::ActionSettings {
            operation_id: cli.operation_id.clone(),
            expect,
            timeout_ms: cli.action_timeout_ms,
        },
    );
    let request_cmd = request.cmd();
    let filtered =
        matches!(&request, eoka_protocol::Request::AgentObserve(args) if args.filtered());

    let observe_after = agent_mode && !cli.json && request_cmd == "open";
    let response = eoka_sdk::send_command(session, request, spec.clone())
        .await
        .unwrap_or_else(|error| Response::err(error.to_string()))
        .with_meta(meta(request_cmd));
    if response.ok && !matches!(command, Command::Close) {
        launch::remember_chrome(&cli, &spec);
    }

    if observe_after && response.ok {
        if let Some(text) = opened_text(session, spec, &response).await {
            print!("{text}");
            return;
        }
    }

    let response = match piece {
        Some((offset, max_chars)) => cut_text(response, offset, max_chars),
        None => response,
    };
    match agent_text(request_cmd, &response, filtered).filter(|_| !cli.json) {
        Some(text) => print!("{text}"),
        None => output::print_response(&response, json_mode),
    }

    if response.exit_code() != 0 {
        std::process::exit(response.exit_code());
    }
    if matches!(command, Command::Close) {
        let _ = eoka_sdk::kill_daemon(session);
    }
}

async fn opened_text(session: &str, spec: LaunchSpec, response: &Response) -> Option<String> {
    let record = serde_json::from_value(response.data.clone()?).ok()?;
    let observed: Result<eoka_protocol::AgentObservation, String> = match eoka_sdk::send_command(
        session,
        eoka_protocol::Request::AgentObserve(eoka_protocol::AgentObserveArgs::default()),
        spec,
    )
    .await
    {
        Ok(observed) if observed.ok => observed
            .data
            .and_then(|data| serde_json::from_value(data).ok())
            .ok_or_else(|| "unreadable page state".to_owned()),
        Ok(observed) => Err(observed.error.unwrap_or_default()),
        Err(error) => Err(error.to_string()),
    };
    let session = eoka_protocol::shell_word(session);
    let run = format!("run: eoka --agent --session {session} script run NAME --param NAME=VALUE");
    let call = format!("call: eoka --agent --session {session} api call API ENDPOINT NAME=VALUE");
    Some(eoka_server::opened_text(record, observed, &run, &call))
}

fn snapshot_piece(snapshot: &cli::SnapshotCli, cli: &Cli) -> Option<(usize, usize)> {
    let paged = snapshot.offset.is_some() || snapshot.max_chars.is_some();
    if cli.json {
        if paged {
            command_request::usage_error(
                "--offset and --max-chars page the text form; --json prints the whole tree",
            );
        }
        return None;
    }
    (paged || cli.agent).then(|| {
        (
            snapshot.offset.unwrap_or_default(),
            snapshot
                .max_chars
                .unwrap_or_else(|| eoka_protocol::ReadArgs::default().max_chars),
        )
    })
}

fn cut_text(mut response: Response, offset: usize, max_chars: usize) -> Response {
    if let Some(Value::String(text)) = response.data.as_mut().filter(|_| response.ok) {
        *text = eoka_server::extract::Piece::of(text, offset, max_chars).into_text();
    }
    response
}

fn agent_text(cmd: &str, response: &Response, filtered: bool) -> Option<String> {
    match (cmd, &response.data) {
        ("snapshot", Some(Value::String(tree))) if response.ok => Some(format!("{tree}\n")),
        _ => eoka_protocol::agent_text(cmd, response, filtered),
    }
}

fn finish(response: &Response, json_mode: bool) {
    output::print_response(response, json_mode);
    if !response.ok {
        std::process::exit(1);
    }
}

fn report<T, E: std::fmt::Display>(
    result: Result<T, E>,
    json_mode: bool,
    meta: ResponseMeta,
    data: impl FnOnce(&T) -> Value,
    text: impl FnOnce(&T) -> String,
) {
    match &result {
        Ok(value) if !json_mode => println!("{}", text(value)),
        Err(error) if !json_mode => eprintln!("Error: {error}"),
        Ok(value) => output::print_response(&Response::ok(data(value)).with_meta(meta), true),
        Err(error) => {
            output::print_response(&Response::err(error.to_string()).with_meta(meta), true);
        }
    }
    if result.is_err() {
        std::process::exit(1);
    }
}

fn response_meta(session: &str, cmd: &str) -> ResponseMeta {
    ResponseMeta {
        session: Some(session.to_string()),
        cmd: Some(cmd.to_string()),
        socket: Some(session::socket_path(session).to_string_lossy().to_string()),
        log: Some(session::log_path(session).to_string_lossy().to_string()),
    }
}

#[cfg(feature = "tack")]
fn tack_filter(all_tools: bool, capabilities: &[String]) -> Result<EokaToolFilter, String> {
    if all_tools {
        return Ok(EokaToolFilter::all_non_lifecycle());
    }
    let mut filter = EokaToolFilter::default_agent();
    for capability in capabilities {
        let parsed = OperationCapability::parse(capability).ok_or_else(|| {
            format!(
                "Unknown capability '{capability}'. Use navigation, observation, interaction, javascript, browser-state, tabs, spa, wasm, network, policy, media, or captcha."
            )
        })?;
        filter = filter.include_capability(parsed);
    }
    Ok(filter)
}

async fn doctor_response(session: &str, spec: &LaunchSpec) -> Response {
    let daemon = sessions::hello(session).await;
    let socket = session::socket_path(session);
    let pid = session::pid_path(session);
    let log = session::log_path(session);
    let cdp = match spec {
        LaunchSpec::Reuse => json!({"mode":"reuse"}),
        LaunchSpec::Connect { ws_url } => json!({
            "mode": "connect",
            "ws_url": ws_url,
        }),
        LaunchSpec::Launch { headless, .. } => json!({
            "mode": "launch",
            "headless": headless,
        }),
    };
    let chrome_9222 = eoka::cdp::discover_browser_ws("127.0.0.1", 9222).ok();
    Response::ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "daemon": daemon,
        "session": session,
        "runtime_dir": socket.parent().map(|path| path.to_string_lossy().to_string()),
        "socket": socket.to_string_lossy(),
        "socket_exists": socket.exists(),
        "daemon_running": eoka_sdk::is_daemon_running(session),
        "pid_file": pid.to_string_lossy(),
        "pid_file_exists": pid.exists(),
        "log": log.to_string_lossy(),
        "log_exists": log.exists(),
        "launch": cdp,
        "chrome_9222": chrome_9222,
        "tack_runtime": cfg!(feature = "tack").then_some("quickjs"),
        "tools": {
            "default": built_manifest(false).len(),
            "including_opt_in": built_manifest(true).len(),
        }
    }))
    .with_meta(response_meta(session, "doctor"))
}

fn built_manifest(include_opt_in: bool) -> Vec<ToolManifestEntry> {
    eoka_protocol::exposed_operations(include_opt_in)
        .filter(|operation| eoka_server::features::operation_built(operation))
        .map(|operation| eoka_protocol::manifest_entry_for_operation("eoka", operation))
        .collect()
}

fn print_tools_manifest(include_opt_in: bool, json_mode: bool) {
    let manifest = built_manifest(include_opt_in);
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "tools": manifest })).unwrap_or_default()
        );
        return;
    }
    for tool in manifest {
        println!("{}\t{}", tool.path, tool.description);
    }
}
