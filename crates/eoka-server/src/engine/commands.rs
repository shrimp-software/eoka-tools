use super::*;

impl Engine {
    pub(super) async fn cmd_open(&mut self, args: &OpenArgs) -> Result<Response, EngineError> {
        let mut plan = scope::OpenPlan::new(args)?;
        self.ensure_browser().await?;
        plan.script_enabled = self.open_script(&plan.url);
        let active_recorder = self.network.clone();
        let tab = async {
            let state = self.require_state_mut()?;
            if state.is_live {
                state.new_tab(None).await?;
                if let Some(recorder) = active_recorder.as_ref() {
                    if recorder.is_active().await {
                        let session = state
                            .current_tab()
                            .ok_or_else(no_tab)?
                            .page
                            .session()
                            .clone();
                        recorder
                            .update_session(&session)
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
        let record = self.scope_of(Some(tab)).open(plan).await?;
        self.sync_current_target_features().await?;
        Ok(Response::action_result(record))
    }

    pub(super) fn open_script(&mut self, url: &str) -> Option<bool> {
        let enabled = self.script_enabled_for(url);
        if let Some(enabled) = enabled {
            self.script_policy.note_applied(enabled);
        }
        enabled
    }

    pub(super) async fn cmd_recording_start(
        &mut self,
        args: RecordingStartArgs,
    ) -> Result<Response, EngineError> {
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
        let record = self.recordings.start(params, Ok(page)).await;
        recording_response(record.and_then(|record| {
            serde_json::to_value(record)
                .map_err(|e| eoka_protocol::sidecar::ServerError::internal(e.to_string()))
        }))
    }

    pub(super) async fn cmd_recording_control(
        &mut self,
        control: crate::recordings::RecordingControl,
        args: &RecordingIdArgs,
    ) -> Result<Response, EngineError> {
        let params = json!({"recordingId": args.recording_id});
        recording_response(crate::recordings::control(&self.recordings, control, params).await)
    }

    pub(super) async fn cmd_dialog(
        &mut self,
        answer: blockers::DialogAnswer<'_>,
    ) -> Result<Response, EngineError> {
        let tab = self.require_tab()?;
        tab.invalidate();
        let page = tab.page.clone();
        let reply = blockers::answer(&self.operations, &page, answer).await?;
        Ok(Response::ok_text(reply))
    }

    pub(super) async fn cmd_captcha_inject(
        &mut self,
        args: &CaptchaInjectArgs,
    ) -> Result<Response, EngineError> {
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
        Ok(typed(injected))
    }

    pub(super) async fn cmd_fetch(&mut self, args: FetchArgs) -> Result<Response, EngineError> {
        let page = self.require_tab()?.page.clone();
        self.guard()
            .script("fetch", async {
                Ok::<_, EngineError>(crate::browser_fetch::fetch(&page, args).await)
            })
            .await
    }

    pub(super) async fn cmd_fake_camera(
        &mut self,
        args: &FakeCameraArgs,
    ) -> Result<Response, EngineError> {
        let file_path = args.file.as_str();
        let loop_video = args.loop_video;

        let data = std::fs::read(file_path).map_err(|e| {
            EngineError::coded(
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

        Ok(Response::ok_text(format!(
            "Fake camera injected ({}KB {}, loop={})",
            data.len() / 1024,
            mime,
            loop_video
        )))
    }

    pub(super) async fn cmd_close(&mut self) -> Result<Response, EngineError> {
        self.stop_session_services().await;
        if let Err(error) = self.recordings.shutdown().await {
            eprintln!("[eoka] recording cleanup failed: {}", error.message);
        }
        if let Some(state) = self.state.take() {
            crate::capture::quiet().await;
            state.close().await?;
        }
        Ok(Response::ok_text("Browser closed"))
    }
}

async fn observed_elements(
    tab: &crate::tabs::Tab,
    viewport_only: bool,
) -> Result<Vec<crate::InteractiveElement>, EngineError> {
    let cached = tab.elements();
    if !cached.is_empty() {
        return Ok(cached);
    }
    let elements = observe::observe(&tab.page, viewport_only).await?;
    tab.set_elements(elements.clone());
    Ok(elements)
}

impl super::scope::PageScope {
    pub(super) async fn cmd_snapshot(&self, args: &SnapshotArgs) -> Result<Response, EngineError> {
        let include_all = args.all;
        let tab = self.require_tab()?;

        let result = snapshot::snapshot(&tab.page, include_all).await?;

        Ok(Response::ok_text(result.tree_text))
    }

    pub(super) async fn cmd_observe(&self, args: &ObserveArgs) -> Result<Response, EngineError> {
        let (tab, viewport_only) = self.tab_with_config()?;
        let (elements, data) = observe::inspect(&tab.page, viewport_only, args).await?;
        tab.set_elements(elements);
        Ok(typed(data))
    }

    pub(super) async fn cmd_screenshot(
        &self,
        capture: ScreenshotArgs,
    ) -> Result<Response, EngineError> {
        capture.validate()?;
        if !capture.annotate {
            let page = self.require_tab()?.page.clone();
            return Ok(typed(super::page_ops::screenshot(&page, &capture).await?));
        }
        let (tab, viewport_only) = self.tab_with_config()?;
        let elements = &observed_elements(&tab, viewport_only).await?;
        let page = &tab.page;
        let mut result = super::page_ops::publish_screenshot(&capture, async {
            Ok(annotate::annotated_screenshot(page, elements).await?)
        })
        .await?;
        let mut list = String::new();
        for el in elements {
            let _ = writeln!(list, "{el}");
        }
        match &mut result {
            eoka_protocol::ScreenshotResult::Inline(inline) => inline.elements = Some(list),
            eoka_protocol::ScreenshotResult::File(file) => file.elements = Some(list),
        }
        Ok(typed(result))
    }

    pub(super) async fn cmd_emulate(&self, args: &EmulateArgs) -> Result<Response, EngineError> {
        let tab = self.require_tab()?;
        if args.reset || args.desktop {
            let page = tab.page.clone();
            return Ok(super::page_ops::viewport(&page, args).await?);
        }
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
        Ok(typed(eoka_protocol::Viewport {
            width: args.width,
            height: args.height,
            dpr: args.dpr,
            mobile: true,
        }))
    }

    pub(super) async fn cmd_captcha_detect(&self) -> Result<Response, EngineError> {
        let page = &self.require_tab()?.page;
        let info = crate::captcha::detect_captcha_on_page(page).await;
        Ok(typed(eoka_protocol::CaptchaDetection {
            detected: info.is_some(),
            captcha_type: info.as_ref().map(|info| info.captcha_type.clone()),
            sitekey: info.map(|info| info.sitekey),
        }))
    }

    pub(super) async fn cmd_find(&self, args: &TextArgs) -> Result<Response, EngineError> {
        let text = args.text.as_str();
        let (tab, viewport_only) = self.tab_with_config()?;
        let elements = observed_elements(&tab, viewport_only).await?;

        let needle = text.to_lowercase();
        let matches: Vec<_> = elements
            .iter()
            .filter(|e| {
                e.text.to_lowercase().contains(&needle)
                    || e.placeholder
                        .as_ref()
                        .is_some_and(|p| p.to_lowercase().contains(&needle))
            })
            .collect();

        if matches.is_empty() {
            Ok(Response::ok_text(format!(
                "No elements found matching \"{text}\""
            )))
        } else {
            let out: String = matches.iter().map(|e| format!("{e}\n")).collect();
            Ok(Response::ok_text(out))
        }
    }

    pub(super) async fn cmd_scroll(&self, args: &TargetArgs) -> Result<Response, EngineError> {
        let target_str = args.target.as_str();
        let tab = self.require_tab()?;

        let js = match target_str {
            "up" => "window.scrollBy(0, -window.innerHeight * 0.8)",
            "down" => "window.scrollBy(0, window.innerHeight * 0.8)",
            "top" => "window.scrollTo(0, 0)",
            "bottom" => "window.scrollTo(0, document.body.scrollHeight)",
            _ => {
                let target = self.agent.resolve_target(&tab.page, target_str).await?;
                let id = uuid::Uuid::new_v4().to_string();
                self.operations
                    .submit(
                        tab.page.clone(),
                        id.clone(),
                        eoka::Action::ScrollIntoView { target },
                        Default::default(),
                    )
                    .await?;
                return Ok(Response::action_result(
                    self.operations.wait(&id, 30_000).await?,
                ));
            }
        };
        tab.page.eval(js).no_await().discard().await?;
        Ok(Response::ok_text(format!("Scrolled {target_str}")))
    }

    pub(super) async fn cmd_headers(&self, args: &HeadersArgs) -> Result<Response, EngineError> {
        let headers: HashMap<String, String> =
            serde_json::from_str(&args.headers_json).map_err(|_| {
                EngineError::coded(
                    eoka_protocol::DetailCode::InvalidInput,
                    "Invalid headers JSON",
                )
            })?;

        let tab = self.require_tab()?;
        tab.page.set_extra_headers(headers.clone()).await?;
        Ok(Response::ok_text(format!(
            "Set {} extra headers",
            headers.len()
        )))
    }

    pub(super) async fn cmd_console(&self, args: &ConsoleArgs) -> Result<Response, EngineError> {
        let clear = args.clear;
        let level = args.level.as_deref();

        let tab = self.require_tab()?;
        ensure_console_capture(&tab).await?;

        let js = match level {
            Some(l) => format!(
                "JSON.stringify((__eoka_console || []).filter(e => e.level === {}))",
                json_str(l)
            ),
            None => "JSON.stringify(__eoka_console || [])".into(),
        };
        let parsed = eval_json_or_string(&tab.page, &js).await?;
        if clear {
            let _: String = tab
                .page
                .eval("__eoka_console = []")
                .no_await()
                .await
                .unwrap_or_default();
        }
        Ok(Response::ok(parsed))
    }

    pub(super) async fn cmd_errors(&self, args: &ClearFlagArgs) -> Result<Response, EngineError> {
        let clear = args.clear;
        let tab = self.require_tab()?;
        ensure_console_capture(&tab).await?;

        let parsed = eval_json_or_string(&tab.page, "JSON.stringify(__eoka_errors || [])").await?;
        if clear {
            let _: String = tab
                .page
                .eval("__eoka_errors = []")
                .no_await()
                .await
                .unwrap_or_default();
        }
        Ok(Response::ok(parsed))
    }

    pub(super) async fn cmd_spa_info(&self) -> Result<Response, EngineError> {
        let tab = self.require_tab()?;
        let info = crate::spa::detect_router(&tab.page).await?;
        Ok(typed(eoka_protocol::SpaInfo {
            router_type: info.router_type.into(),
            current_path: info.current_path,
            can_navigate: info.can_navigate,
        }))
    }

    pub(super) async fn cmd_spa_navigate(
        &self,
        args: &PathStringArgs,
    ) -> Result<Response, EngineError> {
        let path = args.path.as_str();
        let result = async {
            let tab = self.require_tab()?;
            let info = crate::spa::detect_router(&tab.page).await?;
            crate::spa::spa_navigate(&tab.page, &info.router_type, path).await?;
            let _ = wait_for_stable(&tab.page).await;
            tab.invalidate();
            Ok::<_, EngineError>(tab.page.url().await?)
        }
        .await;
        let url = result?;
        Ok(Response::ok_text(format!("SPA navigated to: {url}")))
    }
}
