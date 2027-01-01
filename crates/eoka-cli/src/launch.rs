use crate::cli::{ApiAction, Cli, Command};
use eoka_protocol::launch_spec::{self, LaunchSpec};
use serde_json::Value;
use std::time::{Duration, Instant};

const SESSION_CHROME_LIMIT: Duration = Duration::from_millis(500);

pub(crate) async fn resolve_launch_spec(cli: &Cli) -> Result<LaunchSpec, String> {
    if cli.auto_solve_cloudflare && (cli.cdp.is_some() || cli.auto_connect) {
        return Err(
            "--auto-solve-cloudflare needs a browser eoka launches, not --cdp/--auto-connect"
                .into(),
        );
    }
    if launch_spec::finds_chrome_itself(cli.cdp.as_deref(), cli.auto_connect) {
        if !cli.daemon && !uses_a_browser(cli.command.as_ref()) {
            return Ok(LaunchSpec::Reuse);
        }
        if let Some(status) = eoka_sdk::session_status(&cli.session).await {
            let ports = launch_spec::AUTO_CONNECT_PORTS;
            if let Some(connected) = chrome_of_session(&status, ports, SESSION_CHROME_LIMIT) {
                return Ok(connected);
            }
        }
        let (_port, ws_url) = launch_spec::auto_connect()?;
        return Ok(LaunchSpec::Connect { ws_url });
    }
    if let Some(spec) = &cli.cdp {
        if !cli.daemon && needs_no_chrome(cli.command.as_ref()) {
            return Ok(LaunchSpec::Reuse);
        }
        if let Some(connected) = take_remembered(cli, spec).await {
            return Ok(connected);
        }
        let ws_url = launch_spec::resolve_cdp_spec(spec)?;
        return Ok(LaunchSpec::Connect { ws_url });
    }
    if !cli.daemon
        && !cli.headed
        && !cli.headless
        && cli.from_profile.is_none()
        && cli.clone_state_from.is_none()
        && !cli.no_stealth
        && cli.proxy.is_none()
        && cli.proxy_file.is_none()
        && !cli.no_js
        && cli.js_allow.is_empty()
        && cli.js_block.is_empty()
        && !cli.persist
        && !cli.geo_align
        && (!cli.no_sandbox || eoka_protocol::env::no_sandbox())
        && !cli.auto_solve_cloudflare
    {
        return Ok(LaunchSpec::Reuse);
    }
    Ok(LaunchSpec::Launch {
        headless: !cli.headed,
        from_profile: cli
            .from_profile
            .as_deref()
            .map(resolve_profile_spec)
            .transpose()?,
        clone_state_from: cli.clone_state_from.clone(),
        no_stealth: cli.no_stealth,
        proxy: if cli.proxy_stdin {
            Some(read_proxy_from_stdin()?)
        } else {
            launch_spec::resolve_proxy_spec(cli.proxy.as_deref(), cli.proxy_file.as_deref())?
        },
        proxy_pool: if cli.proxy_stdin {
            Vec::new()
        } else {
            launch_spec::resolve_proxy_pool(cli.proxy.as_deref(), cli.proxy_file.as_deref())?
        },
        no_js: cli.no_js,
        js_allow: cli.js_allow.clone(),
        js_block: cli.js_block.clone(),
        persist: cli.persist,
        geo_align: cli.geo_align,
        auto_solve_cloudflare: cli.auto_solve_cloudflare,
        sandbox: !cli.no_sandbox,
    })
}

fn remembered_path(session: &str) -> std::path::PathBuf {
    eoka_sdk::session::pid_path(session).with_extension("cdp")
}

async fn take_remembered(cli: &Cli, port: &str) -> Option<LaunchSpec> {
    let asks_chrome = matches!(cli.command, Some(Command::Doctor | Command::CdpUrl { .. }));
    if cli.daemon || asks_chrome || port.trim().parse::<u16>().is_err() {
        return None;
    }
    let path = remembered_path(&cli.session);
    let known = std::fs::read_to_string(&path).ok()?;
    if uses_a_browser(cli.command.as_ref()) {
        std::fs::remove_file(&path).ok()?;
    }
    let status = eoka_sdk::session_status(&cli.session).await?;
    remembered(&known, port.trim(), &status)
}

fn remembered(known: &str, port: &str, status: &Value) -> Option<LaunchSpec> {
    if status["chromeLost"] == true {
        return None;
    }
    let ws_url = known.strip_prefix(port)?.strip_prefix('\n')?.to_owned();
    let running = serde_json::from_value(status["settingFingerprints"].clone()).ok()?;
    let connected = LaunchSpec::Connect { ws_url };
    connected
        .conflicting_setting(&running)
        .is_none()
        .then_some(connected)
}

pub(crate) fn remember_chrome(cli: &Cli, spec: &LaunchSpec) {
    let port = cli.cdp.as_deref().map(str::trim);
    let port = port.filter(|port| port.parse::<u16>().is_ok());
    if let (Some(port), LaunchSpec::Connect { ws_url }) = (port, spec) {
        let _ = std::fs::write(remembered_path(&cli.session), format!("{port}\n{ws_url}"));
    }
}

fn uses_a_browser(command: Option<&Command>) -> bool {
    !matches!(
        command,
        None | Some(
            Command::Status
                | Command::Kill
                | Command::Sessions
                | Command::Update(_)
                | Command::Skill { .. }
                | Command::Tools { .. }
                | Command::Api {
                    action: ApiAction::List(_) | ApiAction::Export(_)
                }
        )
    )
}

fn needs_no_chrome(command: Option<&Command>) -> bool {
    matches!(
        command,
        Some(Command::Status | Command::Kill | Command::Close | Command::Sessions)
    )
}

fn chrome_of_session(
    status: &Value,
    ports: impl IntoIterator<Item = u16>,
    limit: Duration,
) -> Option<LaunchSpec> {
    let running = serde_json::from_value(status["settingFingerprints"].clone()).ok()?;
    let (sender, answers) = std::sync::mpsc::channel();
    for port in ports {
        let sender = sender.clone();
        std::thread::spawn(move || {
            if let Ok(ws_url) = eoka::cdp::discover_browser_ws("127.0.0.1", port) {
                let _ = sender.send(LaunchSpec::Connect { ws_url });
            }
        });
    }
    drop(sender);
    let deadline = Instant::now() + limit;
    std::iter::from_fn(|| {
        answers
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
    })
    .find(|chrome| chrome.conflicting_setting(&running).is_none())
}

fn read_proxy_from_stdin() -> Result<String, String> {
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|error| format!("Failed to read proxy from stdin: {error}"))?;
    let proxy = line.trim();
    if proxy.is_empty() {
        return Err("--proxy-stdin received no proxy".into());
    }
    Ok(proxy.to_owned())
}

fn resolve_profile_spec(spec: &str) -> Result<std::path::PathBuf, String> {
    if spec == "auto" {
        return eoka_server::engine::profile::default_profile_dir()
            .ok_or_else(|| "Could not autodetect Chrome profile dir".to_string());
    }
    let p = std::path::PathBuf::from(spec);
    if !p.exists() {
        return Err(format!("Profile path does not exist: {}", p.display()));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const PATIENCE: Duration = Duration::from_secs(30);

    fn port_answering(id: Option<&'static str>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut silent = Vec::new();
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 1024]);
                let Some(id) = id else {
                    silent.push(stream);
                    continue;
                };
                let body =
                    format!(r#"{{"webSocketDebuggerUrl":"ws://localhost/devtools/browser/{id}"}}"#);
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        port
    }

    fn url(port: u16, id: &str) -> String {
        format!("ws://127.0.0.1:{port}/devtools/browser/{id}")
    }

    fn status_of(spec: &LaunchSpec) -> Value {
        serde_json::json!({"settingFingerprints": spec.setting_fingerprints()})
    }

    fn status_connected_to(ws_url: String) -> Value {
        status_of(&LaunchSpec::Connect { ws_url })
    }

    fn found(status: &Value, ports: &[u16]) -> Option<String> {
        match chrome_of_session(status, ports.iter().copied(), PATIENCE) {
            Some(LaunchSpec::Connect { ws_url }) => Some(ws_url),
            _ => None,
        }
    }

    #[test]
    fn a_running_session_finds_its_chrome_past_silent_ports_and_other_chromes() {
        let silent = port_answering(None);
        let other = port_answering(Some("other"));
        let mine = port_answering(Some("mine"));
        let status = status_connected_to(url(mine, "mine"));
        let started = Instant::now();
        assert_eq!(
            found(&status, &[silent, other, mine]),
            Some(url(mine, "mine"))
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_restarted_chrome_is_not_the_chrome_of_the_session() {
        let port = port_answering(Some("restarted"));
        let status = status_connected_to(url(port, "before"));
        assert_eq!(found(&status, &[port]), None);
    }

    #[test]
    fn a_session_that_launched_its_chrome_matches_no_running_chrome() {
        let port = port_answering(Some("running"));
        assert_eq!(found(&status_of(&LaunchSpec::launch(true)), &[port]), None);
        assert_eq!(found(&serde_json::json!({}), &[port]), None);
    }

    #[test]
    fn the_remembered_chrome_is_used_only_for_its_port_and_session() {
        let mine = url(9222, "mine");
        let known = format!("9222\n{mine}");
        let status = status_connected_to(mine.clone());
        let used = |port: &str, status: &Value| match remembered(&known, port, status) {
            Some(LaunchSpec::Connect { ws_url }) => Some(ws_url),
            _ => None,
        };
        assert_eq!(used("9222", &status), Some(mine));
        assert_eq!(used("922", &status), None);
        assert_eq!(used("9223", &status), None);
        let other = status_connected_to(url(9222, "other"));
        assert_eq!(used("9222", &other), None);
        assert_eq!(used("9222", &serde_json::json!({})), None);
    }
}
