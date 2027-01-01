use std::sync::Arc;

use crate::tabs::{Tab, Tabs};
use eoka::{Browser, BrowserConfig, Page};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::DetailCode;

type Result<T> = std::result::Result<T, ServerError>;

use super::profile::{clone_profile_dir, ClonedProfile};
use super::proxy_forward::ProxyForwarder;

const CONTEXT_CLOSE_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

fn unknown_tab(tab_id: &str) -> ServerError {
    ServerError::coded(
        DetailCode::InvalidArgument,
        format!("Tab {tab_id} not found"),
    )
}

fn last_tab() -> ServerError {
    ServerError::coded(
        DetailCode::InvalidArgument,
        "Cannot close the last tab; open another tab first, or close the session",
    )
}

fn tracked_tab_page(tabs: &Tabs, tab_id: &str) -> Result<Page> {
    tabs.page(tab_id).ok_or_else(|| unknown_tab(tab_id))
}

fn reconcile_closed_tab(
    current_tab_id: &mut Option<String>,
    tab_id: &str,
    remaining: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if current_tab_id.as_deref() == Some(tab_id) {
        let next_tab_id = remaining();
        *current_tab_id = next_tab_id.clone();
        next_tab_id
    } else {
        None
    }
}

struct ClosedTab {
    opener: Option<String>,
}

pub struct BrowserState {
    pub browser: Arc<Browser>,
    context: Option<Arc<eoka::BrowserContext>>,
    pub tabs: Tabs,
    pub current_tab_id: Option<String>,
    closed_itself: Option<ClosedTab>,
    pub is_live: bool,
    adopted: bool,
    may_rest: bool,
    _proxy_forwarder: Option<ProxyForwarder>,
    _cloned_profile: Option<ClonedProfile>,
}

pub(super) async fn open_page(
    browser: &Browser,
    context: Option<&eoka::BrowserContext>,
    url: Option<&str>,
) -> eoka::Result<Page> {
    match (context, url) {
        (Some(context), Some(url)) => context.new_page(url).await,
        (Some(context), None) => context.new_blank_page().await,
        (None, Some(url)) => browser.new_page(url).await,
        (None, None) => browser.new_blank_page().await,
    }
}

pub struct LaunchFlags {
    pub headless: bool,
    pub no_stealth: bool,
    pub geo_align: bool,
    pub sandbox: bool,
    pub patch_binary: Option<bool>,
}

impl crate::agent::ListTabs for BrowserState {
    async fn list_tabs(&self) -> eoka::Result<Vec<eoka::TabInfo>> {
        BrowserState::list_tabs(self).await
    }
}

impl crate::agent::AttachTab for BrowserState {
    async fn attach_tab(&self, id: &str) -> anyhow::Result<Page> {
        if let Some(tab) = self.tabs.get(id) {
            return Ok(tab.page.clone());
        }
        let page = self.browser.attach_page(&eoka::TargetId::from(id)).await?;
        super::blockers::learn_opener(&page).await;
        Ok(self.tabs.insert_missing(id, page).page.clone())
    }

    fn leaves_closed_tabs(&self) -> bool {
        BrowserState::leaves_closed_tabs(self)
    }

    fn opener_of(&self, closed: &Page) -> Option<Page> {
        self.open_opener(closed)
    }
}

impl BrowserState {
    pub fn is_connected(&self) -> bool {
        self.browser.is_connected()
    }

    pub async fn launched(
        flags: LaunchFlags,
        copy_profile_from: Option<&std::path::Path>,
        proxy: Option<String>,
        persist_profile_dir: Option<&std::path::Path>,
    ) -> Result<Self> {
        let LaunchFlags {
            headless,
            no_stealth,
            geo_align,
            sandbox,
            patch_binary,
        } = flags;
        let patch_binary = patch_binary.unwrap_or_else(|| {
            std::env::var(eoka_protocol::env::PATCH_BINARY).is_ok_and(|v| v == "true" || v == "1")
        });

        let proxy = proxy
            .map(|value| {
                crate::proxy::parse(&value).map_err(|error| {
                    ServerError::coded(DetailCode::LaunchFailed, error.to_string())
                })
            })
            .transpose()?;

        let mut proxy_forwarder = None;
        let proxy: Option<eoka::Proxy> = match proxy {
            Some(proxy) => match (&proxy.username, &proxy.password) {
                (Some(username), Some(password)) if proxy.server.starts_with("http://") => {
                    let forwarder = ProxyForwarder::start(&proxy.server, username, password)
                        .await
                        .map_err(|error| {
                            ServerError::coded(DetailCode::LaunchFailed, error.to_string())
                        })?;
                    let located = proxy.located(forwarder.server().to_owned());
                    proxy_forwarder = Some(forwarder);
                    Some(located)
                }
                _ => Some(proxy.into()),
            },
            None => None,
        };

        let cdp_timeout = std::time::Duration::from_secs(if proxy.is_some() { 90 } else { 30 });

        let extra_args: Vec<String> = std::env::var(eoka_protocol::env::CHROME_ARGS)
            .unwrap_or_default()
            .split(':')
            .filter(|s| !s.is_empty())
            .map(std::string::ToString::to_string)
            .collect();
        let may_rest = crate::rest::suits(headless, &extra_args);

        let mut user_data_dir = persist_profile_dir.map(|dir| dir.to_string_lossy().to_string());
        let mut cloned_profile = None;
        if let Some(src) = copy_profile_from {
            let clone = clone_profile_dir(src)?;
            user_data_dir = Some(clone.path().to_string_lossy().to_string());
            eprintln!(
                "[eoka] cloned profile {} → {}",
                src.display(),
                clone.path().display()
            );
            cloned_profile = Some(clone);
        }

        if let Some(ref dir) = user_data_dir {
            std::fs::create_dir_all(dir)?;
            eprintln!("[eoka] durable profile dir {dir}");
        }

        eprintln!(
            "[eoka] launching browser (headless={}, stealth={}, cdp_timeout={}s, proxy={}, profile_clone={})",
            headless,
            !no_stealth,
            cdp_timeout.as_secs(),
            proxy.is_some(),
            copy_profile_from.is_some()
        );

        let chrome_path = std::env::var_os(eoka_protocol::env::CHROME_PATH)
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from);
        if user_data_dir.is_none() && super::shared_chrome::enabled() {
            let mut extra_args = extra_args;
            if proxy.is_some() {
                extra_args.push("--webrtc-ip-handling-policy=disable_non_proxied_udp".to_owned());
            }
            let flavor = super::shared_chrome::Flavor {
                headless,
                stealth: !no_stealth,
                sandbox,
                patch_binary,
                chrome_path,
                extra_args,
            };
            let state = Self::shared(&flavor, proxy, geo_align, cdp_timeout).await?;
            return Ok(Self {
                may_rest,
                _proxy_forwarder: proxy_forwarder,
                ..state
            });
        }

        let config = {
            let mut c = BrowserConfig::default();
            c.launch.headless = headless;
            c.proxy = proxy;
            c.cdp_timeout = cdp_timeout;
            c.launch.extra_args = extra_args;
            c.launch.patch_binary = patch_binary && !no_stealth;
            if no_stealth {
                c.mode = eoka::Mode::Plain;
            } else if let Some(stealth) = c.stealth_mut() {
                if geo_align {
                    stealth.timezone = eoka::Timezone::GeoAligned;
                }
            }
            if let Some(dir) = user_data_dir {
                c.launch.profile = eoka::Profile::durable(dir);
            }
            c.launch.sandbox = sandbox;
            c.launch.chrome_path = chrome_path;
            c
        };
        let launched = Browser::launch().config(config).await;
        if let Some(clone) = &mut cloned_profile {
            clone.remove_abandoned_clones_in_background();
        }
        let browser = launched?;
        Ok(Self {
            may_rest,
            _proxy_forwarder: proxy_forwarder,
            _cloned_profile: cloned_profile,
            ..Self::new(Arc::new(browser), Tabs::default())
        })
    }

    async fn shared(
        flavor: &super::shared_chrome::Flavor,
        proxy: Option<eoka::Proxy>,
        geo_align: bool,
        cdp_timeout: std::time::Duration,
    ) -> Result<Self> {
        use super::shared_chrome;

        let looks_up_exit = geo_align
            && flavor.stealth
            && proxy.as_ref().is_none_or(|proxy| proxy.country.is_none());
        let stealth = flavor.stealth.then(eoka::Stealth::default);
        let shared_chrome::Connection {
            browser,
            endpoint,
            lock,
        } = shared_chrome::connect(flavor, stealth, cdp_timeout).await?;
        let (browser, context) = if looks_up_exit {
            let keeps_chrome_open = browser.new_context().await?;
            drop(lock);
            match proxy {
                Some(proxy) => {
                    let context = Self::context_at_proxy_exit(&browser, proxy).await?;
                    (browser, context)
                }
                None => {
                    match shared_chrome::aligned_to_host_exit(endpoint.trim(), cdp_timeout).await {
                        Some(aligned) => {
                            let context = aligned.new_context().await?;
                            (aligned, context)
                        }
                        None => (browser, keeps_chrome_open),
                    }
                }
            }
        } else {
            let context = match proxy {
                Some(proxy) => browser.new_context().proxy(proxy).lookup_geo(false).await?,
                None => browser.new_context().await?,
            };
            drop(lock);
            (browser, context)
        };
        eprintln!(
            "[eoka] session runs in shared Chrome context {}",
            context.id()
        );
        Ok(Self {
            context: Some(Arc::new(context)),
            ..Self::new(Arc::new(browser), Tabs::default())
        })
    }

    async fn context_at_proxy_exit(
        browser: &Browser,
        proxy: eoka::Proxy,
    ) -> Result<eoka::BrowserContext> {
        match browser.new_context().proxy(proxy.clone()).await {
            Err(error) if error.code() == eoka::ErrorCode::ProxyUnavailable => {
                eprintln!("[eoka] geo alignment failed, keeping the default timezone: {error}");
                Ok(browser.new_context().proxy(proxy).lookup_geo(false).await?)
            }
            context => Ok(context?),
        }
    }

    pub fn context(&self) -> Option<Arc<eoka::BrowserContext>> {
        self.context.clone()
    }

    pub async fn new_blank_page(&self) -> eoka::Result<Page> {
        self.open_page(None).await
    }

    async fn open_page(&self, url: Option<&str>) -> eoka::Result<Page> {
        open_page(&self.browser, self.context.as_deref(), url).await
    }

    pub async fn list_tabs(&self) -> eoka::Result<Vec<eoka::TabInfo>> {
        match &self.context {
            Some(context) => context.tabs().await,
            None => self.browser.tabs().await,
        }
    }

    pub fn may_rest(&self) -> bool {
        self.may_rest && self.is_connected() && !self.tabs.watches_cloudflare()
    }

    pub fn can_download(&self) -> bool {
        self.context.is_some() || self.browser.owns_process()
    }

    pub async fn watch_downloads(
        &self,
        directory: &std::path::Path,
    ) -> eoka::Result<eoka::DownloadWatch> {
        match &self.context {
            Some(context) => context.watch_downloads(directory).await,
            None => self.browser.watch_downloads(directory).await,
        }
    }

    pub async fn connected(ws_url: &str) -> Result<Self> {
        eprintln!("[eoka] connecting to {ws_url}");
        let browser = Browser::connect(ws_url).await?;
        Ok(Self {
            is_live: true,
            ..Self::new(Arc::new(browser), Tabs::default())
        })
    }

    pub fn adopted(browser: Arc<Browser>, tabs: Tabs) -> Self {
        Self {
            adopted: true,
            ..Self::new(browser, tabs)
        }
    }

    fn new(browser: Arc<Browser>, tabs: Tabs) -> Self {
        Self {
            browser,
            context: None,
            tabs,
            current_tab_id: None,
            closed_itself: None,
            is_live: false,
            adopted: false,
            may_rest: false,
            _proxy_forwarder: None,
            _cloned_profile: None,
        }
    }

    pub async fn ensure_tab(&mut self, url: &str) -> Result<Arc<Tab>> {
        if let Some(existing_id) = self.current_tab_id.clone() {
            if let Some(tab) = self.tabs.get(&existing_id) {
                tab.page.goto(url).await?;
            }
            return self.tabs.get(&existing_id).ok_or_else(|| {
                ServerError::coded(DetailCode::Internal, "Current tab disappeared")
            });
        }

        let page = self.open_page(Some(url)).await?;
        Ok(self.track_current(page))
    }

    fn track(&mut self, page: Page) -> Arc<Tab> {
        let id = page.target_id().to_string();
        self.tabs.insert(id, page)
    }

    fn track_current(&mut self, page: Page) -> Arc<Tab> {
        let tab = self.track(page);
        self.current_tab_id = Some(tab.page.target_id().to_string());
        tab
    }

    async fn ensure_tracked(&mut self, tab_id: &str) -> Result<()> {
        if !self.tabs.contains(tab_id) {
            if !self
                .browser
                .tabs()
                .await?
                .iter()
                .any(|tab| tab.id.as_str() == tab_id)
            {
                return Err(unknown_tab(tab_id));
            }
            let page = self
                .browser
                .attach_page(&eoka::TargetId::from(tab_id))
                .await?;
            super::blockers::learn_opener(&page).await;
            self.track(page);
        }
        Ok(())
    }

    pub fn leaves_closed_tabs(&self) -> bool {
        !self.adopted
    }

    fn open_opener(&self, closed: &Page) -> Option<Page> {
        super::blockers::opener(closed)
            .and_then(|opener| self.tabs.page(&opener))
            .filter(|opener| !super::blockers::closed(opener))
    }

    pub fn leave_closed_tab(&mut self) {
        let Some(tab) = self.current_tab().filter(|_| self.leaves_closed_tabs()) else {
            return;
        };
        self.closed_itself = super::blockers::closed(&tab.page).then(|| ClosedTab {
            opener: self
                .open_opener(&tab.page)
                .map(|opener| opener.target_id().to_string()),
        });
        if self.closed_itself.is_some() {
            self.current_tab_id = None;
            self.tabs.remove(tab.page.target_id().as_str());
        }
    }

    pub fn closed_itself(&self) -> bool {
        self.current_tab_id.is_none() && self.closed_itself.is_some()
    }

    pub fn opener_left_open(&self) -> Option<String> {
        self.closed_itself
            .as_ref()
            .filter(|_| self.closed_itself())
            .and_then(|closed| closed.opener.as_deref())
            .and_then(|opener| self.tabs.page(opener))
            .filter(|opener| !super::blockers::closed(opener))
            .map(|opener| opener.target_id().to_string())
    }

    pub fn current_tab(&self) -> Option<Arc<Tab>> {
        self.current_tab_id
            .as_deref()
            .and_then(|id| self.tabs.get(id))
    }

    pub async fn ensure_blank_tab(&mut self) -> Result<Arc<Tab>> {
        let page = self.open_page(None).await?;
        Ok(self.track_current(page))
    }

    pub async fn new_tab(&mut self, url: Option<&str>) -> Result<(String, Arc<Tab>)> {
        let page = self.open_page(url).await?;
        self.show_new(page).await
    }

    pub async fn show_new(&mut self, page: Page) -> Result<(String, Arc<Tab>)> {
        let tab = self.track(page);
        let tab_id = tab.page.target_id().to_string();
        self.browser.activate_tab(tab.page.target_id()).await?;
        self.current_tab_id = Some(tab_id.clone());
        Ok((tab_id, tab))
    }

    pub async fn switch_tab(&mut self, tab_id: &str) -> Result<()> {
        self.ensure_tracked(tab_id).await?;
        self.browser
            .activate_tab(&eoka::TargetId::from(tab_id))
            .await?;
        self.current_tab_id = Some(tab_id.to_string());
        Ok(())
    }

    pub async fn attach_existing_tab(&mut self, tab_id: &str) -> Result<()> {
        self.ensure_tracked(tab_id).await?;
        self.current_tab_id = Some(tab_id.to_string());
        Ok(())
    }

    async fn close_unattached_tab(&self, tab_id: &str) -> Result<()> {
        let listed = self.list_tabs().await?;
        if !listed.iter().any(|tab| tab.id.as_str() == tab_id) {
            return Err(unknown_tab(tab_id));
        }
        if listed.len() <= 1 {
            return Err(last_tab());
        }
        Ok(self
            .browser
            .close_tab(&eoka::TargetId::from(tab_id))
            .await?)
    }

    pub async fn close_tab(&mut self, tab_id: &str) -> Result<()> {
        if !self.tabs.contains(tab_id) {
            return self.close_unattached_tab(tab_id).await;
        }
        let page = tracked_tab_page(&self.tabs, tab_id)?;
        if self.tabs.len() <= 1 {
            return Err(last_tab());
        }
        let release_result =
            tokio::time::timeout(std::time::Duration::from_secs(2), page.release_all_inputs())
                .await
                .unwrap_or(Ok(()))
                .map_err(ServerError::from);
        self.browser
            .close_tab(&eoka::TargetId::from(tab_id))
            .await?;
        self.tabs.remove(tab_id);
        let tabs = &self.tabs;
        if let Some(next_tab_id) =
            reconcile_closed_tab(&mut self.current_tab_id, tab_id, || tabs.next_id())
        {
            self.browser
                .activate_tab(&eoka::TargetId::from(&next_tab_id))
                .await?;
        }
        release_result
    }

    pub async fn close(self) -> Result<()> {
        let BrowserState {
            browser,
            context,
            tabs,
            adopted,
            ..
        } = self;
        let mut release_error = None;
        for page in tabs.pages() {
            let released =
                tokio::time::timeout(std::time::Duration::from_secs(2), page.release_all_inputs())
                    .await;
            match released {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    release_error.get_or_insert(error.into());
                }
                Err(_) if adopted => {
                    release_error.get_or_insert(ServerError::coded(
                        DetailCode::Timeout,
                        "Held input was not released within 2 s",
                    ));
                }
                Err(_) => {}
            }
        }
        if let Some(context) = context {
            let context = Arc::try_unwrap(context).map_err(|_| {
                ServerError::coded(DetailCode::Internal, "Browser context is still in use")
            })?;
            if let Ok(closed) = tokio::time::timeout(CONTEXT_CLOSE_LIMIT, context.close()).await {
                closed?;
            } else {
                tracing::warn!(
                    "Chrome did not answer in time; it closes this session's tabs once it does"
                );
            }
        }
        if !adopted {
            Arc::try_unwrap(browser)
                .map_err(|_| ServerError::coded(DetailCode::Internal, "Browser is still in use"))?
                .close()
                .await?;
        }
        match release_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_tab_rejects_unknown_untracked_tab_without_indexing() {
        let tabs = Tabs::default();
        let result = tracked_tab_page(&tabs, "unknown-tab");

        match result {
            Ok(_) => panic!("unknown tab was accepted"),
            Err(error) => assert!(error.to_string().contains("Tab unknown-tab not found")),
        }
    }

    #[test]
    fn closing_the_current_tab_selects_the_next_one() {
        let mut current_tab_id = Some("closed".to_string());

        let next_tab_id =
            reconcile_closed_tab(&mut current_tab_id, "closed", || Some("next".to_string()));

        assert_eq!(next_tab_id.as_deref(), Some("next"));
        assert_eq!(current_tab_id.as_deref(), Some("next"));
    }
}
