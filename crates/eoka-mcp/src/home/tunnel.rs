use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

const START_LIMIT: Duration = Duration::from_mins(1);

#[derive(Clone, Copy)]
struct Provider {
    program: &'static str,
    probe: &'static [&'static str],
    host_suffix: &'static str,
    note: &'static str,
}

const TAILSCALE: Provider = Provider {
    program: "tailscale",
    probe: &["status"],
    host_suffix: ".ts.net",
    note: "Tailscale Funnel: this address stays the same across restarts.",
};

const CLOUDFLARE: Provider = Provider {
    program: "cloudflared",
    probe: &["--version"],
    host_suffix: ".trycloudflare.com",
    note: "Cloudflare quick tunnel: this address changes every start, and Cloudflare can read the traffic.",
};

pub struct Tunnel {
    pub url: String,
    pub note: &'static str,
    child: Child,
}

impl Tunnel {
    pub async fn open(port: u16) -> anyhow::Result<Self> {
        let provider = if available(TAILSCALE).await {
            TAILSCALE
        } else if available(CLOUDFLARE).await {
            CLOUDFLARE
        } else {
            anyhow::bail!(
                "no tunnel program found. Install cloudflared (no account needed) or Tailscale, or pass --no-tunnel and publish http://127.0.0.1:{port} yourself."
            );
        };
        let origin = format!("http://127.0.0.1:{port}");
        let mut command = Command::new(provider.program);
        if provider.program == TAILSCALE.program {
            command.args(["funnel", &port.to_string()]);
        } else {
            command.args(["tunnel", "--no-autoupdate", "--url", &origin]);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let (lines, mut seen) = mpsc::unbounded_channel();
        if let Some(stdout) = child.stdout.take() {
            tokio::spawn(forward(stdout, lines.clone()));
        }
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(forward(stderr, lines));
        }
        let mut output = Vec::new();
        let url = tokio::time::timeout(START_LIMIT, async {
            while let Some(line) = seen.recv().await {
                if let Some(url) = public_url(&line, provider.host_suffix) {
                    return Some(url);
                }
                output.push(line);
            }
            None
        })
        .await
        .ok()
        .flatten();
        let Some(url) = url else {
            anyhow::bail!(
                "{} did not report a public address:\n{}",
                provider.program,
                output.join("\n")
            );
        };
        tokio::spawn(async move { while seen.recv().await.is_some() {} });
        Ok(Self {
            url,
            note: provider.note,
            child,
        })
    }

    pub async fn closed(&mut self) {
        let _ = self.child.wait().await;
    }
}

async fn available(provider: Provider) -> bool {
    Command::new(provider.program)
        .args(provider.probe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .is_ok_and(|status| status.success())
}

async fn forward(stream: impl AsyncRead + Unpin, lines: mpsc::UnboundedSender<String>) {
    let mut reader = BufReader::new(stream).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        if lines.send(line).is_err() {
            break;
        }
    }
}

fn public_url(line: &str, host_suffix: &str) -> Option<String> {
    line.split(|character: char| character.is_whitespace() || character == '|')
        .filter_map(|word| word.strip_prefix("https://"))
        .map(|rest| rest.split('/').next().unwrap_or(rest))
        .find(|host| host.ends_with(host_suffix))
        .map(|host| format!("https://{host}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_public_address_is_read_from_each_tunnel_programs_output() {
        assert_eq!(
            public_url(
                "2026-12-10T05:00:00Z INF |  https://quiet-river-1234.trycloudflare.com   |",
                CLOUDFLARE.host_suffix
            )
            .as_deref(),
            Some("https://quiet-river-1234.trycloudflare.com")
        );
        assert_eq!(
            public_url("https://desk.tail1234.ts.net/", TAILSCALE.host_suffix).as_deref(),
            Some("https://desk.tail1234.ts.net")
        );
        assert_eq!(
            public_url(
                "By using it you accept https://www.cloudflare.com/website-terms/",
                CLOUDFLARE.host_suffix
            ),
            None
        );
    }
}
