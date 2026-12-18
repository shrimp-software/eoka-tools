mod http;
mod relay;
mod token;
mod tunnel;

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::Context;

use crate::mcp::EokaServer;

const DEFAULT_PORT: u16 = 7717;
const IDLE_LIMIT: Duration = Duration::from_mins(15);
const UNPROXIED_LOOPBACK_OFF: &str = "--proxy-bypass-list=<-loopback>";

pub const USAGE: &str = "Usage: eoka-mcp home [--new-token] [--no-tunnel] [--port PORT]\n\n\
Serves this machine's browser to remote agents over MCP.\n\
Starts an HTTP MCP server on 127.0.0.1:7717 that answers only requests carrying\n\
its token, publishes it through Tailscale Funnel or a Cloudflare quick tunnel,\n\
and prints the line that adds it to Claude Code. The browser keeps its own\n\
profile and cannot reach this machine or its local network.\n\n\
  --new-token   Replace the token: the old one stops working\n\
  --no-tunnel   Publish http://127.0.0.1:7717 with a tunnel of your own\n\
  --port PORT   Serve on another loopback port\n";

pub struct Options {
    pub new_token: bool,
    pub tunnel: bool,
    pub port: u16,
}

impl Options {
    pub fn parse(arguments: &[String]) -> Option<Self> {
        let mut options = Self {
            new_token: false,
            tunnel: true,
            port: DEFAULT_PORT,
        };
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--new-token" => options.new_token = true,
                "--no-tunnel" => options.tunnel = false,
                "--port" => options.port = arguments.next()?.parse().ok()?,
                _ => return None,
            }
        }
        Some(options)
    }
}

pub fn run(options: &Options) -> anyhow::Result<()> {
    let loopback = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let relay = std::net::TcpListener::bind(loopback(0))?;
    let port = options.port;
    let mcp = std::net::TcpListener::bind(loopback(port)).with_context(|| {
        format!("port {port} is taken: is another `eoka-mcp home` already running?")
    })?;
    relay.set_nonblocking(true)?;
    mcp.set_nonblocking(true)?;
    let proxy = format!("socks5://{}", relay.local_addr()?);
    let chrome_arguments = std::env::var(eoka_protocol::env::CHROME_ARGS)
        .ok()
        .filter(|given| !given.is_empty())
        .map_or_else(
            || UNPROXIED_LOOPBACK_OFF.to_owned(),
            |given| format!("{given}:{UNPROXIED_LOOPBACK_OFF}"),
        );
    std::env::set_var(eoka_protocol::env::CHROME_ARGS, chrome_arguments);
    let token = token::Token::load_or_create(&token::path()?, options.new_token)?;

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(serve(relay, mcp, proxy, token, options.tunnel))
}

async fn serve(
    relay: std::net::TcpListener,
    mcp: std::net::TcpListener,
    proxy: String,
    token: token::Token,
    with_tunnel: bool,
) -> anyhow::Result<()> {
    let port = mcp.local_addr()?.port();
    crate::mcp::confine_files()?;
    let server = EokaServer::home(proxy);
    tokio::spawn(relay::serve(tokio::net::TcpListener::from_std(relay)?));
    tokio::spawn(http::serve(
        tokio::net::TcpListener::from_std(mcp)?,
        token.clone(),
        server.clone(),
    ));
    tokio::spawn(close_when_idle(server.clone()));

    let mut tunnel = if with_tunnel {
        Some(tunnel::Tunnel::open(port).await?)
    } else {
        None
    };
    let url = tunnel.as_ref().map_or_else(
        || format!("http://127.0.0.1:{port}"),
        |tunnel| tunnel.url.clone(),
    );
    println!(
        "eoka home is serving this machine's browser at {url}{}",
        http::PATH
    );
    if let Some(tunnel) = &tunnel {
        println!("{}", tunnel.note);
    }
    println!(
        "\nAdd it to Claude Code:\n  claude mcp add --transport http eoka-home {url}{} --header \"Authorization: Bearer {}\"\n",
        http::PATH,
        token.reveal()
    );
    println!(
        "Anyone holding this token can drive the browser. Restart with --new-token to revoke it."
    );

    let reason = match &mut tunnel {
        Some(tunnel) => {
            tokio::select! {
                name = crate::mcp::shutdown_signal()? => name,
                () = tunnel.closed() => "the tunnel closing",
            }
        }
        None => crate::mcp::shutdown_signal()?.await,
    };
    eprintln!("[eoka home] stopping on {reason}");
    server.close_browser().await;
    Ok(())
}

async fn close_when_idle(server: EokaServer) {
    let mut tick = tokio::time::interval(Duration::from_mins(1));
    loop {
        tick.tick().await;
        server.close_browser_if_idle(IDLE_LIMIT).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_arguments_are_refused() {
        let parse = |arguments: &[&str]| {
            Options::parse(
                &arguments
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
            )
        };
        assert!(parse(&[]).is_some_and(|options| options.tunnel && !options.new_token));
        assert!(parse(&["--new-token", "--no-tunnel"])
            .is_some_and(|options| !options.tunnel && options.new_token));
        assert!(parse(&["--port", "8123"]).is_some_and(|options| options.port == 8123));
        assert!(parse(&["--port"]).is_none());
        assert!(parse(&["--port", "home"]).is_none());
        assert!(parse(&["--tunnel"]).is_none());
    }
}
