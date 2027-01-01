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

const PARSE_LIMIT: Duration = Duration::from_secs(5);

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
    pub turns: Vec<u32>,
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
            turns: Vec::new(),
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
            turns: self.turns.clone(),
        })
    }

    fn turn(&self, turn: u32) -> Self {
        let mut ctx = self.clone();
        ctx.turns.push(turn);
        ctx
    }

    pub fn operation_id(&self, named: &str) -> String {
        if self.turns.iter().all(|turn| *turn == 0) {
            return named.to_owned();
        }
        match uuid::Uuid::parse_str(named) {
            Ok(id) => {
                let turns = format!("repeat {:?}", self.turns);
                uuid::Uuid::new_v5(&id, turns.as_bytes()).to_string()
            }
            Err(_) => named.to_owned(),
        }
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

fn reads_page(action: &Action) -> bool {
    matches!(
        action,
        Action::Execute(_)
            | Action::AssertText(_)
            | Action::IfTextExists(_)
            | Action::IfSelectorExists(_)
            | Action::TryClick(_)
            | Action::TryClickAny(_)
    )
}

pub async fn document_parsed(page: &Page) {
    let _ = page
        .wait_until(eoka::Expectation::DocumentReady)
        .timeout(PARSE_LIMIT)
        .await;
}

pub async fn execute_with_context(
    page: &Page,
    action: &Action,
    ctx: &ExecutionContext,
) -> Result<()> {
    let moved_to = ctx.moved_to.lock().await.clone();
    let page = moved_to.as_ref().unwrap_or(page);
    if reads_page(action) {
        document_parsed(page).await;
    }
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
            let (mut request, optional) = super::operations::prepare(action)?;
            request.operation_id = ctx.operation_id(&request.operation_id);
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
                execute_all(page, &a.actions, &ctx.turn(i)).await?;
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
    let imap = imap_config(&action.imap);

    let criteria = build_email_criteria(&action.filter);

    let deadline = Duration::from_millis(action.timeout_ms);
    let options = WaitOptions::new(deadline, Duration::from_millis(action.poll_interval_ms));

    let msg = within(deadline, async {
        let mut client = AsyncImapClient::connect(&imap)
            .await
            .map_err(|e| Error::ActionFailed(e.to_string()))?;
        client
            .wait_for_message(&criteria, &options)
            .await
            .map_err(|e| Error::ActionFailed(e.to_string()))
    })
    .await?;

    let (link, code) = extract_email_values(&msg, &action.extract)?;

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

fn extract_email_values(
    msg: &eoka_email::EmailMessage,
    extract: &EmailExtractAction,
) -> Result<(Option<String>, Option<String>)> {
    let mut link: Option<String> = None;
    let mut code: Option<String> = None;

    if let Some(ref link_cfg) = extract.link {
        let filter = LinkFilter {
            allow_domains: link_cfg.allow_domains.clone(),
        };
        link = extract_first_link(msg, &filter);
    }

    if let Some(ref code_cfg) = extract.code {
        let re = Regex::new(&code_cfg.regex)
            .map_err(|e| Error::ActionFailed(format!("invalid code regex: {e}")))?;
        code = extract_code(msg, &re);
    }

    Ok((link, code))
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
