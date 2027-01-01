use imap::extensions::idle::{SetReadTimeout, WaitOutcome};
use imap::types::UnsolicitedResponse;
use mailparse::{DispositionType, MailHeaderMap, ParsedMail};
use regex::Regex;
use std::collections::HashMap;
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
const IDLE_REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LISTEN: Duration = Duration::from_secs(2);
const MAX_LOSSES_IN_A_ROW: u32 = 3;
const MAX_PRE_TLS_LINE: usize = 8192;
const STARTTLS_TAG: &str = "a0";
const FIRST_DATE_BLOCK: usize = 200;
const MAX_DATE_BLOCK: usize = 10_000;
const DATE_BLOCK_GROWTH: usize = 4;
const MAX_UID_SET_BYTES: usize = 7_900;

type ReceivedDates = HashMap<u32, i64>;

#[derive(Default)]
struct Watch {
    dates: ReceivedDates,
    losses: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heard {
    News,
    Nothing,
    CannotListen,
}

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
    config: ImapConfig,
    io_timeout: Duration,
    broken: bool,
    message_count: u32,
    announces_mail: Option<bool>,
}

impl Drop for ImapClient {
    fn drop(&mut self) {
        if !self.broken && arm_socket(&self.socket, Instant::now() + LOGOUT_TIMEOUT).is_ok() {
            let _ = self.session.run_command("LOGOUT");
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
            let mailbox = session.select(&config.mailbox)?;
            Ok((session, mailbox.exists))
        })();
        match opened.map_err(timeout_error) {
            Ok((session, message_count)) => Ok(Self {
                session,
                socket,
                config: config.clone(),
                io_timeout: timeout,
                broken: false,
                message_count,
                announces_mail: None,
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
            let mailbox = client.session.select(&client.config.mailbox)?;
            client.message_count = mailbox.exists;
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
        let deadline = Instant::now() + self.io_timeout;
        self.poll_until(criteria, None, deadline, &mut ReceivedDates::new())
    }

    fn wait(
        &mut self,
        criteria: &SearchCriteria,
        options: &WaitOptions,
        mark: Option<MailboxMark>,
    ) -> Result<EmailMessage> {
        let deadline = Instant::now() + options.timeout;
        let mut watch = Watch::default();
        loop {
            if let Some(msg) = self.look(criteria, mark, deadline, &mut watch)? {
                return Ok(msg);
            }
            let pause = next_pause(deadline, options.poll_interval).ok_or(Error::Timeout)?;
            let next_look = Instant::now() + pause;
            while let Some(rest) = time_until(next_look) {
                match self.listen(rest) {
                    Heard::News => break,
                    Heard::Nothing => {}
                    Heard::CannotListen => std::thread::sleep(rest),
                }
            }
        }
    }

    fn look(
        &mut self,
        criteria: &SearchCriteria,
        mark: Option<MailboxMark>,
        deadline: Instant,
        watch: &mut Watch,
    ) -> Result<Option<EmailMessage>> {
        let looked = if self.broken {
            self.reopen(deadline)
        } else {
            Ok(())
        }
        .and_then(|()| self.poll_until(criteria, mark, deadline, &mut watch.dates));
        match looked {
            Err(error)
                if self.broken
                    && connection_failed(&error)
                    && watch.losses < MAX_LOSSES_IN_A_ROW =>
            {
                watch.losses += 1;
                Ok(None)
            }
            Ok(found) => {
                watch.losses = 0;
                Ok(found)
            }
            Err(error) => Err(error),
        }
    }

    fn reopen(&mut self, deadline: Instant) -> Result<()> {
        let limit = time_until(deadline)
            .ok_or(Error::Timeout)?
            .min(self.io_timeout);
        let mut fresh = Self::connect_with_timeout(&self.config, limit)?;
        fresh.io_timeout = self.io_timeout;
        fresh.announces_mail = self.announces_mail;
        *self = fresh;
        Ok(())
    }

    fn listen(&mut self, pause: Duration) -> Heard {
        if self.broken {
            return Heard::CannotListen;
        }
        if self.mail_came_during_last_command() {
            return Heard::News;
        }
        if !self.server_announces_mail() {
            return Heard::CannotListen;
        }
        self.idle(pause.min(MAX_LISTEN))
    }

    fn mail_came_during_last_command(&mut self) -> bool {
        let count = &mut self.message_count;
        self.session
            .take_all_unsolicited()
            .filter(|response| announces_new_mail(count, response))
            .count()
            > 0
    }

    fn server_announces_mail(&mut self) -> bool {
        if let Some(known) = self.announces_mail {
            return known;
        }
        let asked = self.guarded(Instant::now() + IDLE_REPLY_TIMEOUT, |client| {
            Ok(client.session.capabilities()?.has_str("IDLE"))
        });
        *self.announces_mail.insert(asked.unwrap_or(false))
    }

    fn idle(&mut self, pause: Duration) -> Heard {
        if arm_socket(&self.socket, Instant::now() + IDLE_REPLY_TIMEOUT).is_err() {
            return Heard::CannotListen;
        }
        let until = Instant::now() + pause;
        let count = &mut self.message_count;
        let mut idle = self.session.idle();
        idle.timeout(pause).keepalive(false);
        let waited = idle.wait_while(|response| {
            !announces_new_mail(count, &response) && time_until(until).is_some()
        });
        let closing = Instant::now() + LOGOUT_TIMEOUT;
        if waited.is_err() || arm_socket(&self.socket, closing).is_err() {
            let _ = self.socket.shutdown(Shutdown::Both);
            drop(idle);
            self.broken = true;
            self.announces_mail = Some(false);
            return Heard::CannotListen;
        }
        drop(idle);
        self.broken = time_until(closing).is_none();
        match waited {
            Ok(WaitOutcome::MailboxChanged) => Heard::News,
            _ => Heard::Nothing,
        }
    }

    fn poll_until(
        &mut self,
        criteria: &SearchCriteria,
        mark: Option<MailboxMark>,
        deadline: Instant,
        dates: &mut ReceivedDates,
    ) -> Result<Option<EmailMessage>> {
        let deadline = deadline.min(Instant::now() + self.io_timeout);
        self.guarded(deadline, |client| {
            client.fetch_newest(criteria, mark, deadline, dates)
        })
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
        if result.as_ref().is_err_and(connection_failed) {
            self.broken = true;
        }
        result.map_err(timeout_error)
    }

    fn fetch_newest(
        &mut self,
        criteria: &SearchCriteria,
        mark: Option<MailboxMark>,
        deadline: Instant,
        dates: &mut ReceivedDates,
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
            Some(start) => {
                self.newest_received_since(candidates, start.unix_timestamp(), deadline, dates)?
            }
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

    fn newest_received_since(
        &mut self,
        mut uids: Vec<u32>,
        start: i64,
        deadline: Instant,
        dates: &mut ReceivedDates,
    ) -> Result<Option<u32>> {
        uids.retain(|uid| dates.get(uid).is_none_or(|at| *at >= start));
        uids.sort_unstable();
        let mut unread = uids.as_slice();
        let mut block_size = FIRST_DATE_BLOCK;
        while !unread.is_empty() {
            let (older, block) = split_newest_block(unread, block_size);
            arm_socket(&self.socket, deadline)?;
            let dated = self.internal_dates(block)?;
            if let Some(uid) = newest_within(dated.iter().copied(), start) {
                return Ok(Some(uid));
            }
            dates.extend(dated.iter().filter_map(|(uid, at)| Some((*uid, (*at)?))));
            unread = older;
            block_size = (block_size * DATE_BLOCK_GROWTH).min(MAX_DATE_BLOCK);
        }
        Ok(None)
    }

    fn internal_dates(&mut self, sorted_uids: &[u32]) -> Result<Vec<(u32, Option<i64>)>> {
        let fetches = self
            .session
            .uid_fetch(uid_set(sorted_uids), "(UID INTERNALDATE)")?;
        Ok(fetches
            .iter()
            .filter_map(|fetch| {
                let uid = fetch.uid?;
                sorted_uids
                    .binary_search(&uid)
                    .is_ok()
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

fn connection_failed(error: &Error) -> bool {
    matches!(
        error,
        Error::Timeout
            | Error::Imap(
                imap::Error::Io(_)
                    | imap::Error::ConnectionLost
                    | imap::Error::Bye(_)
                    | imap::Error::TagMismatch(_)
                    | imap::Error::Parse(_)
            )
    )
}

fn announces_new_mail(message_count: &mut u32, response: &UnsolicitedResponse) -> bool {
    match response {
        UnsolicitedResponse::Exists(count) => {
            let grew = *count > *message_count;
            *message_count = *count;
            grew
        }
        UnsolicitedResponse::Expunge(_) => {
            *message_count = message_count.saturating_sub(1);
            false
        }
        _ => false,
    }
}

fn time_until(deadline: Instant) -> Option<Duration> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    (!remaining.is_zero()).then_some(remaining)
}

fn next_pause(deadline: Instant, poll_interval: Duration) -> Option<Duration> {
    time_until(deadline).map(|remaining| poll_interval.min(remaining))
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

fn consecutive_runs(sorted_uids: &[u32]) -> impl DoubleEndedIterator<Item = &[u32]> {
    sorted_uids.chunk_by(|a, b| b - a == 1)
}

fn uid_range(run: &[u32]) -> String {
    match run {
        [first, .., last] => format!("{first}:{last}"),
        _ => run.iter().map(u32::to_string).collect(),
    }
}

fn uid_set(sorted_uids: &[u32]) -> String {
    consecutive_runs(sorted_uids)
        .map(uid_range)
        .collect::<Vec<_>>()
        .join(",")
}

fn split_newest_block(sorted_uids: &[u32], max_len: usize) -> (&[u32], &[u32]) {
    let newest = &sorted_uids[sorted_uids.len().saturating_sub(max_len)..];
    let mut set_bytes = 0;
    let block_len: usize = consecutive_runs(newest)
        .rev()
        .take_while(|run| {
            set_bytes += uid_range(run).len() + 1;
            set_bytes <= MAX_UID_SET_BYTES
        })
        .map(<[u32]>::len)
        .sum();
    sorted_uids.split_at(sorted_uids.len() - block_len)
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

fn shown_parts<'a>(mail: &'a ParsedMail<'a>) -> Vec<&'a ParsedMail<'a>> {
    mail.subparts
        .iter()
        .filter(|part| part.get_content_disposition().disposition != DispositionType::Attachment)
        .flat_map(|part| std::iter::once(part).chain(shown_parts(part)))
        .collect()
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
        for part in shown_parts(&parsed) {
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
            let mut watch = Watch::default();
            loop {
                let criteria = criteria.clone();
                let mut kept = std::mem::take(&mut watch);
                let polled;
                (polled, watch) = self
                    .run(move |client| {
                        let polled = client.look(&criteria, mark, deadline, &mut kept)?;
                        Ok((polled, kept))
                    })
                    .await?;
                if let Some(msg) = polled {
                    return Ok(msg);
                }
                let pause = next_pause(deadline, interval).ok_or(Error::Timeout)?;
                let next_look = Instant::now() + pause;
                while let Some(rest) = time_until(next_look) {
                    match self.run(move |client| Ok(client.listen(rest))).await? {
                        Heard::News => break,
                        Heard::Nothing => {}
                        Heard::CannotListen => tokio::time::sleep(rest).await,
                    }
                }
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
    use std::sync::Mutex;

    const SERVER_LINE_LIMIT: usize = 8_000;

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
    fn uid_set_joins_runs_with_commas() {
        assert_eq!(uid_set(&[3, 9, 12]), "3,9,12");
        assert_eq!(uid_set(&[3, 4, 9, 11, 12, 13]), "3:4,9,11:13");
        assert_eq!(uid_set(&[u32::MAX - 1, u32::MAX]), "4294967294:4294967295");
    }

    #[test]
    fn date_blocks_cover_every_uid_once_within_the_command_limit() {
        let gapped: Vec<u32> = (0..20_000).map(|i| u32::MAX - 60_000 + i * 3).collect();
        let consecutive: Vec<u32> = (1..=20_000).collect();
        for uids in [gapped, consecutive] {
            let mut unread = uids.as_slice();
            let mut covered: Vec<u32> = Vec::new();
            while !unread.is_empty() {
                let (older, block) = split_newest_block(unread, MAX_DATE_BLOCK);
                assert!(!block.is_empty() && block.len() <= MAX_DATE_BLOCK);
                assert!(uid_set(block).len() <= MAX_UID_SET_BYTES);
                covered.extend(block.iter().rev());
                unread = older;
            }
            covered.reverse();
            assert_eq!(covered, uids);
        }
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

    fn serve_imap(mut reply_to: impl FnMut(&str) -> String + Send + 'static) -> u16 {
        use std::io::BufRead;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept()?;
            let mut writer = stream.try_clone()?;
            let mut reader = io::BufReader::new(stream);
            writer.write_all(b"* OK ready\r\n")?;
            let mut line = String::new();
            while reader.read_line(&mut line)? > 0 {
                let (tag, command) = line.trim_end().split_once(' ').unwrap();
                let (tag, command) = (tag.to_string(), command.to_ascii_uppercase());
                let too_long = line.len() > SERVER_LINE_LIMIT;
                line.clear();
                if too_long {
                    writer.write_all(format!("{tag} BAD Too long argument\r\n").as_bytes())?;
                    continue;
                }
                if command.starts_with("LOGOUT") {
                    writer.write_all(format!("* BYE\r\n{tag} OK done\r\n").as_bytes())?;
                    break;
                }
                let reply = reply_to(&command);
                writer.write_all(format!("{reply}{tag} OK done\r\n").as_bytes())?;
            }
            Ok::<_, io::Error>(())
        });
        port
    }

    fn requested_uids(command: &str) -> Vec<u32> {
        let set = command.split(' ').nth(2).unwrap();
        set.split(',')
            .flat_map(|range| {
                let (first, last) = range.split_once(':').unwrap_or((range, range));
                first.parse().unwrap()..=last.parse().unwrap()
            })
            .collect()
    }

    fn search_reply(uids: impl IntoIterator<Item = u32>) -> String {
        let uids: Vec<String> = uids.into_iter().map(|uid| uid.to_string()).collect();
        format!("* SEARCH {}\r\n", uids.join(" "))
    }

    fn date_reply(uid: u32, minutes_old: i64) -> String {
        let at = (OffsetDateTime::now_utc() - time::Duration::minutes(minutes_old))
            .format(time::macros::format_description!(
                "[day]-[month repr:short]-[year] [hour]:[minute]:[second] +0000"
            ))
            .unwrap();
        format!("* {uid} FETCH (UID {uid} INTERNALDATE \"{at}\")\r\n")
    }

    fn body_reply(command: &str) -> String {
        let uid = requested_uids(command)[0];
        let body = format!("Subject: code\r\n\r\nYour code is {uid}00000\r\n");
        format!(
            "* 1 FETCH (UID {uid} RFC822 {{{}}}\r\n{body})\r\n",
            body.len()
        )
    }

    fn serve_fake_imap(uid_next: u32, messages: Vec<FakeMessage>) -> u16 {
        let mut searches = 0;
        serve_imap(move |command| {
            if command.starts_with("SELECT") {
                format!("* OK [UIDNEXT {uid_next}] next\r\n")
            } else if command.starts_with("UID SEARCH") {
                searches += 1;
                let arrived = messages.iter().filter(|m| m.arrives_on_poll <= searches);
                search_reply(arrived.map(|m| m.uid))
            } else if command.contains("INTERNALDATE") {
                let requested = requested_uids(command);
                messages
                    .iter()
                    .filter(|m| requested.contains(&m.uid))
                    .map(|m| date_reply(m.uid, m.minutes_old))
                    .collect()
            } else if command.contains("RFC822") {
                body_reply(command)
            } else {
                String::new()
            }
        })
    }

    #[derive(Default)]
    struct SharedMailbox {
        searchable: Vec<u32>,
        minutes_old: HashMap<u32, i64>,
        arrivals: HashMap<usize, (u32, i64)>,
        searches: usize,
        date_requests: Vec<Vec<u32>>,
    }

    impl SharedMailbox {
        fn holding(messages: impl IntoIterator<Item = (u32, i64)>) -> Arc<Mutex<Self>> {
            let minutes_old: HashMap<u32, i64> = messages.into_iter().collect();
            Arc::new(Mutex::new(Self {
                searchable: minutes_old.keys().copied().collect(),
                minutes_old,
                ..Self::default()
            }))
        }

        fn reply_to(&mut self, command: &str) -> String {
            if command.starts_with("UID SEARCH") {
                self.searches += 1;
                if let Some((uid, minutes_old)) = self.arrivals.remove(&self.searches) {
                    self.searchable.push(uid);
                    self.minutes_old.insert(uid, minutes_old);
                }
                search_reply(self.searchable.iter().copied())
            } else if command.contains("INTERNALDATE") {
                let requested = requested_uids(command);
                let reply = requested
                    .iter()
                    .filter_map(|uid| Some(date_reply(*uid, *self.minutes_old.get(uid)?)))
                    .collect();
                self.date_requests.push(requested);
                reply
            } else if command.contains("RFC822") {
                body_reply(command)
            } else {
                String::new()
            }
        }
    }

    fn client_of(mailbox: &Arc<Mutex<SharedMailbox>>) -> ImapClient {
        let mailbox = Arc::clone(mailbox);
        fake_client(serve_imap(move |command| {
            mailbox.lock().unwrap().reply_to(command)
        }))
    }

    fn patient_wait() -> WaitOptions {
        WaitOptions::new(Duration::from_secs(60), Duration::from_millis(1))
    }

    #[test]
    fn stale_mail_has_its_date_read_once_per_wait() {
        let mailbox = SharedMailbox::holding((1..=5_000).map(|i| (i * 2, 60)));
        mailbox.lock().unwrap().arrivals.insert(6, (10_001, 0));
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = client_of(&mailbox)
            .wait_for_message(&criteria, &patient_wait())
            .unwrap();
        assert_eq!(msg.uid, 10_001);
        let mailbox = mailbox.lock().unwrap();
        assert_eq!(mailbox.searches, 6);
        let requested: usize = mailbox.date_requests.iter().map(Vec::len).sum();
        assert_eq!(requested, 5_001);
    }

    #[test]
    fn fresh_newest_mail_is_found_without_reading_older_dates() {
        let mailbox = SharedMailbox::holding((1..=5_000).map(|uid| (uid, 0)));
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = client_of(&mailbox).fetch_latest(&criteria).unwrap();
        assert_eq!(msg.unwrap().uid, 5_000);
        let mailbox = mailbox.lock().unwrap();
        assert_eq!(mailbox.date_requests.len(), 1);
        assert_eq!(mailbox.date_requests[0].len(), FIRST_DATE_BLOCK);
    }

    #[test]
    fn many_matches_fit_the_server_command_limit() {
        let stale = (2..=20_000).map(|i| (i * 7, 60));
        let mailbox = SharedMailbox::holding(stale.chain([(7, 0)]));
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = client_of(&mailbox)
            .wait_for_message(&criteria, &patient_wait())
            .unwrap();
        assert_eq!(msg.uid, 7);
    }

    #[test]
    fn newest_uid_in_the_window_wins_whatever_the_date_order() {
        let mut state = 7_u32;
        let mut random = move |below: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) % below
        };
        for round in 0..40 {
            let size = 1 + random(3_000);
            let fresh_one_in = 1 + random(2 * size);
            let mut uid = 0;
            let messages: Vec<(u32, i64)> = (0..size)
                .map(|_| {
                    uid += 1 + random(3);
                    let fresh = random(fresh_one_in) == 0;
                    let minutes_old = if fresh { random(9) } else { 11 + random(2_000) };
                    (uid, i64::from(minutes_old))
                })
                .collect();
            let expected = messages
                .iter()
                .filter(|(_, minutes_old)| *minutes_old < 10)
                .map(|(uid, _)| *uid)
                .max();
            let mailbox = SharedMailbox::holding(messages);
            let criteria = SearchCriteria::new().since_minutes(10);
            let found = client_of(&mailbox).fetch_latest(&criteria).unwrap();
            assert_eq!(found.map(|msg| msg.uid), expected, "round {round}");
        }
    }

    #[test]
    fn reading_many_date_blocks_stops_at_the_deadline() {
        let messages: HashMap<u32, i64> = (1..=20_000).map(|i| (i * 7, 60)).collect();
        let mailbox = SharedMailbox::holding(messages.clone());
        let served = Arc::clone(&mailbox);
        let mut client = fake_client(serve_imap(move |command| {
            std::thread::sleep(Duration::from_millis(20));
            served.lock().unwrap().reply_to(command)
        }));
        let criteria = SearchCriteria::new().since_minutes(10);
        let options = WaitOptions::new(Duration::from_millis(100), Duration::from_millis(1));
        let result = client.wait_for_message(&criteria, &options);
        assert!(matches!(result, Err(Error::Timeout)));
        let requested: usize = mailbox
            .lock()
            .unwrap()
            .date_requests
            .iter()
            .map(Vec::len)
            .sum();
        assert!(requested < messages.len(), "{requested}");
    }

    #[test]
    fn mail_arriving_below_known_stale_uids_is_found() {
        let mailbox = SharedMailbox::holding((100..=900).map(|uid| (uid, 60)));
        mailbox.lock().unwrap().arrivals.insert(3, (50, 0));
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = client_of(&mailbox)
            .wait_for_message(&criteria, &patient_wait())
            .unwrap();
        assert_eq!(msg.uid, 50);
    }

    #[test]
    fn mail_expunged_before_its_date_is_read_is_skipped() {
        let mailbox = SharedMailbox::holding([(1, 60), (2, 0)]);
        mailbox.lock().unwrap().searchable.push(3);
        let criteria = SearchCriteria::new().since_minutes(10);
        let msg = client_of(&mailbox).fetch_latest(&criteria).unwrap();
        assert_eq!(msg.unwrap().uid, 2);
    }

    #[test]
    fn known_dates_do_not_outlive_the_wait() {
        let mailbox = SharedMailbox::holding([(1, 60)]);
        let mut client = client_of(&mailbox);
        let criteria = SearchCriteria::new().since_minutes(10);
        let single_poll = WaitOptions::new(Duration::from_secs(2), Duration::from_secs(2));
        let first = client.wait_for_message(&criteria, &single_poll);
        assert!(matches!(first, Err(Error::Timeout)));
        mailbox.lock().unwrap().minutes_old.insert(1, 0);
        client.mark().unwrap();
        let second = client.wait_for_message(&criteria, &patient_wait()).unwrap();
        assert_eq!(second.uid, 1);
    }

    #[derive(Clone, Copy)]
    enum Delivery {
        AnnouncedWhileIdle,
        AfterCutConnection,
        AfterMixedUpAnswer,
        NeverAsEveryConnectionIsCut,
    }

    fn serve_one_late_mail(delivery: Delivery) -> (u16, Arc<Mutex<usize>>) {
        use std::io::BufRead;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&connections);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut writer = stream?;
                let mut lines = io::BufReader::new(writer.try_clone()?).lines();
                *counted.lock().unwrap() += 1;
                let first = *counted.lock().unwrap() == 1;
                let (cut, mut arrived) = match delivery {
                    Delivery::AnnouncedWhileIdle => (false, false),
                    Delivery::AfterCutConnection => (first, !first),
                    Delivery::AfterMixedUpAnswer => (false, !first),
                    Delivery::NeverAsEveryConnectionIsCut => (true, false),
                };
                writer.write_all(b"* OK ready\r\n")?;
                while let Some(Ok(line)) = lines.next() {
                    let (tag, command) = line.split_once(' ').unwrap();
                    let reply = if command.starts_with("CAPABILITY") {
                        "* CAPABILITY IMAP4rev1 IDLE\r\n".to_string()
                    } else if command.starts_with("SELECT") {
                        "* 4 EXISTS\r\n".to_string()
                    } else if command.starts_with("UID SEARCH") {
                        if cut {
                            break;
                        }
                        if first && matches!(delivery, Delivery::AfterMixedUpAnswer) {
                            writer.write_all(b"a0 OK an earlier answer\r\n")?;
                            break;
                        }
                        search_reply(arrived.then_some(5))
                    } else if command.starts_with("UID FETCH") {
                        body_reply(command)
                    } else if command.starts_with("IDLE") {
                        writer.write_all(b"+ idling\r\n* 5 EXISTS\r\n")?;
                        arrived = true;
                        lines.next();
                        String::new()
                    } else {
                        String::new()
                    };
                    writer.write_all(format!("{reply}{tag} OK done\r\n").as_bytes())?;
                }
            }
            Ok::<_, io::Error>(())
        });
        (port, connections)
    }

    #[test]
    fn announced_mail_is_read_without_waiting_for_the_next_poll() {
        let (port, _) = serve_one_late_mail(Delivery::AnnouncedWhileIdle);
        let options = WaitOptions::new(Duration::from_secs(20), Duration::from_secs(60));
        let msg = fake_client(port)
            .wait_for_message(&SearchCriteria::new(), &options)
            .unwrap();
        assert_eq!(msg.uid, 5);
    }

    #[test]
    fn a_wait_goes_on_after_its_connection_is_cut() {
        let (port, connections) = serve_one_late_mail(Delivery::AfterCutConnection);
        let msg = fake_client(port)
            .wait_for_message(&SearchCriteria::new(), &patient_wait())
            .unwrap();
        assert_eq!(msg.uid, 5);
        assert_eq!(*connections.lock().unwrap(), 2);
    }

    #[test]
    fn a_wait_goes_on_over_a_new_connection_after_an_answer_to_another_command() {
        let (port, connections) = serve_one_late_mail(Delivery::AfterMixedUpAnswer);
        let msg = fake_client(port)
            .wait_for_message(&SearchCriteria::new(), &patient_wait())
            .unwrap();
        assert_eq!(msg.uid, 5);
        assert_eq!(*connections.lock().unwrap(), 2);
    }

    #[test]
    fn a_wait_gives_up_when_every_connection_is_cut() {
        let (port, connections) = serve_one_late_mail(Delivery::NeverAsEveryConnectionIsCut);
        let result = fake_client(port).wait_for_message(&SearchCriteria::new(), &patient_wait());
        assert!(matches!(result, Err(Error::Imap(_))), "{result:?}");
        assert_eq!(*connections.lock().unwrap(), 4);
    }

    #[test]
    fn only_a_growing_message_count_announces_mail() {
        let mut count = 4;
        let mut news = |response| announces_new_mail(&mut count, &response);
        assert!(!news(UnsolicitedResponse::Exists(4)));
        assert!(!news(UnsolicitedResponse::Expunge(2)));
        assert!(news(UnsolicitedResponse::Exists(4)));
        assert!(!news(UnsolicitedResponse::Recent(1)));
    }

    #[cfg(feature = "async")]
    #[test]
    fn an_async_wait_reads_announced_mail_and_survives_a_cut() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        for (delivery, poll) in [
            (Delivery::AnnouncedWhileIdle, Duration::from_secs(60)),
            (Delivery::AfterCutConnection, Duration::from_millis(1)),
        ] {
            let (port, _) = serve_one_late_mail(delivery);
            let config = ImapConfig::new("127.0.0.1", port, "user", "pass").tls(false);
            let options = WaitOptions::new(Duration::from_secs(20), poll);
            let msg = runtime
                .block_on(async {
                    let mut client = AsyncImapClient::connect(&config).await?;
                    client
                        .wait_for_message(&SearchCriteria::new(), &options)
                        .await
                })
                .unwrap();
            assert_eq!(msg.uid, 5);
        }
    }

    #[cfg(feature = "async")]
    #[test]
    fn async_wait_reads_stale_dates_once() {
        let mailbox = SharedMailbox::holding((1..=1_000).map(|uid| (uid, 60)));
        mailbox.lock().unwrap().arrivals.insert(3, (1_001, 0));
        let served = Arc::clone(&mailbox);
        let port = serve_imap(move |command| served.lock().unwrap().reply_to(command));
        let config = ImapConfig::new("127.0.0.1", port, "user", "pass").tls(false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let msg = runtime
            .block_on(async {
                let mut client = AsyncImapClient::connect(&config).await?;
                let criteria = SearchCriteria::new().since_minutes(10);
                client.wait_for_message(&criteria, &patient_wait()).await
            })
            .unwrap();
        assert_eq!(msg.uid, 1_001);
        let mailbox = mailbox.lock().unwrap();
        let requested: usize = mailbox.date_requests.iter().map(Vec::len).sum();
        assert_eq!(requested, 1_001);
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
    fn closing_says_goodbye_without_waiting_for_the_answer() {
        use std::io::BufRead;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut writer, _) = listener.accept()?;
            let mut commands = io::BufReader::new(writer.try_clone()?).lines();
            writer.write_all(b"* OK ready\r\n")?;
            while let Some(line) = commands.next().transpose()? {
                if line.ends_with("LOGOUT") {
                    return Ok(commands.next().is_none());
                }
                let (tag, _) = line.split_once(' ').unwrap();
                writer.write_all(format!("{tag} OK done\r\n").as_bytes())?;
            }
            Ok::<_, io::Error>(false)
        });
        let client = fake_client(port);
        let started = Instant::now();
        drop(client);
        assert!(started.elapsed() < LOGOUT_TIMEOUT);
        assert!(server.join().unwrap().unwrap());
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

    fn multipart(kind: &str, parts: &[String]) -> String {
        let boundary = format!("{kind}-{}", parts.concat().len());
        let parts: String = parts
            .iter()
            .map(|part| format!("--{boundary}\r\n{part}\r\n"))
            .collect();
        format!("Content-Type: multipart/{kind}; boundary=\"{boundary}\"\r\n\r\n{parts}--{boundary}--\r\n")
    }

    fn part(headers: &str, body: &str) -> String {
        format!("Content-Type: {headers}\r\n\r\n{body}")
    }

    fn parse(message: &str) -> EmailMessage {
        parse_message(1, format!("Subject: Your code\r\n{message}").into_bytes()).unwrap()
    }

    fn six_digits(message: &EmailMessage) -> Option<String> {
        extract_code(message, &Regex::new(r"\d{6}").unwrap())
    }

    #[test]
    fn the_text_beside_an_attachment_is_read_at_any_depth() {
        let text = part("text/plain", "Your code is 482913");
        let html = part(
            "text/html",
            "<p>482913</p><a href='https://example.com/verify'>Verify</a>",
        );
        let pdf = part(
            "application/pdf\r\nContent-Disposition: attachment",
            "JVBERi0=",
        );
        let related = multipart("related", &[html.clone(), part("image/png", "iVBOR")]);
        for body in [
            multipart("alternative", &[text.clone(), html]),
            multipart("alternative", &[text.clone(), related]),
        ] {
            let message = parse(&multipart("mixed", &[body, pdf.clone()]));
            assert_eq!(
                message.body_text.as_deref().unwrap().trim(),
                "Your code is 482913"
            );
            assert_eq!(six_digits(&message).as_deref(), Some("482913"));
            assert_eq!(
                extract_first_link(&message, &LinkFilter::default()).as_deref(),
                Some("https://example.com/verify")
            );
        }
        let deep = (0..20).fold(text, |inner, _| multipart("mixed", &[inner]));
        assert_eq!(six_digits(&parse(&deep)).as_deref(), Some("482913"));
    }

    #[test]
    fn an_attachment_is_never_the_message_text() {
        let attached = "text/plain\r\nContent-Disposition: attachment; filename=log.txt";
        let log = part(attached, "ticket 111111");
        let text = part("text/plain", "Your code is 482913");
        let forwarded = multipart("mixed", &[part("text/plain", "old code 222222")]).replacen(
            "\r\n\r\n",
            "\r\nContent-Disposition: attachment\r\n\r\n",
            1,
        );
        let message = parse(&multipart("mixed", &[log.clone(), forwarded, text]));
        assert_eq!(six_digits(&message).as_deref(), Some("482913"));
        assert!(parse(&multipart("mixed", &[log])).body_text.is_none());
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
