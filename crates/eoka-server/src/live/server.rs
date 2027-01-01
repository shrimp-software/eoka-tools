use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use super::input::{clean_note, paste_commands, ViewerMessage};
use super::pipeline::{HandBack, ViewerInput};
use super::window::FrameWindow;
use super::{Frame, Shared};

const VIEWER_PAGE: &str = include_str!("viewer.html");
const MAX_HEAD_BYTES: usize = 8 * 1024;
const MAX_CONNECTIONS: usize = 32;
pub const MAX_VIEWERS: u32 = 8;
const HEAD_TIMEOUT: Duration = Duration::from_secs(5);
pub const VIEWER_STALL_TIMEOUT: Duration = Duration::from_secs(30);
pub const PICTURE_ARRIVAL_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_VIEWER_MESSAGE: usize = 64 * 1024;

pub struct Head {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
}

impl Head {
    pub fn parse(raw: &str) -> Option<Self> {
        let mut lines = raw.split("\r\n");
        let mut request = lines.next()?.split(' ');
        let method = request.next()?.to_owned();
        let path = request.next()?.to_owned();
        if !request.next()?.starts_with("HTTP/1.") {
            return None;
        }
        let headers = lines
            .take_while(|line| !line.is_empty())
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
            .collect();
        Some(Self {
            method,
            path,
            headers,
        })
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn query(&self, name: &str) -> Option<&str> {
        let (_, query) = self.path.split_once('?')?;
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    }

    fn route(&self) -> &str {
        self.path.split('?').next().unwrap_or_default()
    }
}

pub fn loopback_host(host: Option<&str>, port: u16) -> bool {
    host.is_some_and(|host| {
        ["127.0.0.1", "localhost", "[::1]"]
            .iter()
            .any(|name| host.eq_ignore_ascii_case(&format!("{name}:{port}")))
    })
}

pub fn same_origin(origin: Option<&str>, port: u16) -> bool {
    match origin {
        None => true,
        Some(origin) => origin
            .strip_prefix("http://")
            .is_some_and(|host| loopback_host(Some(host), port)),
    }
}

pub fn token_matches(given: Option<&str>, expected: &str) -> bool {
    given.is_some_and(|given| {
        given.len() == expected.len()
            && given
                .bytes()
                .zip(expected.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    })
}

async fn read_head(stream: &mut TcpStream) -> Option<Head> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    tokio::time::timeout(HEAD_TIMEOUT, async {
        loop {
            let read = stream.read(&mut chunk).await.ok()?;
            if read == 0 {
                return None;
            }
            buffer.extend_from_slice(&chunk[..read]);
            if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                return Head::parse(std::str::from_utf8(&buffer).ok()?);
            }
            if buffer.len() > MAX_HEAD_BYTES {
                return None;
            }
        }
    })
    .await
    .ok()
    .flatten()
}

async fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

pub async fn serve(listener: TcpListener, shared: Arc<Shared>) {
    let mut connections = JoinSet::new();
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = connections.join_next(), if !connections.is_empty() => continue,
        };
        let Ok((stream, _)) = accepted else { continue };
        if connections.len() >= MAX_CONNECTIONS {
            continue;
        }
        connections.spawn(connection(stream, shared.clone()));
    }
}

async fn connection(mut stream: TcpStream, shared: Arc<Shared>) {
    let Some(head) = read_head(&mut stream).await else {
        return;
    };
    if head.method != "GET" || !loopback_host(head.header("host"), shared.port) {
        return respond(&mut stream, "403 Forbidden", "text/plain", "Forbidden").await;
    }
    match head.route() {
        "/" => {
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                VIEWER_PAGE,
            )
            .await;
        }
        "/ws" => upgrade(stream, &head, shared).await,
        _ => respond(&mut stream, "404 Not Found", "text/plain", "Not found").await,
    }
}

async fn upgrade(mut stream: TcpStream, head: &Head, shared: Arc<Shared>) {
    let key = head.header("sec-websocket-key");
    let upgrading = head
        .header("upgrade")
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
    if !upgrading || key.is_none() || !same_origin(head.header("origin"), shared.port) {
        return respond(&mut stream, "403 Forbidden", "text/plain", "Forbidden").await;
    }
    if !token_matches(head.query("token"), &shared.token) {
        return respond(&mut stream, "401 Unauthorized", "text/plain", "Bad token").await;
    }
    let Some(slot) = ViewerSlot::claim(&shared) else {
        return respond(
            &mut stream,
            "429 Too Many Requests",
            "text/plain",
            "Too many viewers",
        )
        .await;
    };
    let accept = derive_accept_key(key.unwrap_or_default().as_bytes());
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    if stream.write_all(handshake.as_bytes()).await.is_err() {
        return;
    }
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(MAX_VIEWER_MESSAGE);
    config.max_frame_size = Some(MAX_VIEWER_MESSAGE);
    let socket = WebSocketStream::from_raw_socket(stream, Role::Server, Some(config)).await;
    let window = (head.query("seen") == Some("1")).then(FrameWindow::new);
    viewer(socket, &shared, slot.id, window).await;
    let _ = shared
        .commands
        .send(ViewerInput::Left { viewer: slot.id })
        .await;
}

struct ViewerSlot<'a> {
    id: u64,
    shared: &'a Shared,
}

impl<'a> ViewerSlot<'a> {
    fn claim(shared: &'a Shared) -> Option<Self> {
        let mut claimed = false;
        shared.viewers.send_if_modified(|viewers| {
            claimed = *viewers < MAX_VIEWERS;
            if claimed {
                *viewers += 1;
            }
            claimed
        });
        claimed.then(|| Self {
            id: shared.viewer_ids.fetch_add(1, Ordering::Relaxed),
            shared,
        })
    }
}

impl Drop for ViewerSlot<'_> {
    fn drop(&mut self) {
        self.shared
            .viewers
            .send_modify(|viewers| *viewers = viewers.saturating_sub(1));
    }
}

fn status_message(shared: &Shared) -> Message {
    let status = shared.status.borrow().clone();
    let page = shared.page.borrow().clone();
    let handoff = status.handoff.as_ref().map(|handoff| {
        serde_json::json!({
            "reason": handoff.reason,
            "state": handoff.state,
        })
    });
    Message::text(
        serde_json::json!({
            "t": "status",
            "control": status.control(),
            "handoff": handoff,
            "url": page.url,
            "title": page.title,
        })
        .to_string(),
    )
}

fn frame_message(frame: &Frame) -> Message {
    Message::text(
        serde_json::json!({
            "t": "frame",
            "data": frame.data,
            "w": frame.width,
            "h": frame.height,
            "n": frame.number,
        })
        .to_string(),
    )
}

type ViewerSocket = WebSocketStream<TcpStream>;

async fn viewer(socket: ViewerSocket, shared: &Arc<Shared>, id: u64, window: Option<FrameWindow>) {
    let (sink, incoming) = socket.split();
    let (seen, last_seen) = watch::channel(0);
    tokio::select! {
        () = show(sink, shared, window, last_seen) => {}
        () = listen(incoming, shared, id, &seen) => {}
    }
}

async fn deliver(sink: &mut SplitSink<ViewerSocket, Message>, message: Message) -> bool {
    matches!(
        tokio::time::timeout(VIEWER_STALL_TIMEOUT, sink.send(message)).await,
        Ok(Ok(()))
    )
}

async fn stalled(window: Option<&FrameWindow>) {
    match window.and_then(FrameWindow::oldest_unseen) {
        Some(sent) => tokio::time::sleep_until((sent + PICTURE_ARRIVAL_TIMEOUT).into()).await,
        None => std::future::pending().await,
    }
}

async fn show(
    mut sink: SplitSink<ViewerSocket, Message>,
    shared: &Shared,
    mut window: Option<FrameWindow>,
    mut last_seen: watch::Receiver<u64>,
) {
    let mut frames = shared.frames.subscribe();
    let mut status = shared.status.subscribe();
    let mut page = shared.page.subscribe();
    frames.mark_changed();
    status.mark_unchanged();
    page.mark_unchanged();
    if !deliver(&mut sink, status_message(shared)).await {
        return;
    }
    loop {
        let has_room = window.as_ref().is_none_or(FrameWindow::has_room);
        let delivered = tokio::select! {
            () = stalled(window.as_ref()) => false,
            Ok(()) = last_seen.changed() => {
                let seen = *last_seen.borrow_and_update();
                if let Some(window) = &mut window {
                    window.seen(seen, Instant::now());
                }
                true
            }
            _ = frames.changed(), if has_room => {
                let frame = frames.borrow_and_update().clone();
                match frame {
                    Some(frame) => {
                        if let Some(window) = &mut window {
                            window.sending(frame.number, Instant::now());
                        }
                        let delivered = deliver(&mut sink, frame_message(&frame)).await;
                        if delivered {
                            shared.last_taken.send_if_modified(|taken| {
                                let newer = frame.number > *taken;
                                *taken = frame.number.max(*taken);
                                newer
                            });
                        }
                        delivered
                    }
                    None => true,
                }
            }
            _ = status.changed() => deliver(&mut sink, status_message(shared)).await,
            _ = page.changed() => deliver(&mut sink, status_message(shared)).await,
        };
        if !delivered {
            return;
        }
    }
}

async fn listen(
    mut incoming: SplitStream<ViewerSocket>,
    shared: &Arc<Shared>,
    id: u64,
    seen: &watch::Sender<u64>,
) {
    while let Some(Ok(message)) = incoming.next().await {
        if let Message::Text(text) = message {
            handle(shared, id, text.as_str(), seen).await;
        }
    }
}

async fn handle(shared: &Arc<Shared>, viewer: u64, text: &str, seen: &watch::Sender<u64>) {
    let Ok(message) = serde_json::from_str::<ViewerMessage>(text) else {
        return;
    };
    if let ViewerMessage::Seen { n } = message {
        seen.send_replace(n);
        return;
    }
    if let ViewerMessage::Handback { note } = message {
        if let Some(hand_back) = HandBack::of_open_handoff(shared, clean_note(note)) {
            let _ = shared.commands.send(ViewerInput::HandBack(hand_back)).await;
        }
        return;
    }
    if !shared.status.borrow().control() {
        return;
    }
    let events = match message {
        ViewerMessage::Mouse(mouse) => mouse
            .command()
            .map(|params| vec![("Input.dispatchMouseEvent", params)]),
        ViewerMessage::Key(key) => key
            .command()
            .map(|params| vec![("Input.dispatchKeyEvent", params)]),
        ViewerMessage::Text { text } => Some(
            paste_commands(&text)
                .into_iter()
                .map(|params| ("Input.dispatchKeyEvent", params))
                .collect(),
        ),
        ViewerMessage::Handback { .. } | ViewerMessage::Seen { .. } => None,
    };
    if let Some(events) = events {
        let _ = shared
            .commands
            .send(ViewerInput::Events { viewer, events })
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_hosts_on_our_port_are_served() {
        assert!(loopback_host(Some("127.0.0.1:4100"), 4100));
        assert!(loopback_host(Some("localhost:4100"), 4100));
        assert!(loopback_host(Some("[::1]:4100"), 4100));
        assert!(!loopback_host(Some("127.0.0.1:4101"), 4100));
        assert!(!loopback_host(Some("evil.example:4100"), 4100));
        assert!(!loopback_host(None, 4100));
    }

    #[test]
    fn only_our_own_origin_may_open_the_socket() {
        assert!(same_origin(None, 4100));
        assert!(same_origin(Some("http://127.0.0.1:4100"), 4100));
        assert!(!same_origin(Some("https://evil.example"), 4100));
        assert!(!same_origin(Some("http://127.0.0.1:9999"), 4100));
        assert!(!same_origin(Some("null"), 4100));
    }

    #[test]
    fn the_token_must_match_exactly() {
        assert!(token_matches(Some("abc"), "abc"));
        assert!(!token_matches(Some("abd"), "abc"));
        assert!(!token_matches(Some("ab"), "abc"));
        assert!(!token_matches(None, "abc"));
    }

    #[test]
    fn a_request_head_is_parsed_with_lowercase_headers_and_query() {
        let head = Head::parse(
            "GET /ws?token=t0k&x=1 HTTP/1.1\r\nHost: 127.0.0.1:1\r\nUpgrade: websocket\r\n\r\n",
        )
        .unwrap();
        assert_eq!(head.route(), "/ws");
        assert_eq!(head.query("token"), Some("t0k"));
        assert_eq!(head.header("upgrade"), Some("websocket"));
        assert!(Head::parse("garbage").is_none());
    }
}
