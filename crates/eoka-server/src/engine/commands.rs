use super::*;

const SCROLL_VIEW_JS: &str = include_str!("../js/scroll_view.js");

impl Engine {
    pub(super) async fn cmd_open(&mut self, args: &OpenArgs) -> Answer {
        let args = &self.resolve_open_url(args.clone()).await;
        let mut plan = scope::OpenPlan::new(args)?;
        self.ensure_browser_with(FirstTab::Needed).await?;
        plan.script_enabled = self.open_script(&plan.url);
        let active_recorder = self.network.clone();
        let tab = async {
            let state = self.require_state_mut()?;
            if state.is_live {
                state.new_tab(None).await?;
                if let Some(recorder) = active_recorder.as_ref() {
                    if recorder.is_active().await {
                        let tab = state.current_tab().ok_or_else(no_tab)?;
                        recorder
                            .follow_tab(&tab)
                            .await
                            .coded(eoka_protocol::DetailCode::Operation)?;
                    }
                }
            }
            if state.current_tab_id.is_some() {
                state.current_tab().ok_or_else(no_tab)
            } else {
                Ok(state.ensure_blank_tab().await?)
            }
        }
        .await?;
        self.sync_fetch_interception().await?;
        let record = self.scope_of(Some(tab)).open(plan).await?;
        self.sync_network_recording().await?;
        Ok(Reply::Action(record))
    }

    pub(super) async fn resolve_open_url(&self, mut args: OpenArgs) -> OpenArgs {
        if args.load_state.is_some()
            || url::Url::parse(&args.url) != Err(url::ParseError::RelativeUrlWithoutBase)
        {
            return args;
        }
        let Some(tab) = self
            .state
            .as_ref()
            .and_then(state::BrowserState::current_tab)
        else {
            return args;
        };
        let Some(base) = tab
            .page
            .url()
            .await
            .ok()
            .and_then(|base| url::Url::parse(&base).ok())
            .filter(|base| matches!(base.scheme(), "http" | "https"))
        else {
            return args;
        };
        if let Ok(joined) = base.join(&args.url) {
            args.url = joined.into();
        }
        args
    }

    pub(super) fn open_script(&mut self, url: &str) -> Option<bool> {
        let enabled = self.script_enabled_for(url);
        if let Some(enabled) = enabled {
            self.script_policy.note_applied(enabled);
        }
        enabled
    }

    pub(super) async fn cmd_recording_start(&mut self, args: RecordingStartArgs) -> Answer {
        let page_id = self
            .require_state()?
            .current_tab_id
            .clone()
            .ok_or_else(no_tab)?;
        let page = self.require_tab()?.page.clone();
        let params = eoka_protocol::sidecar::RecordingStartParams {
            page_id,
            recording_id: args
                .recording_id
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            path: args.path,
            max_width: args.max_width,
            max_height: args.max_height,
            fps: args.fps,
        };
        Reply::json(self.recordings.start(params, Ok(page)).await?)
    }

    pub(super) async fn cmd_recording_control(
        &mut self,
        control: crate::recordings::RecordingControl,
        args: &RecordingIdArgs,
    ) -> Answer {
        let params = json!({"recordingId": args.recording_id});
        crate::recordings::control(&self.recordings, control, params)
            .await
            .map(Reply::Data)
    }

    pub(super) async fn cmd_dialog(&mut self, answer: blockers::DialogAnswer<'_>) -> Answer {
        let tab = self.require_tab()?;
        let page = tab.page.clone();
        let reply = blockers::answer(&self.operations, &page, answer).await?;
        Ok(Reply::text(reply))
    }

    pub(super) async fn cmd_captcha_inject(&mut self, args: &CaptchaInjectArgs) -> Answer {
        self.ensure_browser().await?;
        let token = args.token.as_str();
        let captcha_type = args.captcha_type.as_str();
        let callback = args.callback.as_deref();
        let click_after = args.click_after.as_deref().map(str::to_string);
        let kind = parse_captcha_inject_kind(captcha_type)
            .coded(eoka_protocol::DetailCode::InvalidInput)?;
        let js = build_captcha_inject_js(token, kind, callback);
        let page = self.require_tab()?.page.clone();
        let result: String = page.eval(&js).await?;
        let mut injected = eoka_protocol::CaptchaInjectResult {
            injection: serde_json::from_str(&result)?,
            click_after: None,
            next_action: None,
        };
        if let Some(target) = click_after {
            let clicked = click_once(&page, &target).await?;
            injected.click_after = Some(eoka_protocol::ClickAfter { target, clicked });
        } else {
            injected.next_action = Some(
                "If the page does not advance after callbacks run, click the continuation control again or pass --click-after.".into(),
            );
        }
        Reply::json(injected)
    }

    pub(super) async fn cmd_fake_camera(&mut self, args: &FakeCameraArgs) -> Answer {
        let file_path = args.file.as_str();
        let loop_video = args.loop_video;

        let data = std::fs::read(file_path).map_err(|e| {
            ServerError::coded(
                eoka_protocol::DetailCode::InvalidInput,
                format!("Failed to read video file '{file_path}': {e}"),
            )
        })?;

        let mime = if std::path::Path::new(file_path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("webm"))
        {
            "video/webm"
        } else {
            "video/mp4"
        };

        let b64 = base64::engine::general_purpose::STANDARD.encode(&data);

        let template = include_str!("js/fake_camera.js");
        let js = template
            .replace("/*VIDEO_DATA*/", &b64)
            .replace("/*MIME_TYPE*/", mime)
            .replace("/*LOOP*/", if loop_video { "true" } else { "false" });

        self.ensure_browser().await?;
        let tab = self.require_tab()?;

        self.feeds_camera = true;
        add_init_script(&tab.page, &js).await?;
        let _: String = tab.page.eval(&js).no_await().await.unwrap_or_default();

        let _ = tab
            .page
            .session()
            .send::<_, Value>(
                "Browser.grantPermissions",
                &json!({ "permissions": ["videoCapture", "audioCapture"] }),
            )
            .await;

        Ok(Reply::text(format!(
            "Fake camera injected ({}KB {}, loop={})",
            data.len() / 1024,
            mime,
            loop_video
        )))
    }

    pub(super) async fn cmd_close(&mut self) -> Answer {
        self.stop_session_services().await;
        if let Err(error) = self.recordings.shutdown().await {
            eprintln!("[eoka] recording cleanup failed: {}", error.message);
        }
        if let Some(state) = self.state.take() {
            crate::capture::quiet().await;
            state.close().await?;
        }
        Ok(Reply::text("Browser closed"))
    }
}

fn controls_text(
    mut observation: eoka_protocol::AgentObservation,
    render: fn(&eoka_protocol::AgentObservation) -> String,
    keep: impl Fn(&eoka_protocol::AgentControl) -> bool,
) -> String {
    observation.controls.retain(|control| keep(control));
    observation.page = None;
    observation.tabs.clear();
    observation.warnings.clear();
    observation.truncated = false;
    render(&observation)
}

impl super::scope::PageScope {
    pub(super) async fn cmd_snapshot(&self, args: &SnapshotArgs) -> Answer {
        let tab = self.require_tab()?;
        if args.interactive {
            let observation = self.agent.list(&tab.page).await?;
            return Ok(Reply::text(eoka_protocol::observation_text(&observation)));
        }
        Ok(Reply::text(self.agent.snapshot(&tab.page, args.all).await?))
    }

    pub(super) async fn cmd_screenshot(&self, capture: ScreenshotArgs) -> Answer {
        capture.validate()?;
        if !capture.annotate {
            let page = self.require_tab()?.page.clone();
            return Reply::json(super::page_ops::screenshot(&page, &capture).await?);
        }
        let tab = self.require_tab()?;
        let page = &tab.page;
        let (controls, labels, observation) = self.agent.labelled(page).await?;
        let mut result = super::page_ops::publish_screenshot(&capture, async {
            Ok(annotate::annotated_screenshot(page, &controls, &labels).await?)
        })
        .await?;
        let list = controls_text(observation, eoka_protocol::observation_text, |_| true);
        match &mut result {
            eoka_protocol::ScreenshotResult::Inline(inline) => inline.elements = Some(list),
            eoka_protocol::ScreenshotResult::File(file) => file.elements = Some(list),
        }
        Reply::json(result)
    }

    pub(super) async fn cmd_emulate(&self, args: &EmulateArgs) -> Answer {
        let tab = self.require_tab()?;
        if args.reset || args.desktop {
            let page = tab.page.clone();
            return super::page_ops::viewport(&page, args).await;
        }
        eoka_protocol::sidecar::validate_viewport(args.width, args.height, args.dpr)?;
        let session = tab.page.session();
        session
            .send::<_, Value>(
                "Emulation.setDeviceMetricsOverride",
                &json!({
                    "width": args.width,
                    "height": args.height,
                    "deviceScaleFactor": args.dpr,
                    "mobile": true,
                }),
            )
            .await?;
        let _ = session
            .send::<_, Value>(
                "Emulation.setTouchEmulationEnabled",
                &json!({ "enabled": true, "maxTouchPoints": 5 }),
            )
            .await;
        Reply::json(eoka_protocol::Viewport {
            width: args.width,
            height: args.height,
            dpr: args.dpr,
            mobile: true,
        })
    }

    pub(super) async fn cmd_captcha_detect(&self) -> Answer {
        let page = &self.require_tab()?.page;
        let info = crate::captcha::detect_captcha_on_page(page).await;
        Reply::json(eoka_protocol::CaptchaDetection {
            detected: info.is_some(),
            captcha_type: info.as_ref().map(|info| info.captcha_type.clone()),
            sitekey: info.map(|info| info.sitekey),
        })
    }

    pub(super) async fn cmd_find(&self, args: &TextArgs) -> Answer {
        let needle = args
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if needle.is_empty() {
            return Err(ServerError::invalid_params(
                "find needs text to look for; use view to list every control",
            ));
        }
        let tab = self.require_tab()?;
        let observation = self.agent.list(&tab.page).await?;
        let found = controls_text(observation, eoka_protocol::whole_lists_text, |control| {
            control.name.to_lowercase().contains(&needle)
        });
        Ok(Reply::text(if found.is_empty() {
            format!(
                "No control's name contains \"{}\". Only buttons, links, fields and other controls are searched, not headings or page text.",
                args.text
            )
        } else {
            found
        }))
    }

    pub(super) async fn cmd_scroll(&self, args: &TargetArgs) -> Answer {
        let target_str = args.target.as_str();
        let tab = self.require_tab()?;

        let way = match target_str {
            "up" | "top" => "up",
            "down" | "bottom" => "down",
            _ => {
                let target = self.agent.resolve_target(&tab.page, target_str).await?;
                let id = args
                    .operation
                    .operation_id
                    .clone()
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                let options =
                    crate::operations::commands::options(&serde_json::to_value(&args.operation)?)?;
                let budget = options.timeout_ms.saturating_add(5_000);
                self.operations
                    .submit(
                        tab.page.clone(),
                        id.clone(),
                        eoka::Action::ScrollIntoView { target },
                        options,
                    )
                    .await?;
                return Ok(Reply::Action(self.operations.wait(&id, budget).await?));
            }
        };
        let moved: String = tab
            .page
            .eval(&format!("({SCROLL_VIEW_JS})('{target_str}')"))
            .no_await()
            .await?;
        Ok(Reply::text(match moved.as_str() {
            "page" => format!("Scrolled {target_str}"),
            "" => format!(
                "Nothing moved: neither the page nor a box in the middle of the view scrolls {way} any further. To move another box, scroll to an element inside it."
            ),
            inner => format!("Scrolled {target_str} in {inner}"),
        }))
    }

    pub(super) async fn cmd_headers(&self, args: &HeadersArgs) -> Answer {
        let headers: HashMap<String, String> =
            serde_json::from_str(&args.headers_json).map_err(|error| {
                ServerError::coded(
                    eoka_protocol::DetailCode::InvalidInput,
                    format!("Invalid headers JSON: {error}; pass an object of string values"),
                )
            })?;

        let tab = self.require_tab()?;
        tab.set_extra_headers(headers.clone()).await?;
        Ok(Reply::text(format!("Set {} extra headers", headers.len())))
    }

    pub(super) async fn cmd_console(&self, args: &ConsoleArgs) -> Answer {
        let level = args
            .level
            .as_deref()
            .map(|level| match level.to_ascii_lowercase() {
                warning if warning == "warning" => "warn".to_string(),
                level => level,
            });
        if let Some(other) = level
            .as_deref()
            .filter(|level| !["log", "warn", "error", "info", "debug"].contains(level))
        {
            return Err(ServerError::invalid_params(format!(
                "Unknown console level {other:?}; use log, warn, error, info or debug"
            )));
        }
        let tab = self.require_tab()?;
        ensure_console_capture(&tab).await?;
        let request = match (args.clear, level.as_deref()) {
            (true, Some(level)) => format!("console-clear-{level}"),
            (true, None) => "console-clear".to_string(),
            (false, _) => "console".to_string(),
        };
        let mut entries = read_console_capture(&tab.page, &request).await?;
        if let (Some(level), Some(list)) = (level.as_deref(), entries.as_array_mut()) {
            list.retain(|entry| entry["level"] == level);
        }
        Ok(Reply::Data(entries))
    }

    pub(super) async fn cmd_errors(&self, args: &ClearFlagArgs) -> Answer {
        let tab = self.require_tab()?;
        ensure_console_capture(&tab).await?;
        let request = if args.clear { "errors-clear" } else { "errors" };
        Ok(Reply::Data(read_console_capture(&tab.page, request).await?))
    }

    pub(super) async fn cmd_spa_info(&self) -> Answer {
        let tab = self.require_tab()?;
        let info = crate::spa::detect_router(&tab.page).await?;
        Reply::json(eoka_protocol::SpaInfo {
            router_type: info.router_type.into(),
            current_path: info.current_path,
            can_navigate: info.can_navigate,
        })
    }

    pub(super) async fn cmd_spa_navigate(&self, args: &PathStringArgs) -> Answer {
        let path = args.path.trim();
        if path.is_empty() {
            return Err(ServerError::invalid_params(
                "spa-navigate needs a path, such as /settings",
            ));
        }
        let tab = self.require_tab()?;
        let current = tab.page.url().await?;
        if let Ok(base) = url::Url::parse(&current) {
            if let Ok(target) = base.join(path) {
                if target.origin() != base.origin() {
                    return Err(ServerError::invalid_params(format!(
                        "spa-navigate stays on the page's origin {}; use open for {}",
                        base.origin().ascii_serialization(),
                        target.origin().ascii_serialization()
                    )));
                }
            }
        }
        let info = crate::spa::detect_router(&tab.page).await?;
        crate::spa::spa_navigate(&tab.page, &info.router_type, path).await?;
        let _ = wait_for_stable(&tab.page).await;
        let url = tab.page.url().await?;
        Ok(Reply::text(format!("SPA navigated to: {url}")))
    }
}
