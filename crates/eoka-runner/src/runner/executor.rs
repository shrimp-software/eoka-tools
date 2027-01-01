use crate::config::actions::{
    EmailAction, EmailExtractAction, EmailFilterAction, ImapConfigAction, ScrollDirection,
    WaitForEmailAction,
};
use crate::config::{Action, Config, Params, PerformAction};
use crate::{Error, Result};
use eoka::{Browser, Page};
use eoka_email::{
    extract_code, extract_first_link, AsyncImapClient, ImapConfig, LinkFilter, SearchCriteria,
    WaitOptions,
};
use eoka_server::script::Answers;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tracing::{debug, info};

fn imap_config(a: &ImapConfigAction) -> ImapConfig {
    ImapConfig {
        host: a.host.clone(),
        port: a.port,
        tls: a.tls,
        username: a.username.clone(),
        password: a.password.clone(),
        mailbox: a.mailbox.clone(),
    }
}

const MIN_MAIL_PAUSE: Duration = Duration::from_millis(100);

const MAX_INCLUDE_DEPTH: usize = 10;

#[derive(Clone)]
pub struct ExecutionContext {
    pub operations: eoka_server::operations::OperationManager,
    pub answers: Arc<Mutex<Answers>>,
    pub browser: Option<Arc<Browser>>,
    pub moved_to: Arc<Mutex<Option<Page>>>,
    pub base_path: PathBuf,
    pub include_depth: usize,
    pub fast: bool,
}

impl ExecutionContext {
    pub fn new(base_path: impl Into<PathBuf>) -> Self {
        Self {
            operations: Default::default(),
            answers: Arc::default(),
            browser: None,
            moved_to: Arc::default(),
            base_path: base_path.into(),
            include_depth: 0,
            fast: false,
        }
    }

    pub fn child(&self, new_base: impl Into<PathBuf>) -> Result<Self> {
        if self.include_depth >= MAX_INCLUDE_DEPTH {
            return Err(Error::Config(format!(
                "maximum include depth ({MAX_INCLUDE_DEPTH}) exceeded"
            )));
        }
        Ok(Self {
            operations: self.operations.clone(),
            answers: self.answers.clone(),
            browser: self.browser.clone(),
            moved_to: self.moved_to.clone(),
            base_path: new_base.into(),
            include_depth: self.include_depth + 1,
            fast: self.fast,
        })
    }

    pub fn resolve_path(&self, path: &str) -> PathBuf {
        let path = Path::new(path);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.base_path.join(path)
        }
    }
}

async fn execute_all(page: &Page, actions: &[Action], ctx: &ExecutionContext) -> Result<()> {
    for action in actions {
        Box::pin(execute_with_context(page, action, ctx)).await?;
    }
    Ok(())
}

pub async fn execute_with_context(
    page: &Page,
    action: &Action,
    ctx: &ExecutionContext,
) -> Result<()> {
    let moved_to = ctx.moved_to.lock().await.clone();
    let page = moved_to.as_ref().unwrap_or(page);
    match action {
        Action::Perform(_)
        | Action::Goto(_)
        | Action::Back
        | Action::Forward
        | Action::Reload
        | Action::Click(_)
        | Action::TryClick(_)
        | Action::Fill(_)
        | Action::Type(_)
        | Action::Clear(_)
        | Action::Select(_)
        | Action::PressKey(_)
        | Action::Hover(_)
        | Action::ScrollTo(_) => {
            let (request, optional) = super::operations::prepare(action)?;
            match action {
                Action::Perform(perform) => {
                    let PerformAction {
                        frame,
                        fallback,
                        row,
                        ..
                    } = perform.as_ref();
                    super::operations::perform(page, ctx, request, frame.as_ref(), fallback, row)
                        .await?;
                }
                _ => {
                    super::operations::run(page, ctx, request, optional).await?;
                }
            }
        }
        Action::Wait(a) => {
            debug!("wait: {}ms", a.ms);
            tokio::time::sleep(Duration::from_millis(a.ms)).await;
        }
        Action::WaitForNetworkIdle(a) => {
            debug!(
                "wait_for_network_idle: idle={}ms, timeout={}ms",
                a.idle_ms, a.timeout_ms
            );
            page.wait_until(eoka::Expectation::network_idle(Duration::from_millis(
                a.idle_ms,
            )))
            .timeout(Duration::from_millis(a.timeout_ms))
            .await?;
        }
        Action::WaitForText(a) => {
            debug!("wait_for_text: '{}'", a.text);
            page.wait_until(eoka::Expectation::visible(eoka::LocatorSpec::text(&a.text)))
                .timeout(Duration::from_millis(a.timeout_ms))
                .await?;
        }
        Action::WaitForUrl(a) => {
            debug!("wait_for_url: contains '{}'", a.contains);
            page.wait_until(eoka::Expectation::url_contains(&a.contains))
                .timeout(Duration::from_millis(a.timeout_ms))
                .await?;
        }
        Action::WaitForEmail(a) => {
            wait_for_email(page, a).await?;
        }
        Action::TryClickAny(a) => {
            debug!(
                "try_click_any: {:?}",
                a.texts.as_ref().or(a.selectors.as_ref())
            );
            super::operations::try_click_any(page, a, ctx).await?;
        }
        Action::SetCookie(a) => {
            debug!("set_cookie: {}={}", a.name, a.value);
            let mut cookie =
                eoka::SessionCookie::new(&a.name, &a.value, a.domain.clone().unwrap_or_default());
            if let Some(path) = &a.path {
                cookie.path.clone_from(path);
            }
            page.set_cookies([cookie]).await?;
        }
        Action::DeleteCookie(a) => {
            debug!("delete_cookie: {}", a.name);
            page.delete_cookie(&a.name, a.domain.as_deref()).await?;
        }
        Action::Execute(a) => {
            debug!("execute: {}...", a.js.chars().take(50).collect::<String>());
            page.eval(&a.js).discard().await?;
        }
        Action::Screenshot(a) => {
            info!("screenshot: {}", a.path);
            super::policy::ensure_writable(&a.path)?;
            let data = page.screenshot().await?;
            tokio::fs::write(&a.path, data).await?;
        }
        Action::Log(a) => {
            info!("[log] {}", a.message);
        }
        Action::AssertText(a) => {
            debug!("assert_text: '{}'", a.text);
            let text = page.text().await?;
            if !text.contains(&a.text) {
                return Err(Error::AssertionFailed(format!(
                    "text '{}' not found",
                    a.text
                )));
            }
        }
        Action::AssertUrl(a) => {
            debug!("assert_url: contains '{}'", a.contains);
            let url = page.url().await?;
            if !url.contains(&a.contains) {
                return Err(Error::AssertionFailed(format!(
                    "url does not contain '{}'",
                    a.contains
                )));
            }
        }
        Action::Scroll(a) => {
            debug!("scroll: {:?} x{}", a.direction, a.amount);
            scroll(page, &a.direction, a.amount).await?;
        }
        Action::WaitFor(a) => {
            debug!("wait_for: {}", a.selector);
            wait_attached(page, &a.selector, Duration::from_millis(a.timeout_ms)).await?;
        }
        Action::WaitForVisible(a) => {
            debug!("wait_for_visible: {}", a.selector);
            page.wait_until(eoka::Expectation::visible(eoka::LocatorSpec::css(
                &a.selector,
            )))
            .timeout(Duration::from_millis(a.timeout_ms))
            .await?;
        }
        Action::WaitForHidden(a) => {
            debug!("wait_for_hidden: {}", a.selector);
            page.wait_until(eoka::Expectation::hidden(eoka::LocatorSpec::css(
                &a.selector,
            )))
            .timeout(Duration::from_millis(a.timeout_ms))
            .await?;
        }
        Action::IfTextExists(a) => {
            let text = page.text().await?;
            let exists = text.contains(&a.text);
            debug!("if_text_exists '{}': {}", a.text, exists);
            let actions = if exists {
                &a.then_actions
            } else {
                &a.else_actions
            };
            execute_all(page, actions, ctx).await?;
        }
        Action::IfSelectorExists(a) => {
            let exists = match page.locator(&a.selector).element().await {
                Ok(_) => true,
                Err(error) if error.code() == eoka::ErrorCode::ElementNotFound => false,
                Err(error) => return Err(error.into()),
            };
            debug!("if_selector_exists '{}': {}", a.selector, exists);
            let actions = if exists {
                &a.then_actions
            } else {
                &a.else_actions
            };
            execute_all(page, actions, ctx).await?;
        }
        Action::Repeat(a) => {
            debug!("repeat: {} times", a.times);
            for i in 0..a.times {
                debug!("repeat iteration {}/{}", i + 1, a.times);
                execute_all(page, &a.actions, ctx).await?;
            }
        }
        Action::Include(a) => {
            let path = ctx.resolve_path(&a.path);
            info!("include: {}", path.display());
            super::policy::ensure_readable(&path.to_string_lossy())?;

            let params = a
                .params
                .iter()
                .fold(Params::new(), |params, (k, v)| params.set(k, v));

            let included_config = Config::load_with_params(&path, &params).map_err(|e| {
                Error::Config(format!(
                    "failed to load include '{}': {}",
                    path.display(),
                    e
                ))
            })?;

            let child_base = path.parent().unwrap_or(Path::new("."));
            let child_ctx = ctx.child(child_base)?;

            execute_all(page, &included_config.actions, &child_ctx).await?;
        }
    }
    Ok(())
}

async fn wait_for_email(page: &Page, action: &WaitForEmailAction) -> Result<()> {
    super::policy::ensure_mail_allowed()?;

    let (link, code) = read_email_values(action).await?;

    match &action.action {
        Some(EmailAction::OpenLink(_)) => {
            let link =
                link.ok_or_else(|| Error::ActionFailed("no link extracted from email".into()))?;
            info!("opening the link from the email");
            super::policy::ensure_url_allowed(&link)?;
            page.goto(&link).await?;
        }
        Some(EmailAction::Fill(fill)) => {
            let code =
                code.ok_or_else(|| Error::ActionFailed("no code extracted from email".into()))?;
            info!(
                "filling the code from the email ({} chars)",
                code.chars().count()
            );
            page.locator(&fill.selector).fill(&code).await?;
        }
        None => {
            info!(
                link = link.is_some(),
                code = code.is_some(),
                "email values extracted"
            );
        }
    }

    Ok(())
}

type EmailValues = (Option<String>, Option<String>);

async fn read_email_values(action: &WaitForEmailAction) -> Result<EmailValues> {
    let imap = imap_config(&action.imap);
    let criteria = build_email_criteria(&action.filter);
    let deadline = Duration::from_millis(action.timeout_ms);
    let pause = Duration::from_millis(action.poll_interval_ms).max(MIN_MAIL_PAUSE);
    let options = WaitOptions::new(deadline, pause);
    let wanted = WantedValues::new(&action.extract)?;
    let mut passed_over = None;
    let found = within(deadline, async {
        let mut client = AsyncImapClient::connect(&imap)
            .await
            .map_err(|e| Error::ActionFailed(e.to_string()))?;
        loop {
            let msg = client
                .wait_for_message(&criteria, &options)
                .await
                .map_err(|e| Error::ActionFailed(e.to_string()))?;
            let values = wanted.read(&msg);
            if !may_come_in_another_mail(action, &values) {
                return Ok(values);
            }
            info!(
                uid = msg.uid,
                "the email holds no value to use; waiting for another"
            );
            if passed_over.replace((msg.uid, values)).map(|(uid, _)| uid) == Some(msg.uid) {
                tokio::time::sleep(pause).await;
            }
        }
    })
    .await;
    match (found, passed_over) {
        (Err(_), Some((_, values))) => Ok(values),
        (found, _) => found,
    }
}

fn may_come_in_another_mail(action: &WaitForEmailAction, (link, code): &EmailValues) -> bool {
    match &action.action {
        Some(EmailAction::OpenLink(_)) => link.is_none() && action.extract.link.is_some(),
        Some(EmailAction::Fill(_)) => code.is_none() && action.extract.code.is_some(),
        None => false,
    }
}

async fn within<T>(
    deadline: Duration,
    wait: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    tokio::time::timeout(deadline, wait).await.map_err(|_| {
        Error::ActionFailed(format!(
            "wait_for_email: no matching email within its timeout_ms of {}",
            deadline.as_millis()
        ))
    })?
}

fn build_email_criteria(filter: &EmailFilterAction) -> SearchCriteria {
    SearchCriteria {
        from: filter.from.clone(),
        subject_contains: filter.subject_contains.clone(),
        unseen_only: filter.unseen_only,
        since_minutes: filter.since_minutes,
        mark_seen: filter.mark_seen,
    }
}

struct WantedValues {
    link: Option<LinkFilter>,
    code: Option<Regex>,
}

impl WantedValues {
    fn new(extract: &EmailExtractAction) -> Result<Self> {
        let code = extract
            .code
            .as_ref()
            .map(|code| Regex::new(&code.regex))
            .transpose()
            .map_err(|e| Error::ActionFailed(format!("invalid code regex: {e}")))?;
        Ok(Self {
            link: extract.link.as_ref().map(|link| LinkFilter {
                allow_domains: link.allow_domains.clone(),
            }),
            code,
        })
    }

    fn read(&self, msg: &eoka_email::EmailMessage) -> EmailValues {
        (
            self.link
                .as_ref()
                .and_then(|filter| extract_first_link(msg, filter)),
            self.code.as_ref().and_then(|code| extract_code(msg, code)),
        )
    }
}

async fn scroll(page: &Page, direction: &ScrollDirection, amount: u32) -> Result<()> {
    let distance = i64::from(amount) * 300;
    let (x, y) = match direction {
        ScrollDirection::Up => (0, -distance),
        ScrollDirection::Down => (0, distance),
        ScrollDirection::Left => (-distance, 0),
        ScrollDirection::Right => (distance, 0),
    };
    page.eval(&format!("window.scrollBy({x}, {y})"))
        .discard()
        .await?;
    Ok(())
}

async fn wait_attached(page: &Page, selector: &str, timeout: Duration) -> Result<()> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        if page
            .locator(eoka::LocatorSpec::css(selector))
            .exists()
            .await?
        {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(Error::Timeout(format!(
                "Element '{selector}' not found within {timeout:?}"
            )));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serve_mails(mails: Vec<&'static str>) -> u16 {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut writer, _) = listener.accept()?;
            let lines = BufReader::new(writer.try_clone()?).lines();
            let mut read = 0;
            writer.write_all(b"* OK ready\r\n")?;
            for line in lines {
                let line = line?;
                let (tag, command) = line.split_once(' ').unwrap();
                let reply = if command.starts_with("UID SEARCH") {
                    format!("* SEARCH {}\r\n", (read + 1).min(mails.len()))
                } else if command.starts_with("UID FETCH") {
                    let uid = (read + 1).min(mails.len());
                    let mail = format!("Subject: Hello\r\n\r\n{}\r\n", mails[uid - 1]);
                    read += 1;
                    let size = mail.len();
                    format!("* {uid} FETCH (UID {uid} RFC822 {{{size}}}\r\n{mail})\r\n")
                } else {
                    String::new()
                };
                writer.write_all(format!("{reply}{tag} OK done\r\n").as_bytes())?;
            }
            Ok::<_, std::io::Error>(())
        });
        port
    }

    fn code_step(port: u16, timeout_ms: u64) -> WaitForEmailAction {
        serde_yaml::from_str(&format!(
            "imap: {{ host: 127.0.0.1, port: {port}, tls: false, username: u, password: p }}\n\
             timeout_ms: {timeout_ms}\n\
             poll_interval_ms: 1\n\
             extract: {{ code: {{ regex: '\\d{{6}}' }} }}\n\
             action: {{ fill: {{ selector: '#code' }} }}\n"
        ))
        .unwrap()
    }

    #[tokio::test]
    async fn a_mail_without_the_code_is_passed_over() {
        let port = serve_mails(vec!["Welcome", "Your code is 482913"]);
        let (_, code) = read_email_values(&code_step(port, 20_000)).await.unwrap();
        assert_eq!(code.as_deref(), Some("482913"));
    }

    #[tokio::test]
    async fn only_mails_without_the_code_end_at_the_timeout_without_one() {
        let port = serve_mails(vec!["Welcome"]);
        let values = read_email_values(&code_step(port, 500)).await.unwrap();
        assert_eq!(values, (None, None));
    }

    #[tokio::test]
    async fn a_silent_mail_server_fails_within_the_timeout() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let held = tokio::spawn(async move {
            let accepted = listener.accept().await;
            tokio::time::sleep(Duration::from_secs(30)).await;
            drop(accepted);
        });
        let mut config = ImapConfig::new("127.0.0.1", port, "user", "pass");
        config.tls = false;
        let started = std::time::Instant::now();
        let error = within(Duration::from_millis(300), async {
            AsyncImapClient::connect(&config)
                .await
                .map_err(|e| Error::ActionFailed(e.to_string()))
                .map(drop)
        })
        .await
        .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(2), "{error}");
        assert!(error.to_string().contains("timeout_ms of 300"), "{error}");
        held.abort();
    }
}
