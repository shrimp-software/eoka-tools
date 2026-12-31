use super::*;
use eoka_protocol::{FetchArgs, NetworkReplayArgs};
use futures_util::future::BoxFuture;

impl Engine {
    pub(super) fn network_recorder(&mut self) -> Result<NetworkRecorder, ServerError> {
        if let Some(recorder) = self.network.clone() {
            return Ok(recorder);
        }
        let session = self.require_tab()?.page.session().clone();
        let recorder = NetworkRecorder::spawn(
            format!("session:{}", self.session_name),
            session.transport().clone(),
        );
        self.network = Some(recorder.clone());
        Ok(recorder)
    }

    pub(super) async fn sync_network_recording(&mut self) -> Result<(), ServerError> {
        let Some(recorder) = self.network.clone() else {
            return Ok(());
        };
        if !recorder.is_active().await {
            return Ok(());
        }
        let current = self.require_tab()?;
        let others: Vec<_> = self
            .open_tabs()
            .into_iter()
            .filter(|tab| tab.page.session().session_id() != current.page.session().session_id())
            .collect();
        recorder.follow_beside(&others).await;
        recorder
            .follow_tab(&current)
            .await
            .coded(eoka_protocol::DetailCode::NetworkRecorderFailed)
    }

    pub(super) fn open_pages(&self) -> Vec<eoka::Page> {
        self.state
            .as_ref()
            .map_or_else(Default::default, |state| state.tabs.pages())
    }

    fn open_tabs(&self) -> Vec<Arc<Tab>> {
        self.state
            .as_ref()
            .map_or_else(Default::default, |state| state.tabs.all())
    }

    pub(super) async fn sync_current_target_features(&mut self) -> Result<(), ServerError> {
        self.sync_fetch_interception().await?;
        self.sync_network_recording().await
    }

    pub(super) async fn sync_blocked_target_features(&mut self) -> Result<(), ServerError> {
        self.sync_fetch_interception().await?;
        if let Some(recorder) = &self.network {
            recorder.follow_beside(&self.open_tabs()).await;
        }
        Ok(())
    }

    pub fn is_network_recording(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            match self.network.as_ref() {
                Some(recorder) => recorder.is_active().await,
                None => false,
            }
        })
    }

    pub(super) async fn cmd_network_record_start(
        &mut self,
        args: &NetworkRecordStartArgs,
    ) -> Answer {
        self.ensure_browser().await?;
        if self.current_page().is_none() && !self.tab_closed_itself() {
            self.require_state_mut()?.ensure_blank_tab().await?;
        }
        let patterns = Some(args.patterns.clone())
            .filter(|patterns| !patterns.is_empty())
            .unwrap_or_else(|| NetworkConfig::default().patterns);
        let max_body_bytes = args.max_body_bytes;
        let clear = args.clear;
        let config = NetworkConfig {
            patterns,
            capture_bodies: !args.no_bodies,
            max_body_bytes,
            ..NetworkConfig::default()
        };
        let tab = self.require_tab()?;
        let recorder = self.network_recorder()?;
        if clear {
            recorder.clear().await;
        }
        recorder
            .start(&tab, config)
            .await
            .coded(eoka_protocol::DetailCode::NetworkRecorderFailed)?;
        self.sync_network_recording().await?;
        Reply::json(recorder.status().await)
    }

    pub(super) async fn cmd_network_record_stop(&mut self) -> Answer {
        let Some(recorder) = self.network.clone() else {
            return Reply::json(self.network_idle());
        };
        Reply::json(recorder.stop(&self.open_tabs()).await)
    }

    pub(super) async fn cmd_network_record_status(&mut self) -> Answer {
        match self.network.as_ref() {
            Some(recorder) => Reply::json(recorder.status().await),
            None => Reply::json(self.network_idle()),
        }
    }

    pub(super) async fn cmd_network_log(&mut self, args: &NetworkLogArgs) -> Answer {
        let limit = args.limit.unwrap_or(100).min(1000);
        let Some(recorder) = self.network.as_ref() else {
            return Reply::json(eoka_protocol::NetworkLog {
                meta: self.network_empty_meta(),
                count: 0,
                entries: Vec::new(),
                filters: eoka_protocol::NetworkLogFilters {
                    limit,
                    pattern: args.pattern.clone(),
                    method: args.method.clone(),
                    status: args.status,
                    since: args.since,
                    compact: args.compact,
                },
            });
        };
        let pattern = args.pattern.as_deref();
        let method = args.method.as_deref();
        let status = args.status;
        let since = args.since;
        let compact = args.compact;
        Reply::json(
            recorder
                .log(limit, pattern, method, status, since, compact)
                .await,
        )
    }

    pub(super) async fn cmd_network_show(&mut self, args: &NetworkShowArgs) -> Answer {
        let Some(recorder) = self.network.as_ref() else {
            return Err(entry_not_found(args.id));
        };
        if args.body {
            recorder.settle(5000).await;
        }
        Reply::json(
            recorder
                .show(args.id, args.body, args.max_body)
                .await
                .ok_or_else(|| entry_not_found(args.id))?,
        )
    }

    pub(super) async fn cmd_network_export(&mut self, args: &NetworkExportArgs) -> Answer {
        let path = args.path.as_str();
        let format = args.format.as_str();
        if !matches!(format, "har" | "json") {
            return Err(ServerError::invalid_params(format!(
                "Unknown network export format '{format}'; use har or json"
            )));
        }
        let Some(recorder) = self.network.as_ref() else {
            return Err(recorder_idle());
        };
        Reply::json(
            recorder
                .export(std::path::Path::new(path), format, args.settle_ms)
                .await
                .coded(eoka_protocol::DetailCode::NetworkRecorderFailed)?,
        )
    }

    pub(super) async fn cmd_network_wait(&mut self, args: &NetworkWaitArgs) -> Answer {
        wait(self.network.as_ref(), args).await
    }

    pub(super) async fn cmd_network_clear(&mut self) -> Answer {
        match self.network.as_ref() {
            Some(recorder) => Reply::json(recorder.clear().await),
            None => Reply::json(eoka_protocol::NetworkCleared {
                cleared: true,
                meta: self.network_empty_meta(),
            }),
        }
    }

    fn network_idle(&self) -> eoka_protocol::NetworkRecording {
        eoka_protocol::NetworkRecording {
            meta: self.network_empty_meta(),
            status: network::idle_status(),
        }
    }

    pub(super) fn network_empty_meta(&self) -> eoka_protocol::NetworkMeta {
        eoka_protocol::NetworkMeta {
            namespace: format!("session:{}", self.session_name),
            active: false,
            entry_count: 0,
            in_flight: 0,
            last_id: 0,
            next_since: 0,
            body_pending: 0,
            body_failed: 0,
            warnings: Vec::new(),
            suggested_commands: blockers::Remedies::new(None).network_start(),
        }
    }

    pub(super) async fn cmd_intercept_add(&mut self, args: &InterceptAddArgs) -> Answer {
        let url_pattern = args.url_pattern.clone();
        if url_pattern.trim().is_empty() {
            return Err(ServerError::invalid_params(
                "intercept needs a URL pattern, such as */api/*",
            ));
        }
        if !(100..=599).contains(&args.status) {
            return Err(ServerError::invalid_params(format!(
                "status {} is not an HTTP status; use 100 to 599",
                args.status
            )));
        }
        let capture = args.capture.as_deref().map(std::path::PathBuf::from);
        let respond = args.respond.as_deref().map(std::path::PathBuf::from);
        let status = args.status;
        if let Some(path) = &respond {
            super::intercept_files::check_readable(path)
                .await
                .map_err(|message| {
                    ServerError::coded(eoka_protocol::DetailCode::InvalidInput, message)
                })?;
        }

        let id = self
            .intercept
            .add_rule(url_pattern.clone(), capture, respond, status);
        self.sync_fetch_interception().await?;

        Ok(Reply::text(format!(
            "Added intercept rule #{id} for \"{url_pattern}\""
        )))
    }

    pub(super) async fn cmd_intercept_list(&mut self) -> Answer {
        Reply::json(self.intercept.list())
    }

    pub(super) async fn cmd_intercept_remove(&mut self, args: &IdArgs) -> Answer {
        let id = args.id.as_str();
        if id == "all" {
            self.intercept.remove_all();
            self.sync_fetch_interception().await?;
            Ok(Reply::text("Removed all intercept rules"))
        } else {
            let id_num: usize = id.parse().map_err(|_| {
                ServerError::coded(eoka_protocol::DetailCode::InvalidInput, "Invalid rule ID")
            })?;
            if self.intercept.remove_rule(id_num) {
                self.sync_fetch_interception().await?;
                Ok(Reply::text(format!("Removed rule #{id_num}")))
            } else {
                Err(ServerError::coded(
                    eoka_protocol::DetailCode::InterceptRuleNotFound,
                    format!("Rule #{id_num} not found"),
                ))
            }
        }
    }

    pub(super) async fn cmd_intercept_log(&mut self, args: &ClearFlagArgs) -> Answer {
        self.settle_fetch_worker().await;
        if let Some(recorder) = self.network.clone() {
            self.intercept
                .resolve_network_links(|session_id, network_id, url, method| {
                    let recorder = recorder.clone();
                    let session_id = session_id.map(str::to_string);
                    let network_id = network_id.map(str::to_string);
                    let url = url.to_string();
                    let method = method.to_string();
                    async move {
                        recorder
                            .entry_id_for_network(
                                session_id.as_deref(),
                                network_id.as_deref(),
                                &url,
                                &method,
                            )
                            .await
                    }
                })
                .await;
        }
        let clear = args.clear;
        let result = self.intercept.log();
        if clear {
            self.intercept.clear_log();
        }
        Reply::json(result)
    }
}

pub(super) async fn wait(recorder: Option<&NetworkRecorder>, args: &NetworkWaitArgs) -> Answer {
    let Some(recorder) = recorder else {
        return Err(recorder_idle());
    };
    let timeout = args.timeout.unwrap_or(10_000);
    let found = recorder
        .wait(
            args.pattern.as_deref(),
            args.method.as_deref(),
            args.status,
            args.since,
            args.include_existing,
            timeout,
        )
        .await;
    match found {
        Some(found) => Reply::json(found),
        None if recorder.disconnected().await => Err(ServerError::coded(
            eoka_protocol::DetailCode::BrowserLost,
            "The browser connection ended before a matching network entry arrived",
        )),
        None => Err(ServerError::coded(
            eoka_protocol::DetailCode::NetworkWaitTimeout,
            format!("Timed out waiting {timeout}ms for matching network entry"),
        )),
    }
}

fn recorder_idle() -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::NetworkRecorderIdle,
        "No network recorder has been started",
    )
}

impl Engine {
    pub(super) async fn network_replay_fetch(
        &mut self,
        args: NetworkReplayArgs,
    ) -> Result<FetchArgs, ServerError> {
        let id = args.id;
        let recorder = self.network.as_ref().ok_or_else(|| entry_not_found(id))?;
        recorder
            .replay(args)
            .await
            .ok_or_else(|| entry_not_found(id))?
    }
}

fn entry_not_found(id: u64) -> ServerError {
    ServerError::coded(
        eoka_protocol::DetailCode::NetworkEntryNotFound,
        format!("Network entry #{id} not found"),
    )
}
