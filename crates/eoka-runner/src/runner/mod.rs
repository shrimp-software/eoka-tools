mod executor;
mod operations;
pub(crate) mod policy;

use crate::config::{BrowserConfig, Config};
use crate::Result;
use eoka::{Browser, Page};
use executor::ExecutionContext;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tracing::{debug, info, warn};

#[cfg(test)]
pub(crate) fn prepare_for_tests(
    action: &crate::config::Action,
) -> Result<(eoka_protocol::ActionPerformArgs, bool)> {
    operations::prepare(action)
}

#[derive(Debug)]
pub struct RunResult {
    pub success: bool,
    pub error: Option<String>,
    pub actions_executed: usize,
    pub duration_ms: u64,
    pub retries: u32,
    pub failed_step: Option<usize>,
    pub operation: Option<Box<eoka_protocol::OperationRecord>>,
}

pub struct Runner {
    browser: Option<Browser>,
    page: Page,
}

fn display_available() -> bool {
    !cfg!(target_os = "linux")
        || ["DISPLAY", "WAYLAND_DISPLAY"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

impl Runner {
    pub async fn new(config: &BrowserConfig) -> Result<Self> {
        let proxy = config
            .proxy
            .as_deref()
            .map(eoka_server::proxy::parse)
            .transpose()
            .map_err(|error| crate::Error::Config(error.to_string()))?;
        let headless = config.headless || !display_available();
        if headless && !config.headless {
            warn!("No display found (DISPLAY and WAYLAND_DISPLAY are unset); running headless");
        }
        let stealth = {
            let mut c = eoka::BrowserConfig::default();
            c.launch.headless = headless;
            c.cdp_timeout = std::time::Duration::from_secs(if proxy.is_some() { 90 } else { 30 });
            c.proxy = proxy.clone().map(Into::into);
            if let Some(stealth) = c.stealth_mut() {
                stealth.user_agent = config.user_agent.clone();
            }
            c.viewport.width = config.viewport.as_ref().map_or(1280, |v| v.width);
            c.viewport.height = config.viewport.as_ref().map_or(720, |v| v.height);
            c.launch.sandbox = !eoka_protocol::env::no_sandbox();
            c
        };

        debug!(
            "Launching browser (headless: {}, proxy: {})",
            headless,
            proxy.is_some()
        );
        let browser = Browser::launch().config(stealth).await?;
        let page = browser.new_page("about:blank").await?;

        Ok(Self {
            browser: Some(browser),
            page,
        })
    }

    pub fn on_page(page: Page) -> Self {
        Self {
            browser: None,
            page,
        }
    }

    pub fn page(&self) -> &Page {
        &self.page
    }

    pub async fn run(&mut self, config: &Config) -> Result<RunResult> {
        self.run_with_base_path(config, ".").await
    }

    pub async fn run_with_base_path(
        &mut self,
        config: &Config,
        base_path: impl AsRef<Path>,
    ) -> Result<RunResult> {
        let ctx = ExecutionContext::new(base_path.as_ref());
        let start = Instant::now();
        let retry_config = config.on_failure.as_ref().and_then(|f| f.retry.as_ref());
        let max_attempts = retry_config.map_or(1, |r| r.attempts);
        if max_attempts > 1 {
            return Err(crate::Error::Config("Whole-workflow retries are disabled for durable actions; inspect operation IDs and use bounded waits".into()));
        }
        if max_attempts == 0 {
            return Ok(RunResult {
                success: false,
                error: None,
                actions_executed: 0,
                duration_ms: start.elapsed().as_millis() as u64,
                retries: 0,
                failed_step: None,
                operation: None,
            });
        }
        let mut done = 0;
        let mut result = match self.run_once(config, &ctx, &mut done).await {
            Ok(mut result) => {
                if !result.success {
                    result.error = Some("success conditions not met".into());
                }
                result
            }
            Err(error) => {
                warn!(%error, "Workflow failed");
                RunResult {
                    success: false,
                    error: Some(error.to_string()),
                    actions_executed: done.saturating_sub(1),
                    duration_ms: 0,
                    retries: 0,
                    failed_step: Some(done + 1),
                    operation: match error {
                        crate::Error::Operation(record) => Some(record),
                        _ => None,
                    },
                }
            }
        };
        if !result.success {
            self.handle_failure(config).await;
        }
        result.duration_ms = start.elapsed().as_millis() as u64;
        Ok(result)
    }

    async fn handle_failure(&self, config: &Config) {
        let Some(screenshot_path) = config
            .on_failure
            .as_ref()
            .and_then(|on_failure| on_failure.screenshot.as_ref())
        else {
            return;
        };
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = screenshot_path.replace("{timestamp}", &timestamp.to_string());
        info!("Saving failure screenshot to: {}", path);
        if let Err(error) = policy::ensure_writable(&path) {
            warn!("Failed to save screenshot: {}", error);
            return;
        }
        if let Ok(data) = self.page.screenshot().await {
            if let Err(e) = tokio::fs::write(&path, data).await {
                warn!("Failed to save screenshot: {}", e);
            }
        }
    }

    async fn run_once(
        &mut self,
        config: &Config,
        ctx: &ExecutionContext,
        done: &mut usize,
    ) -> Result<RunResult> {
        info!("Navigating to: {}", config.target.url);
        let navigate = eoka_protocol::ActionPerformArgs {
            operation_id: uuid::Uuid::new_v4().to_string(),
            action: eoka::Action::navigate(config.target.url.clone()),
            options: Default::default(),
            exploratory: false,
        };
        operations::run(&self.page, ctx, navigate, false).await?;
        *done = 1;

        for (i, action) in config.actions.iter().enumerate() {
            debug!("Executing action {}: {}", i + 1, action.name());
            executor::execute_with_context(&self.page, action, ctx).await?;
            *done += 1;
        }

        let success = self.check_success(config).await?;
        debug!("Success check: {}", success);

        Ok(RunResult {
            success,
            error: None,
            actions_executed: done.saturating_sub(1),
            duration_ms: 0,
            retries: 0,
            failed_step: None,
            operation: None,
        })
    }

    async fn check_success(&self, config: &Config) -> Result<bool> {
        let Some(ref success) = config.success else {
            return Ok(true);
        };

        if let Some(ref any) = success.any {
            for cond in any {
                if self.check_condition(cond).await? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }

        if let Some(ref all) = success.all {
            for cond in all {
                if !self.check_condition(cond).await? {
                    return Ok(false);
                }
            }
        }

        Ok(true)
    }

    async fn check_condition(&self, condition: &crate::config::schema::Condition) -> Result<bool> {
        use crate::config::schema::Condition;
        match condition {
            Condition::UrlContains(pattern) => {
                let url = self.page.url().await?;
                Ok(url.contains(pattern))
            }
            Condition::TextContains(pattern) => {
                let text = self.page.text().await?;
                Ok(text.contains(pattern))
            }
        }
    }

    pub async fn close(self) -> Result<()> {
        if let Some(browser) = self.browser {
            browser.close().await?;
        }
        Ok(())
    }
}
