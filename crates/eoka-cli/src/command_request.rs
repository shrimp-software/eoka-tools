mod network;

use crate::cli::{
    ApiAction, CaptchaAction, Command, JsAction, LiveAction, MouseButtonPress, RecordingAction,
    TabAction, WasmAction,
};
use eoka_protocol::{
    ActionCommandArgs, ActionSettings, MouseButton, MouseButtonArgs, Request, ScriptArgs,
};
use network::network_action_to_request;

const STEP_SHAPES: &str = r#"A step is {"action":{"kind":"click","target":"text:Submit"},"expect":{...}}. target is a ref from view, text:..., css:... or id:....
expect is one of: {"kind":"url","value":"/done","contains":true}, {"kind":"visible","target":"css:#id"}, {"kind":"text","target":"css:#id","value":"Saved"}, {"kind":"value","target":"css:#id","value":"x"}.
fill, select and clicks on checkboxes and radios verify themselves and need no expect. To act without verifying, leave expect out and add "mode":"explore"."#;

static JSON_ERRORS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn report_usage_errors_as_json(json: bool) {
    JSON_ERRORS.store(json, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn usage_error(message: impl std::fmt::Display) -> ! {
    if JSON_ERRORS.load(std::sync::atomic::Ordering::Relaxed) {
        let detail = eoka_protocol::ErrorDetail::coded(
            eoka_protocol::DetailCode::InvalidInput,
            message.to_string(),
        );
        crate::output::print_response(&eoka_protocol::Response::err_detail(detail), true);
    } else {
        eprintln!("{message}");
    }
    std::process::exit(2)
}

fn mouse_button(press: MouseButtonPress) -> MouseButtonArgs {
    let button: MouseButton = serde_json::from_value(serde_json::Value::String(press.button))
        .unwrap_or_else(|error| usage_error(format!("Error: invalid mouse button: {error}")));
    MouseButtonArgs {
        button,
        ..press.position
    }
}

fn parse_script_arguments(raw: &str) -> Vec<serde_json::Value> {
    serde_json::from_str(raw)
        .unwrap_or_else(|error| usage_error(format!("Invalid --args: {error}")))
}

fn parse_headers_json(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw)
        .unwrap_or_else(|error| usage_error(format!("Error: invalid --headers JSON: {error}")))
}

fn absolute_path(path: String) -> String {
    std::path::absolute(&path)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or(path)
}

pub(crate) fn with_action_settings(request: Request, settings: ActionSettings) -> Request {
    let mut request = request;
    match &mut request {
        Request::AgentStep(args) => {
            if settings.operation_id.is_some() {
                args.operation_id = settings.operation_id;
            }
            if settings.expect.is_some() {
                args.expect = settings.expect;
            }
            if let Some(timeout) = settings.timeout_ms {
                args.action_timeout_ms = Some(timeout);
            }
        }
        Request::Click(args) => args.element.operation = settings,
        Request::DblClick(args) | Request::Hover(args) => args.operation = settings,
        Request::Fill(args) => args.operation = settings,
        Request::Open(args) => args.operation = settings,
        Request::Wait(args) => {
            if settings.operation_id.is_some() {
                usage_error("wait does not take --operation-id");
            }
            args.expect = settings.expect;
            if args.timeout.is_none() {
                args.timeout = settings.timeout_ms;
            }
        }
        Request::Select(args) => args.operation = settings,
        Request::Key(args) => args.operation = settings,
        Request::Back(_) | Request::Forward(_) | Request::Reload => {
            return Request::ActionCommand(ActionCommandArgs {
                operation_id: settings
                    .operation_id
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                command: request.cmd().into(),
                arguments: serde_json::json!({"expect":settings.expect,"timeout_ms":settings.timeout_ms}),
            });
        }
        _ if settings.operation_id.is_some()
            || settings.expect.is_some()
            || settings.timeout_ms.is_some() =>
        {
            usage_error(format!(
                "{} does not take --expect, --operation-id or --action-timeout-ms",
                eoka_protocol::operation_by_cmd(request.cmd()).map_or_else(
                    || request.cmd().to_owned(),
                    eoka_protocol::OperationSpec::cli_command,
                )
            ))
        }
        _ => {}
    }
    request
}

pub(crate) fn command_to_request(cmd: &Command) -> Request {
    match cmd.clone() {
        Command::View(args) => Request::AgentObserve(args),
        Command::Step { request } => {
            Request::AgentStep(serde_json::from_str(&request).unwrap_or_else(|error| {
                usage_error(format!("Invalid step request: {error}\n{STEP_SHAPES}"))
            }))
        }
        Command::Action { request } => Request::ActionPerform(
            serde_json::from_str(&request)
                .unwrap_or_else(|error| usage_error(format!("Invalid action request: {error}"))),
        ),
        Command::Operations { command } => match command {
            crate::cli::OperationCommand::Get(args) => Request::OperationGet(args),
            crate::cli::OperationCommand::List(args) => Request::OperationList(args),
            crate::cli::OperationCommand::Wait(args) => Request::OperationWait(args),
            crate::cli::OperationCommand::Cancel(args) => Request::OperationCancel(args),
        },
        Command::Download(args) => args
            .request()
            .unwrap_or_else(|error| usage_error(format!("Error: {error}"))),
        Command::Open { headers, mut args } => {
            args.headers = headers.as_deref().map(parse_headers_json);
            Request::Open(args)
        }
        Command::Back => Request::Back(Default::default()),
        Command::Forward => Request::Forward(Default::default()),
        Command::Reload => Request::Reload,
        Command::Snapshot(args) => Request::Snapshot(args),
        Command::Screenshot(mut args) => {
            args.output = args.output.map(absolute_path);
            Request::Screenshot(args)
        }
        Command::Recording { action } => match action {
            RecordingAction::Start(mut args) => {
                args.path = absolute_path(args.path);
                Request::RecordingStart(args)
            }
            RecordingAction::Status(args) => Request::RecordingGet(args),
            RecordingAction::Stop(args) => Request::RecordingStop(args),
            RecordingAction::Cancel(args) => Request::RecordingCancel(args),
        },
        Command::Live { action } => match action {
            LiveAction::Start(args) => Request::LiveStart(args),
            LiveAction::Handoff(args) => Request::Handoff(args),
            LiveAction::Wait(args) => Request::HandoffWait(args),
            LiveAction::Stop => Request::LiveStop,
        },
        Command::Emulate(args) => Request::Emulate(args),
        Command::Info => Request::Info,
        Command::Text => Request::Text,
        Command::Read(args) => Request::Read(args),
        Command::Extract(args) => Request::Extract(args),
        Command::Find(args) => Request::Find(args),
        Command::Content => Request::Content,
        Command::Dialog { action } => match action {
            crate::cli::DialogAction::Accept(args) => Request::DialogAccept(args),
            crate::cli::DialogAction::Dismiss => Request::DialogDismiss,
        },
        Command::Captcha {
            action: CaptchaAction::Detect,
        } => Request::CaptchaDetect,
        Command::GetText(args) => Request::GetText(args),
        Command::GetAttribute(args) => Request::GetAttribute(args),
        Command::Exists(args) => Request::Exists(args),
        Command::ClickShadow(args) => Request::ClickShadow(args),
        Command::Click(args) => Request::Click(args),
        Command::DoubleClick(args) => Request::DblClick(args),
        Command::Fill(args) => Request::Fill(args),
        Command::Select(args) => Request::Select(args),
        Command::Hover(args) => Request::Hover(args),
        Command::Key(args) => Request::Key(args),
        Command::MouseDown(press) => Request::MouseDown(mouse_button(press)),
        Command::MouseMove(args) => Request::MouseMove(args),
        Command::MouseUp(press) => Request::MouseUp(mouse_button(press)),
        Command::KeyDown(args) => Request::KeyDown(args),
        Command::KeyUp(args) => Request::KeyUp(args),
        Command::ReleaseAllInputs => Request::ReleaseAllInputs,
        Command::Scroll(args) => Request::Scroll(args),
        Command::Eval {
            args,
            raw,
            code,
            file,
            no_return,
            max_size,
            no_await,
        } => {
            let args = ScriptArgs {
                arguments: parse_script_arguments(&args),
                raw,
                code,
                file: file.as_ref().map(|path| path.to_string_lossy().to_string()),
                max_size,
                no_await,
                function: false,
                json: false,
            };
            if no_return {
                Request::Exec(args)
            } else {
                Request::Eval(args)
            }
        }
        Command::Exec { args, mut script } => {
            script.arguments = parse_script_arguments(&args);
            Request::Exec(script)
        }
        Command::Frames => Request::Frames,
        Command::FrameEval(args) => Request::FrameEval(args),
        Command::Fetch { headers, mut args } => {
            args.headers = headers.as_deref().map(parse_headers_json);
            Request::Fetch(args)
        }
        Command::Cookies => Request::Cookies,
        Command::SetCookie(args) => Request::SetCookie(args),
        Command::DeleteCookie(args) => Request::DeleteCookie(args),
        Command::ClearCookies => Request::ClearCookies,
        Command::Storage(args) => Request::Storage(args),
        Command::SetStorage(args) => Request::SetStorage(args),
        Command::DumpStorage => Request::DumpStorage,
        Command::SaveState(args) => Request::SaveState(args),
        Command::LoadState(args) => Request::LoadState(args),
        Command::Headers(args) => Request::Headers(args),
        Command::Console(args) => Request::Console(args),
        Command::Errors(args) => Request::Errors(args),
        Command::Tab { action } => match action {
            TabAction::List => Request::TabList,
            TabAction::New(args) => Request::TabNew(args),
            TabAction::Switch(args) => Request::TabSwitch(args),
            TabAction::Close(args) => Request::TabClose(args),
            TabAction::Attach(args) => Request::TabAttach(args),
        },
        Command::Wait(args) => Request::Wait(args),
        Command::SpaInfo => Request::SpaInfo,
        Command::SpaNavigate(args) => Request::SpaNavigate(args),
        Command::FakeCamera(args) => Request::FakeCamera(args),
        Command::Wasm { action } => match action {
            WasmAction::Info => Request::WasmInfo,
            WasmAction::Read(args) => Request::WasmRead(args),
            WasmAction::Write(args) => Request::WasmWrite(args),
            WasmAction::Find(args) => Request::WasmFind(args),
        },

        Command::Network { action } => network_action_to_request(action),
        Command::Api { action } => match action {
            ApiAction::Compile(args) => Request::ApiCompile(args),
            ApiAction::Call {
                name,
                endpoint,
                args,
            } => Request::ApiCall(eoka_protocol::ApiCallArgs {
                name,
                endpoint,
                args: api_args(&args),
            }),
            ApiAction::List(args) => Request::ApiList(args),
            ApiAction::Export(args) => Request::ApiExport(args),
        },
        Command::Js { action } => match action {
            JsAction::Mode(args) => Request::JsMode(args),
            JsAction::Allow(args) => Request::JsAllow(args),
            JsAction::Block(args) => Request::JsBlock(args),
            JsAction::Remove(args) => Request::JsRemove(args),
            JsAction::List => Request::JsList,
        },
        Command::Close => Request::Close,
        Command::CloneFrom(args) => Request::CloneFrom(args),
        Command::Captcha {
            action: CaptchaAction::Datadome(args),
        } => Request::CaptchaDatadome(args),
        Command::Captcha {
            action: CaptchaAction::Turnstile(args),
        } => Request::CaptchaTurnstile(args),
        Command::Captcha {
            action: CaptchaAction::Inject(args),
        } => Request::CaptchaInject(args),
        Command::Captcha {
            action: CaptchaAction::Solve(_),
        }
        | Command::Sessions
        | Command::Status
        | Command::Doctor
        | Command::Kill
        | Command::Update(_)
        | Command::Skill { .. }
        | Command::CdpUrl { .. }
        | Command::Batch { .. }
        | Command::Script { .. }
        | Command::Tack { .. }
        | Command::Tools { .. } => {
            unreachable!("main handles this command without a daemon request")
        }
    }
}

#[cfg(test)]
mod tests;

fn api_args(pairs: &[String]) -> serde_json::Map<String, serde_json::Value> {
    pairs
        .iter()
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) if !name.trim().is_empty() => (
                name.trim().to_owned(),
                serde_json::Value::String(value.to_owned()),
            ),
            _ => usage_error(format!("`{pair}` is not NAME=VALUE")),
        })
        .collect()
}
