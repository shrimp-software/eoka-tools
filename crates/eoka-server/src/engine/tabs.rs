use super::*;

impl Engine {
    pub(super) async fn cmd_tab_list(&mut self) -> Answer {
        let state = self.require_state()?;
        let tabs = state.list_tabs().await?;
        let current_id = state.current_tab_id.as_deref();

        let mut out = String::new();
        for tab in tabs {
            let marker = if Some(tab.id.as_str()) == current_id {
                " *"
            } else {
                ""
            };
            let _ = writeln!(out, "[{}]{} {}\n  {}", tab.id, marker, tab.title, tab.url);
        }
        Ok(Reply::text(if out.is_empty() {
            "No tabs open.".into()
        } else {
            out
        }))
    }

    pub(super) async fn cmd_tab_new(&mut self, args: &TabNewArgs) -> Answer {
        if let Some(url) = args.url.as_deref() {
            super::storage::checked_navigation_url(url)?;
        }
        let loaded = self.loaded_page.take().transpose()?;
        if loaded.is_none() {
            self.ensure_browser_with(FirstTab::Replaced).await?;
        }
        let url = args.url.as_deref();
        let active_recorder = self.network.clone();
        let script_enabled = url.and_then(|url| self.script_enabled_for(url));
        let intercepted = !self.intercept.is_empty();
        let state = self.require_state_mut()?;
        let (tab_id, url, title) = {
            let record_first_navigation = match active_recorder.as_ref() {
                Some(recorder) => recorder.is_active().await,
                None => false,
            };
            let prepared = record_first_navigation || script_enabled.is_some() || intercepted;
            let (tab_id, tab) = if let Some(page) = loaded {
                state.show_new(page).await?
            } else if let (Some(url), true) = (url, prepared) {
                let (tab_id, tab) = state.new_tab(None).await?;
                if let Some(recorder) = active_recorder.as_ref().filter(|_| record_first_navigation)
                {
                    recorder
                        .follow_tab(&tab)
                        .await
                        .coded(eoka_protocol::DetailCode::NetworkRecorderFailed)?;
                }
                if let Some(enabled) = script_enabled {
                    tab.page.set_javascript_enabled(enabled).await?;
                }
                self.sync_fetch_interception().await?;
                tab.page.goto(url).await?;
                (tab_id, tab)
            } else {
                let opened = state.new_tab(url).await?;
                self.sync_fetch_interception().await?;
                opened
            };
            let (url, title) = tab_summary(&tab).await?;
            (tab_id, url, title)
        };
        if let Some(enabled) = script_enabled {
            self.script_policy.note_applied(enabled);
        }
        if let Some(requested) = args.url.as_deref() {
            let mut script = self.operations.script();
            script.record(
                &uuid::Uuid::new_v4().to_string(),
                Some(&crate::script::Origin::new("open")),
                &eoka::Action::Navigate {
                    url: requested.to_owned(),
                    referrer: None,
                    headers: std::collections::HashMap::new(),
                },
                &eoka::ActionOptions::default(),
                &[],
            );
            script.landed(url.clone());
            script.ran_in(&tab_id, None, Vec::new());
        }
        self.sync_network_recording().await?;
        Ok(Reply::text(format!(
            "Opened new tab [{tab_id}]\nURL: {url}\nTitle: {title}"
        )))
    }

    pub(super) async fn cmd_tab_switch(&mut self, args: &TabIdArgs) -> Answer {
        let tab_id = args.tab_id.as_str();
        let state = self.require_state_mut()?;
        state.switch_tab(tab_id).await?;
        let (url, title) = {
            let tab = state.current_tab().ok_or_else(no_tab)?;
            tab_summary(&tab).await?
        };
        self.sync_current_target_features().await?;
        self.note_switch(tab_id).await;
        Ok(Reply::text(format!(
            "Switched to tab [{tab_id}]\nURL: {url}\nTitle: {title}"
        )))
    }

    async fn note_switch(&self, tab_id: &str) {
        let from = self.operations.script().tab().map(str::to_owned);
        let Some(from) = from.filter(|from| from != tab_id) else {
            return;
        };
        if let Ok(tab) = self.require_tab() {
            let opened = crate::operations::opened_tabs(tab.page.clone(), from).await;
            self.operations.script().switched(tab_id, &opened);
        }
    }

    pub(super) async fn cmd_tab_attach(&mut self, args: &TabIdArgs) -> Answer {
        let tab_id = args.tab_id.clone();
        self.ensure_browser_with(FirstTab::Replaced).await?;
        let state = self.require_state_mut()?;
        state.attach_existing_tab(&tab_id).await?;
        let (url, title) = {
            let tab = state.current_tab().ok_or_else(no_tab)?;
            tab_summary(&tab).await?
        };
        self.sync_current_target_features().await?;
        self.note_switch(&tab_id).await;
        Ok(Reply::text(format!(
            "Attached to tab [{tab_id}]\nURL: {url}\nTitle: {title}"
        )))
    }

    pub(super) async fn cmd_clone_from(&mut self, args: &CloneFromArgs) -> Answer {
        let source = args.source.clone();
        let to = args.to.as_deref().map(std::path::PathBuf::from);

        let saved = persist::clone_state_from_source(&source).await?;

        if let Some(path) = to {
            let json = serde_json::to_string_pretty(&saved)?;
            crate::saved_state::write_state_file(&path, json.as_bytes())?;
            return Ok(Reply::text(format!(
                "Saved state from {} to {} ({} cookies, {} localStorage, {} sessionStorage)",
                source,
                path.display(),
                saved.cookies.len(),
                saved.local_storage.len(),
                saved.session_storage.len()
            )));
        }

        self.ensure_browser().await?;
        let restored = self.require_state_mut()?.hydrate(&saved).await?;
        Ok(Reply::text(format!(
            "Hydrated session from {} ({} cookies, {} localStorage, {} sessionStorage).{}",
            source,
            saved.cookies.len(),
            restored.local_restored,
            restored.session_restored,
            restored.notice(&saved.url)
        )))
    }

    pub(super) async fn cmd_tab_close(&mut self, args: &TabIdArgs) -> Answer {
        let tab_id = args.tab_id.clone();
        let closing_session = self
            .state
            .as_ref()
            .and_then(|s| s.tabs.get(&tab_id))
            .map(|t| t.page.session().clone());
        if let Err(error) = self.recordings.cancel_page(&tab_id).await {
            eprintln!("[eoka] recording cleanup failed: {}", error.message);
        }
        let state = self.require_state_mut()?;
        state.close_tab(&tab_id).await?;
        if let Some(session) = closing_session {
            self.disable_fetch_sessions(&[session]).await;
        }
        if self.current_page().is_some() {
            self.sync_current_target_features().await?;
        }
        Ok(Reply::text(format!("Closed tab [{tab_id}]")))
    }
}
