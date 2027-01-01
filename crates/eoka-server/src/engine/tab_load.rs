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
        matches!(self.spec, LaunchSpec::Launch { headless: true, .. })
            && !self.script_policy.is_active()
            && self.intercept.is_empty()
            && !self.is_network_recording().await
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
            let page = state::open_page(&browser, context.as_deref(), Some(&url))
                .await
                .map_err(ServerError::from);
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
            let loss = reconnect::launched_chrome_died();
            return Err(match loaded.page {
                Err(cause) => lost_mid_command(cause, loss),
                Ok(_) => loss.into(),
            });
        }
        self.loaded_page = Some(loaded.page);
        let answer = self.answer_as(spoken, Request::TabNew(args)).await;
        self.loaded_page = None;
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_headless_launch_loads_tabs_together() {
        let connect = LaunchSpec::Connect {
            ws_url: "ws://127.0.0.1:1/".into(),
        };
        for (spec, together) in [
            (LaunchSpec::launch(true), true),
            (LaunchSpec::launch(false), false),
            (connect, false),
        ] {
            let engine = Engine::new("tab-loads", spec);
            assert_eq!(engine.loads_tabs_together().await, together);
        }
    }

    #[tokio::test]
    async fn an_intercept_rule_keeps_tab_loads_apart_so_it_sees_their_first_request() {
        let mut engine = Engine::new("tab-loads", LaunchSpec::launch(true));
        let rule = engine.intercept.add_rule("*/api/*".into(), None, None, 200);
        assert!(!engine.loads_tabs_together().await);
        assert!(engine.intercept.remove_rule(rule));
        assert!(engine.loads_tabs_together().await);
    }
}
