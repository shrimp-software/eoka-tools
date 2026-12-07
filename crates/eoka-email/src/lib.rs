use imap::extensions::idle::SetReadTimeout;
use mailparse::MailHeaderMap;
use regex::Regex;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

#[derive(Clone)]
pub struct ImapConfig {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub username: String,
    pub password: String,
    pub mailbox: String,
}

impl std::fmt::Debug for ImapConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImapConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls", &self.tls)
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("mailbox", &self.mailbox)
            .finish()
    }
}

impl ImapConfig {
    pub fn new(
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            host: host.into(),
            port,
            tls: true,
            username: username.into(),
            password: password.into(),
            mailbox: "INBOX".into(),
        }
    }

    pub fn mailbox(mut self, mailbox: impl Into<String>) -> Self {
        self.mailbox = mailbox.into();
        self
    }

    pub fn tls(mut self, tls: bool) -> Self {
        self.tls = tls;
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchCriteria {
    pub from: Option<String>,
    pub subject_contains: Option<String>,
    pub unseen_only: bool,
    pub since_minutes: Option<i64>,
    pub mark_seen: bool,
}

impl SearchCriteria {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from(mut self, v: impl Into<String>) -> Self {
        self.from = Some(v.into());
        self
    }

    pub fn subject_contains(mut self, v: impl Into<String>) -> Self {
        self.subject_contains = Some(v.into());
        self
    }

    pub fn unseen_only(mut self, v: bool) -> Self {
        self.unseen_only = v;
        self
    }

    pub fn since_minutes(mut self, v: i64) -> Self {
        self.since_minutes = Some(v);
        self
    }

    pub fn mark_seen(mut self, v: bool) -> Self {
        self.mark_seen = v;
        self
    }
}

#[derive(Debug, Clone)]
pub struct WaitOptions {
    pub timeout: Duration,
    pub poll_interval: Duration,
}

impl WaitOptions {
    pub fn new(timeout: Duration, poll_interval: Duration) -> Self {
        Self {
            timeout,
            poll_interval,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub uid: u32,
    pub subject: Option<String>,
    pub from: Option<String>,
    pub date: Option<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub raw: Vec<u8>,
}

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("IMAP error: {0}")]
    Imap(#[from] imap::Error),
    #[error("Parse error: {0}")]
    Parse(#[from] mailparse::MailParseError),
    #[error("Timeout waiting for email")]
    Timeout,
    #[error("No message found")]
    NotFound,
    #[cfg(feature = "async")]
    #[error("Join error: {0}")]
    Join(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub const DEFAULT_IO_TIMEOUT: Duration = Duration::from_secs(30);
const IMPLICIT_TLS_PORT: u16 = 993;
const LOGOUT_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_PRE_TLS_LINE: usize = 8192;
const STARTTLS_TAG: &str = "a0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailboxMark {
    next_uid: u32,
}

impl MailboxMark {
    pub fn next_uid(&self) -> u32 {
        self.next_uid
    }
}

pub struct ImapClient {
    session: imap::Session<imap::Connection>,
    socket: Arc<TcpStream>,
    mailbox: String,
    io_timeout: Duration,
    broken: bool,
}

impl Drop for ImapClient {
    fn drop(&mut self) {
        if !self.broken && arm_socket(&self.socket, Instant::now() + LOGOUT_TIMEOUT).is_ok() {
            let _ = self.session.logout();
        }
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

impl ImapClient {
    pub fn connect(config: &ImapConfig) -> Result<Self> {
        Self::connect_with_timeout(config, DEFAULT_IO_TIMEOUT)
    }

    pub fn connect_with_timeout(config: &ImapConfig, timeout: Duration) -> Result<Self> {
        let deadline = Instant::now() + timeout;
        let socket = Arc::new(connect_tcp(&config.host, config.port, deadline)?);
        let opened = (|| {
            arm_socket(&socket, deadline)?;
            let client = open_client(config, SharedTcp(Arc::clone(&socket)))?;
            arm_socket(&socket, deadline)?;
            let mut session = client
                .login(&config.username, &config.password)
                .map_err(|e| e.0)?;
            arm_socket(&socket, deadline)?;
            session.select(&config.mailbox)?;
            Ok(session)
        })();
        match opened.map_err(timeout_error) {
            Ok(session) => Ok(Self {
                session,
                socket,
                mailbox: config.mailbox.clone(),
                io_timeout: timeout,
                broken: false,
            }),
            Err(e) => {
                let _ = socket.shutdown(Shutdown::Both);
                Err(e)
            }
        }
    }

    pub fn mark(&mut self) -> Result<MailboxMark> {
        let deadline = Instant::now() + self.io_timeout;
        self.guarded(deadline, |client| {
            let mailbox = client.session.select(&client.mailbox)?;
            let next_uid = match mailbox.uid_next {
                Some(next_uid) => next_uid,
                None => client
                    .session
                    .uid_search("ALL")?
                    .into_iter()
                    .max()
                    .map_or(1, |uid| uid.saturating_add(1)),
            };
            Ok(MailboxMark { next_uid })
        })
    }

    pub fn wait_for_message(
        &mut self,
        criteria: &SearchCriteria,
        options: &WaitOptions,
    ) -> Result<EmailMessage> {
        self.wait(criteria, options, None)
    }

    pub fn wait_for_message_after(
        &mut self,
        criteria: &SearchCriteria,
        options: &WaitOptions,
        mark: MailboxMark,
    ) -> Result<EmailMessage> {
        self.wait(criteria, options, Some(mark))
    }

    pub fn fetch_latest(&mut self, criteria: &SearchCriteria) -> Result<Option<EmailMessage>> {
        self.poll_until(criteria, None, Instant::now() + self.io_timeout)
    }

    fn wait(
        &mut self,
        criteria: &SearchCriteria,
        options: &WaitOptions,
        mark: Option<MailboxMark>,
    ) -> Result<EmailMessage> {
        let deadline = Instant::now() + options.timeout;
        loop {
            if let Some(msg) = self.poll_until(criteria, mark, deadline)? {
                return Ok(msg);
            }
            let pause = next_pause(deadline, options.poll_interval).ok_or(Error::Timeout)?;
            std::thread::sleep(pause);
        }
    }

    fn poll_until(
        &mut self,
        criteria: &SearchCriteria,
        mark: Option<MailboxMark>,
        deadline: Instant,
    ) -> Result<Option<EmailMessage>> {
        let deadline = deadline.min(Instant::now() + self.io_timeout);
        self.guarded(deadline, |client| client.fetch_newest(criteria, mark))
    }

    fn guarded<T>(
        &mut self,
        deadline: Instant,
        op: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        if self.broken {
            return Err(Error::Imap(imap::Error::ConnectionLost));
        }
        arm_socket(&self.socket, deadline).map_err(timeout_error)?;
        let result = op(self);
        if let Err(Error::Imap(imap::Error::Io(_) | imap::Error::ConnectionLost)) = result {
            self.broken = true;
        }
        result.map_err(timeout_error)
    }

    fn fetch_newest(
        &mut self,
        criteria: &SearchCriteria,
        mark: Option<MailboxMark>,
    ) -> Result<Option<EmailMessage>> {
        let window = criteria
            .since_minutes
            .map(|minutes| OffsetDateTime::now_utc() - time::Duration::minutes(minutes));
        let query = build_query(criteria, window, mark);
        let candidates: Vec<u32> = self
            .session
            .uid_search(query)?
            .into_iter()
            .filter(|uid| arrived_after(*uid, mark))
            .collect();
        let newest = match window {
            None => candidates.into_iter().max(),
            Some(start) if !candidates.is_empty() => {
                let dated = self.internal_dates(&candidates)?;
                newest_within(dated, start.unix_timestamp())
            }
            Some(_) => None,
        };
        let Some(uid) = newest else {
            return Ok(None);
        };
        let uid_set = uid.to_string();

        let fetches = self.session.uid_fetch(&uid_set, "RFC822")?;
        let fetch = fetches.iter().next().ok_or(Error::NotFound)?;
        let raw = fetch.body().ok_or(Error::NotFound)?.to_vec();

        if criteria.mark_seen {
            let _ = self.session.uid_store(&uid_set, "+FLAGS (\\Seen)");
        }

        Ok(Some(parse_message(uid, raw)?))
    }

    fn internal_dates(&mut self, uids: &[u32]) -> Result<Vec<(u32, Option<i64>)>> {
        let fetches = self
            .session
            .uid_fetch(uid_set(uids), "(UID INTERNALDATE)")?;
        Ok(fetches
            .iter()
            .filter_map(|fetch| {
                let uid = fetch.uid?;
                uids.contains(&uid)
                    .then(|| (uid, fetch.internal_date().map(|at| at.timestamp())))
            })
            .collect())
    }
}

fn connect_tcp(host: &str, port: u16, deadline: Instant) -> Result<TcpStream> {
    let mut last_error = None;
    for addr in (host, port).to_socket_addrs().map_err(imap::Error::Io)? {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(Error::Timeout);
        }
        match TcpStream::connect_timeout(&addr, remaining) {
            Ok(tcp) => return Ok(tcp),
            Err(e) => last_error = Some(e),
        }
    }
    let error = last_error.unwrap_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "host resolved to no addresses")
    });
    Err(timeout_error(Error::Imap(imap::Error::Io(error))))
}

#[derive(Debug)]
struct SharedTcp(Arc<TcpStream>);

impl Read for SharedTcp {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buf)
    }
}

impl Write for SharedTcp {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

impl SetReadTimeout for SharedTcp {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> imap::Result<()> {
        self.0.set_read_timeout(timeout).map_err(imap::Error::Io)
    }
}

#[derive(Debug)]
struct SharedTls(native_tls::TlsStream<SharedTcp>);

impl Read for SharedTls {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for SharedTls {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl SetReadTimeout for SharedTls {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> imap::Result<()> {
        self.0.get_mut().set_read_timeout(timeout)
    }
}

fn open_client(config: &ImapConfig, tcp: SharedTcp) -> Result<imap::Client<imap::Connection>> {
    let (stream, greeting_read): (imap::Connection, bool) = if !config.tls {
        (Box::new(tcp), false)
    } else if config.port == IMPLICIT_TLS_PORT {
        (
            Box::new(SharedTls(tls_handshake(&config.host, tcp)?)),
            false,
        )
    } else {
        let tcp = start_tls(tcp)?;
        (Box::new(SharedTls(tls_handshake(&config.host, tcp)?)), true)
    };
    let mut client = imap::Client::new(stream);
    if greeting_read {
        client.greeting_read = true;
    } else {
        client.read_greeting()?;
    }
    Ok(client)
}

fn tls_handshake(host: &str, tcp: SharedTcp) -> Result<native_tls::TlsStream<SharedTcp>> {
    let connector = native_tls::TlsConnector::new().map_err(imap::Error::Tls)?;
    match connector.connect(host, tcp) {
        Ok(stream) => Ok(stream),
        Err(native_tls::HandshakeError::WouldBlock(_)) => Err(Error::Timeout),
        Err(native_tls::HandshakeError::Failure(e)) => Err(Error::Imap(imap::Error::Tls(e))),
    }
}

fn start_tls(mut tcp: SharedTcp) -> Result<SharedTcp> {
    read_line(&mut tcp)?;
    tcp.write_all(format!("{STARTTLS_TAG} STARTTLS\r\n").as_bytes())
        .map_err(imap::Error::Io)?;
    loop {
        let line = read_line(&mut tcp)?;
        match starttls_reply(&line) {
            Some(true) => return Ok(tcp),
            Some(false) => return Err(Error::Imap(imap::Error::StartTlsNotAvailable)),
            None => {}
        }
    }
}

fn starttls_reply(line: &[u8]) -> Option<bool> {
    let rest = line
        .strip_prefix(STARTTLS_TAG.as_bytes())?
        .strip_prefix(b" ")?;
    Some(rest.len() >= 2 && rest[..2].eq_ignore_ascii_case(b"OK"))
}

fn read_line(tcp: &mut SharedTcp) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while line.len() < MAX_PRE_TLS_LINE {
        match tcp.read(&mut byte) {
            Ok(0) => return Err(Error::Imap(imap::Error::ConnectionLost)),
            Ok(_) if byte[0] == b'\n' => return Ok(line),
            Ok(_) => line.push(byte[0]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(timeout_error(Error::Imap(imap::Error::Io(e)))),
        }
    }
    Err(Error::Imap(imap::Error::ConnectionLost))
}

fn arm_socket(socket: &TcpStream, deadline: Instant) -> Result<()> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(Error::Timeout);
    }
    socket
        .set_read_timeout(Some(remaining))
        .and_then(|()| socket.set_write_timeout(Some(remaining)))
        .map_err(|e| Error::Imap(imap::Error::Io(e)))
}

fn timeout_error(error: Error) -> Error {
    match &error {
        Error::Imap(imap::Error::Io(e))
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            Error::Timeout
        }
        _ => error,
    }
}

fn next_pause(deadline: Instant, poll_interval: Duration) -> Option<Duration> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    (!remaining.is_zero()).then(|| poll_interval.min(remaining))
}

fn arrived_after(uid: u32, mark: Option<MailboxMark>) -> bool {
    mark.is_none_or(|mark| uid >= mark.next_uid)
}

fn newest_within(dated: impl IntoIterator<Item = (u32, Option<i64>)>, start: i64) -> Option<u32> {
    dated
        .into_iter()
        .filter(|(_, at)| at.is_none_or(|at| at >= start))
        .map(|(uid, _)| uid)
        .max()
}

fn uid_set(uids: &[u32]) -> String {
    uids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn build_query(
    criteria: &SearchCriteria,
    window_start: Option<OffsetDateTime>,
    mark: Option<MailboxMark>,
) -> String {
    let mut parts: Vec<String> = Vec::new();

    if criteria.unseen_only {
        parts.push("UNSEEN".into());
    }

    if let Some(ref from) = criteria.from {
        parts.push(format!("FROM \"{}\"", escape_imap(from)));
    }

    if let Some(ref subject) = criteria.subject_contains {
        parts.push(format!("SUBJECT \"{}\"", escape_imap(subject)));
    }

    if let Some(start) = window_start {
        parts.push(format!("SINCE {}", imap_since_date(start)));
    }

    if let Some(mark) = mark {
        parts.push(format!("UID {}:*", mark.next_uid));
    }

    if parts.is_empty() {
        "ALL".to_string()
    } else {
        parts.join(" ")
    }
}

fn imap_since_date(window_start: OffsetDateTime) -> String {
    (window_start - time::Duration::days(1))
        .format(time::macros::format_description!(
            "[day]-[month repr:short]-[year]"
        ))
        .unwrap_or_default()
}

fn escape_imap(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len());
    for c in s.chars().filter(|c| !c.is_control()) {
        if matches!(c, '\\' | '"') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

fn parse_message(uid: u32, raw: Vec<u8>) -> Result<EmailMessage> {
    let parsed = mailparse::parse_mail(&raw)?;

    let headers = parsed.get_headers();
    let subject = headers.get_first_value("Subject");
    let from = headers.get_first_value("From");
    let date = headers.get_first_value("Date");

    let mut body_text: Option<String> = None;
    let mut body_html: Option<String> = None;

    if parsed.subparts.is_empty() {
        let ct = parsed.ctype.mimetype.to_lowercase();
        let body = parsed.get_body()?;
        if ct == "text/html" {
            body_html = Some(body);
        } else {
            body_text = Some(body);
        }
    } else {
        for part in &parsed.subparts {
            let ct = part.ctype.mimetype.to_lowercase();
            if ct == "text/plain" && body_text.is_none() {
                body_text = Some(part.get_body()?);
            } else if ct == "text/html" && body_html.is_none() {
                body_html = Some(part.get_body()?);
            }
        }
    }

    Ok(EmailMessage {
        uid,
        subject,
        from,
        date,
        body_text,
        body_html,
        raw,
    })
}

#[derive(Debug, Clone, Default)]
pub struct LinkFilter {
    pub allow_domains: Option<Vec<String>>,
}

pub fn extract_first_link(msg: &EmailMessage, filter: &LinkFilter) -> Option<String> {
    let hay = msg.body_html.as_deref().or(msg.body_text.as_deref())?;

    LINK.find_iter(hay)
        .map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']))
        .find(|link| link_allowed(link, filter))
        .map(str::to_string)
}

#[expect(clippy::expect_used, reason = "a literal pattern")]
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s"'<>)]+"#).expect("valid link pattern"));

fn link_allowed(link: &str, filter: &LinkFilter) -> bool {
    let allow = match filter.allow_domains.as_ref() {
        Some(v) if !v.is_empty() => v,
        _ => return true,
    };

    if let Ok(url) = url::Url::parse(link) {
        if let Some(host) = url.host_str() {
            return allow.iter().any(|domain| host_matches_domain(host, domain));
        }
    }

    false
}

fn host_matches_domain(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    !domain.is_empty()
        && (host == domain
            || host
                .strip_suffix(domain.as_str())
                .is_some_and(|prefix| prefix.ends_with('.')))
}

pub fn extract_code(msg: &EmailMessage, regex: &Regex) -> Option<String> {
    let hay = msg.body_text.as_deref().or(msg.body_html.as_deref())?;

    regex
        .captures(hay)
        .and_then(|c| c.get(1).or_else(|| c.get(0)))
        .map(|m| m.as_str().to_string())
}

#[cfg(feature = "async")]
pub mod async_client {
    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard};

    const MIN_POLL_INTERVAL: Duration = Duration::from_millis(100);

    pub struct AsyncImapClient {
        inner: Arc<Mutex<ImapClient>>,
    }

    impl AsyncImapClient {
        pub async fn connect(config: &ImapConfig) -> Result<Self> {
            Self::connect_with_timeout(config, DEFAULT_IO_TIMEOUT).await
        }

        pub async fn connect_with_timeout(config: &ImapConfig, timeout: Duration) -> Result<Self> {
            let cfg = config.clone();
            let client = tokio::task::spawn_blocking(move || {
                ImapClient::connect_with_timeout(&cfg, timeout)
            })
            .await
            .map_err(|e| Error::Join(e.to_string()))??;
            Ok(Self {
                inner: Arc::new(Mutex::new(client)),
            })
        }

        pub async fn mark(&mut self) -> Result<MailboxMark> {
            self.run(ImapClient::mark).await
        }

        pub async fn wait_for_message(
            &mut self,
            criteria: &SearchCriteria,
            options: &WaitOptions,
        ) -> Result<EmailMessage> {
            self.wait(criteria, options, None).await
        }

        pub async fn wait_for_message_after(
            &mut self,
            criteria: &SearchCriteria,
            options: &WaitOptions,
            mark: MailboxMark,
        ) -> Result<EmailMessage> {
            self.wait(criteria, options, Some(mark)).await
        }

        pub async fn fetch_latest(
            &mut self,
            criteria: &SearchCriteria,
        ) -> Result<Option<EmailMessage>> {
            let criteria = criteria.clone();
            self.run(move |client| client.fetch_latest(&criteria)).await
        }

        async fn wait(
            &mut self,
            criteria: &SearchCriteria,
            options: &WaitOptions,
            mark: Option<MailboxMark>,
        ) -> Result<EmailMessage> {
            let deadline = Instant::now() + options.timeout;
            let interval = options.poll_interval.max(MIN_POLL_INTERVAL);
            loop {
                let criteria = criteria.clone();
                let polled = self
                    .run(move |client| client.poll_until(&criteria, mark, deadline))
                    .await?;
                if let Some(msg) = polled {
                    return Ok(msg);
                }
                let pause = next_pause(deadline, interval).ok_or(Error::Timeout)?;
                tokio::time::sleep(pause).await;
            }
        }

        async fn run<T: Send + 'static>(
            &self,
            op: impl FnOnce(&mut ImapClient) -> Result<T> + Send + 'static,
        ) -> Result<T> {
            let inner = self.inner.clone();
            tokio::task::spawn_blocking(move || op(&mut lock_client(&inner)))
                .await
                .map_err(|e| Error::Join(e.to_string()))?
        }
    }

    fn lock_client(inner: &Mutex<ImapClient>) -> MutexGuard<'_, ImapClient> {
        inner.lock().unwrap_or_else(|poisoned| {
            inner.clear_poison();
            let mut client = poisoned.into_inner();
            client.broken = true;
            client
        })
    }
}

#[cfg(feature = "async")]
pub use async_client::AsyncImapClient;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_shows_the_password() {
        let config = ImapConfig::new("imap.example.com", 993, "me", "hunter2-secret");
        let shown = format!("{config:?}");
        assert!(!shown.contains("hunter2-secret"), "{shown}");
        assert!(shown.contains("imap.example.com"));
    }

    fn make_msg(body_text: Option<&str>, body_html: Option<&str>) -> EmailMessage {
        EmailMessage {
            uid: 1,
            subject: Some("Test".into()),
            from: Some("sender@example.com".into()),
            date: Some("Mon, 1 Jan 2024 00:00:00 +0000".into()),
            body_text: body_text.map(String::from),
            body_html: body_html.map(String::from),
            raw: Vec::new(),
        }
    }

    #[test]
    fn extract_link_from_html() {
        let msg = make_msg(
            None,
            Some(r#"<a href="https://example.com/verify?t=abc">Click</a>"#),
        );
        let link = extract_first_link(&msg, &LinkFilter::default()).unwrap();
        assert_eq!(link, "https://example.com/verify?t=abc");
    }

    #[test]
    fn extract_link_from_text_fallback() {
        let msg = make_msg(Some("Visit https://example.com/link here"), None);
        let link = extract_first_link(&msg, &LinkFilter::default()).unwrap();
        assert_eq!(link, "https://example.com/link");
    }

    #[test]
    fn extract_link_trims_trailing_punctuation() {
        let msg = make_msg(Some("Go to https://example.com/page."), None);
        let link = extract_first_link(&msg, &LinkFilter::default()).unwrap();
        assert_eq!(link, "https://example.com/page");
    }

    #[test]
    fn extract_link_domain_filter_allows() {
        let msg = make_msg(Some("https://allowed.com/ok https://blocked.com/no"), None);
        let filter = LinkFilter {
            allow_domains: Some(vec!["allowed.com".into()]),
        };
        let link = extract_first_link(&msg, &filter).unwrap();
        assert_eq!(link, "https://allowed.com/ok");
    }

    #[test]
    fn extract_link_domain_filter_blocks() {
        let msg = make_msg(Some("https://blocked.com/no"), None);
        let filter = LinkFilter {
            allow_domains: Some(vec!["allowed.com".into()]),
        };
        assert!(extract_first_link(&msg, &filter).is_none());
    }

    #[test]
    fn extract_link_subdomain_match() {
        let msg = make_msg(Some("https://sub.example.com/verify"), None);
        let filter = LinkFilter {
            allow_domains: Some(vec!["example.com".into()]),
        };
        let link = extract_first_link(&msg, &filter).unwrap();
        assert_eq!(link, "https://sub.example.com/verify");
    }

    #[test]
    fn extract_link_none_when_no_body() {
        let msg = make_msg(None, None);
        assert!(extract_first_link(&msg, &LinkFilter::default()).is_none());
    }

    #[test]
    fn extract_6digit_code() {
        let msg = make_msg(Some("Your code is 482913. Please enter it."), None);
        let re = Regex::new(r"(\d{6})").unwrap();
        let code = extract_code(&msg, &re).unwrap();
        assert_eq!(code, "482913");
    }

    #[test]
    fn extract_code_capture_group() {
        let msg = make_msg(Some("Code: ABC-1234"), None);
        let re = Regex::new(r"Code: ([A-Z]+-\d+)").unwrap();
        let code = extract_code(&msg, &re).unwrap();
        assert_eq!(code, "ABC-1234");
    }

    #[test]
    fn extract_code_falls_back_to_group0() {
        let msg = make_msg(Some("token 99887766"), None);
        let re = Regex::new(r"\d{8}").unwrap();
        let code = extract_code(&msg, &re).unwrap();
        assert_eq!(code, "99887766");
    }

    #[test]
    fn extract_code_prefers_text_over_html() {
        let msg = make_msg(Some("text 111111"), Some("html 222222"));
        let re = Regex::new(r"(\d{6})").unwrap();
        let code = extract_code(&msg, &re).unwrap();
        assert_eq!(code, "111111");
    }

    #[test]
    fn extract_code_none_when_no_match() {
        let msg = make_msg(Some("no digits here"), None);
        let re = Regex::new(r"(\d{6})").unwrap();
        assert!(extract_code(&msg, &re).is_none());
    }

    #[test]
    fn search_query_all() {
        let criteria = SearchCriteria::new().unseen_only(false);
        assert_eq!(build_query(&criteria, None, None), "ALL");
    }

    #[test]
    fn search_query_unseen() {
        let criteria = SearchCriteria::new().unseen_only(true);
        assert_eq!(build_query(&criteria, None, None), "UNSEEN");
    }

    #[test]
    fn search_query_combined() {
        let criteria = SearchCriteria::new()
            .unseen_only(true)
            .from("noreply@test.com")
            .subject_contains("Verify");
        let q = build_query(&criteria, None, None);
        assert!(q.contains("UNSEEN"));
        assert!(q.contains(r#"FROM "noreply@test.com""#));
        assert!(q.contains(r#"SUBJECT "Verify""#));
    }

    #[test]
    fn since_date_reaches_back_a_day_for_server_timezones() {
        let start = time::macros::datetime!(2026-11-05 00:05 UTC);
        assert_eq!(imap_since_date(start), "04-Nov-2026");
        let start = time::macros::datetime!(2026-03-01 23:59 UTC);
        assert_eq!(imap_since_date(start), "28-Feb-2026");
    }

    #[test]
    fn search_query_since() {
        let criteria = SearchCriteria::new().unseen_only(false).since_minutes(10);
        let start = time::macros::datetime!(2026-11-05 12:00 UTC);
        assert_eq!(
            build_query(&criteria, Some(start), None),
            "SINCE 04-Nov-2026"
        );
    }

    #[test]
    fn search_query_after_mark() {
        let criteria = SearchCriteria::new().unseen_only(true);
        let mark = MailboxMark { next_uid: 42 };
        assert_eq!(build_query(&criteria, None, Some(mark)), "UNSEEN UID 42:*");
    }

    #[test]
    fn window_excludes_messages_older_than_since_minutes() {
        let start = 1_000_000;
        let dated = [
            (7, Some(start - 3600)),
            (5, Some(start + 10)),
            (6, Some(start - 1)),
        ];
        assert_eq!(newest_within(dated, start), Some(5));
    }

    #[test]
    fn window_keeps_message_at_boundary_and_undated() {
        let start = 1_000_000;
        assert_eq!(newest_within([(3, Some(start))], start), Some(3));
        assert_eq!(newest_within([(4, None), (2, Some(start))], start), Some(4));
    }

    #[test]
    fn window_with_only_stale_messages_is_empty() {
        let start = 1_000_000;
        assert_eq!(newest_within([(9, Some(start - 300))], start), None);
        assert_eq!(newest_within([], start), None);
    }

    #[test]
    fn mark_admits_only_uids_assigned_after_it() {
        let mark = Some(MailboxMark { next_uid: 10 });
        assert!(!arrived_after(9, mark));
        assert!(arrived_after(10, mark));
        assert!(arrived_after(11, mark));
        assert!(arrived_after(1, None));
    }

    #[test]
    fn pause_never_outlasts_deadline() {
        let deadline = Instant::now() + Duration::from_millis(50);
        let pause = next_pause(deadline, Duration::from_secs(10)).unwrap();
        assert!(pause <= Duration::from_millis(50));
        let short = next_pause(deadline, Duration::from_millis(5)).unwrap();
        assert_eq!(short, Duration::from_millis(5));
        assert!(next_pause(Instant::now(), Duration::from_secs(1)).is_none());
    }

    #[test]
    fn io_timeouts_become_timeout_errors() {
        for kind in [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut] {
            let error = Error::Imap(imap::Error::Io(io::Error::from(kind)));
            assert!(matches!(timeout_error(error), Error::Timeout));
        }
        let refused = Error::Imap(imap::Error::Io(io::Error::from(
            io::ErrorKind::ConnectionRefused,
        )));
        assert!(matches!(timeout_error(refused), Error::Imap(_)));
    }

    #[test]
    fn uid_set_joins_with_commas() {
        assert_eq!(uid_set(&[3, 9, 12]), "3,9,12");
    }

    #[test]
    fn starttls_reply_reads_tagged_status() {
        assert_eq!(starttls_reply(b"a0 OK Begin TLS\r"), Some(true));
        assert_eq!(starttls_reply(b"a0 ok\r"), Some(true));
        assert_eq!(starttls_reply(b"a0 BAD unknown\r"), Some(false));
        assert_eq!(starttls_reply(b"* CAPABILITY IMAP4rev1\r"), None);
        assert_eq!(starttls_reply(b"a01 OK\r"), None);
    }

    struct FakeMessage {
        uid: u32,
        minutes_old: i64,
        arrives_on_poll: usize,
    }

    fn serve_fake_imap(uid_next: u32, messages: Vec<FakeMessage>) -> u16 {
        use std::io::BufRead;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept()?;
            let mut writer = stream.try_clone()?;
            let mut reader = io::BufReader::new(stream);
            let now = OffsetDateTime::now_utc();
            let format = time::macros::format_description!(
                "[day]-[month repr:short]-[year] [hour]:[minute]:[second] +0000"
            );
            let mut searches = 0;
            writer.write_all(b"* OK ready\r\n")?;
            let mut line = String::new();
            while reader.read_line(&mut line)? > 0 {
                let (tag, command) = line.trim_end().split_once(' ').unwrap();
                let (tag, command) = (tag.to_string(), command.to_ascii_uppercase());
                line.clear();
                let mut reply = String::new();
                if command.starts_with("SELECT") {
                    reply.push_str(&format!("* OK [UIDNEXT {uid_next}] next\r\n"));
                } else if command.starts_with("UID SEARCH") {
                    searches += 1;
                    let uids: Vec<String> = messages
                        .iter()
                        .filter(|m| m.arrives_on_poll <= searches)
                        .map(|m| m.uid.to_string())
                        .collect();
                    reply.push_str(&format!("* SEARCH {}\r\n", uids.join(" ")));
                } else if command.contains("INTERNALDATE") {
                    for (seq, m) in messages.iter().enumerate() {
                        let at = (now - time::Duration::minutes(m.minutes_old))
                            .format(format)
                            .unwrap();
                        reply.push_str(&format!(
                            "* {} FETCH (UID {} INTERNALDATE \"{at}\")\r\n",
                            seq + 1,
                            m.uid
                        ));
                    }
                } else if command.contains("RFC822") {
                    let uid: u32 = command.split(' ').nth(2).unwrap().parse().unwrap();
                    let body = format!("Subject: code\r\n\r\nYour code is {uid}00000\r\n");
                    reply.push_str(&format!(
                        "* 1 FETCH (UID {uid} RFC822 {{{}}}\r\n{body})\r\n",
                        body.len()
                    ));
                } else if command.starts_with("LOGOUT") {
                    writer.write_all(format!("* BYE\r\n{tag} OK done\r\n").as_bytes())?;
                    break;
                }
                reply.push_str(&format!("{tag} OK done\r\n"));
                writer.write_all(reply.as_bytes())?;
            }
            Ok::<_, io::Error>(())
        });
        port
    }

    fn fake_client(port: u16) -> ImapClient {
        let config = ImapConfig::new("127.0.0.1", port, "user", "pass").tls(false);
        ImapClient::connect_with_timeout(&config, Duration::from_secs(5)).unwrap()
    }

    fn quick_wait() -> WaitOptions {
        WaitOptions::new(Duration::from_millis(400), Duration::from_millis(20))
    }

    #[test]
    fn since_minutes_skips_newer_uid_with_stale_internal_date() {
        let port = serve_fake_imap(
            3,
            vec![
                FakeMessage {
                    uid: 1,
                    minutes_old: 1,
                    arrives_on_poll: 0,
                },
                FakeMessage {
                    uid: 2,
                    minutes_old: 120,
                    arrives_on_poll: 0,
                },
            ],
        );
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = fake_client(port)
            .wait_for_message(&criteria, &quick_wait())
            .unwrap();
        assert_eq!(msg.uid, 1);
    }

    #[test]
    fn since_minutes_with_only_stale_mail_times_out() {
        let port = serve_fake_imap(
            2,
            vec![FakeMessage {
                uid: 1,
                minutes_old: 30,
                arrives_on_poll: 0,
            }],
        );
        let criteria = SearchCriteria::new().since_minutes(10);
        let result = fake_client(port).wait_for_message(&criteria, &quick_wait());
        assert!(
            matches!(result, Err(Error::Timeout)),
            "{:?}",
            result.map(|m| m.uid)
        );
    }

    #[test]
    fn wait_after_mark_ignores_mail_already_in_mailbox() {
        let port = serve_fake_imap(
            8,
            vec![
                FakeMessage {
                    uid: 7,
                    minutes_old: 0,
                    arrives_on_poll: 0,
                },
                FakeMessage {
                    uid: 8,
                    minutes_old: 0,
                    arrives_on_poll: 3,
                },
            ],
        );
        let mut client = fake_client(port);
        let mark = client.mark().unwrap();
        assert_eq!(mark.next_uid(), 8);
        let options = WaitOptions::new(Duration::from_secs(5), Duration::from_millis(10));
        let msg = client
            .wait_for_message_after(&SearchCriteria::new(), &options, mark)
            .unwrap();
        assert_eq!(msg.uid, 8);
        assert!(msg.body_text.unwrap().contains("800000"));
    }

    #[test]
    fn stalled_server_times_out_within_deadline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || listener.accept().map(|(stream, _)| stream));
        let config = ImapConfig::new("127.0.0.1", port, "user", "pass").tls(false);
        let started = Instant::now();
        let result = ImapClient::connect_with_timeout(&config, Duration::from_millis(300));
        assert!(matches!(result, Err(Error::Timeout)), "{:?}", result.err());
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(server.join());
    }

    #[test]
    fn stalled_starttls_server_times_out_within_deadline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept()?;
            stream.write_all(b"* OK ready\r\n")?;
            std::thread::sleep(Duration::from_secs(1));
            Ok::<_, io::Error>(())
        });
        let config = ImapConfig::new("127.0.0.1", port, "user", "pass");
        let started = Instant::now();
        let result = ImapClient::connect_with_timeout(&config, Duration::from_millis(300));
        assert!(matches!(result, Err(Error::Timeout)), "{:?}", result.err());
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(server.join());
    }

    #[test]
    fn escape_imap_quotes_and_backslash() {
        assert_eq!(escape_imap(r#"test"val"#), r#"test\"val"#);
        assert_eq!(escape_imap(r"back\slash"), r"back\\slash");
    }

    #[test]
    fn escape_imap_strips_control_chars() {
        assert_eq!(escape_imap("hello\x00world\nok"), "helloworldok");
    }

    #[test]
    fn parse_plain_text_message() {
        let raw = b"From: sender@test.com\r\nSubject: Hello\r\nContent-Type: text/plain\r\n\r\nBody text here";
        let msg = parse_message(42, raw.to_vec()).unwrap();
        assert_eq!(msg.uid, 42);
        assert_eq!(msg.subject.as_deref(), Some("Hello"));
        assert_eq!(msg.from.as_deref(), Some("sender@test.com"));
        assert!(msg.body_text.as_ref().unwrap().contains("Body text here"));
        assert!(msg.body_html.is_none());
    }

    #[test]
    fn parse_html_message() {
        let raw = b"Subject: Hi\r\nContent-Type: text/html\r\n\r\n<b>bold</b>";
        let msg = parse_message(1, raw.to_vec()).unwrap();
        assert!(msg.body_html.as_ref().unwrap().contains("<b>bold</b>"));
        assert!(msg.body_text.is_none());
    }

    #[test]
    fn allow_list_matches_whole_domain_labels_only() {
        for host in ["example.com", "sub.example.com", "EXAMPLE.com"] {
            assert!(host_matches_domain(host, "example.com"), "{host}");
        }
        assert!(host_matches_domain("sub.example.com", ".example.com"));
        for host in [
            "evil-example.com",
            "notexample.com",
            "example.com.evil.test",
        ] {
            assert!(!host_matches_domain(host, "example.com"), "{host}");
        }
        assert!(!host_matches_domain("example.com", ""));
    }
}
