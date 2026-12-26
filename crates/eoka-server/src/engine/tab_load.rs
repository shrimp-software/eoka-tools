use std::future::Future;
use std::pin::Pin;

use super::*;

pub type TabLoad = Pin<Box<dyn Future<Output = LoadedTab> + Send>>;

pub struct LoadedTab {
    browser: Option<Arc<eoka::Browser>>,
    page: Result<eoka::Page, ServerError>,
}

impl LoadedTab {
    pub fn failed(error: ServerError) -> Self {
        Self {
            browser: None,
            page: Err(error),
        }
    }

    fn lost_its_browser(&self) -> bool {
        self.browser
            .as_ref()
            .is_some_and(|browser| !browser.is_connected())
    }
}

impl Engine {
    pub async fn loads_tabs_together(&self) -> bool {
        !self.script_policy.is_active() && !self.is_network_recording().await
    }

    pub async fn begin_tab(&mut self, args: &TabNewArgs) -> Option<TabLoad> {
        let url = args.url.clone()?;
        let refused = checked_navigation_url(&url).is_err()
            || crate::url_policy::ensure_url_allowed(&url).is_err();
        if refused || !self.loads_tabs_together().await {
            return None;
        }
        self.forget_lost_browser().await;
        if let Err(error) = self.ensure_browser().await {
            return Some(Box::pin(std::future::ready(LoadedTab::failed(error))));
        }
        let state = self.state.as_ref()?;
        let (browser, context) = (state.browser.clone(), state.context());
        Some(Box::pin(async move {
            let page = tokio::select! {
                biased;
                page = state::open_page(&browser, context.as_deref(), Some(&url)) => {
                    page.map_err(ServerError::from)
                }
                () = blockers::abandoned() => Err(blockers::caller_left("tab_new")),
            };
            LoadedTab {
                browser: Some(browser),
                page,
            }
        }))
    }

    pub async fn land_tab(
        &mut self,
        spoken: Option<&str>,
        args: TabNewArgs,
        loaded: LoadedTab,
    ) -> Answer {
        if loaded.lost_its_browser() {
            self.forget_lost_browser().await;
            return Err(match loaded.page {
                Err(cause) => lost_mid_command(cause),
                Ok(_) => missing_browser(true),
            });
        }
        self.loaded_page = Some(loaded.page);
        let answer = self.answer_as(spoken, Request::TabNew(args)).await;
        self.loaded_page = None;
        answer
    }
}
