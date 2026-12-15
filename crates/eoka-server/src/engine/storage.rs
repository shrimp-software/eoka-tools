use super::*;

pub(super) struct LoadStatePlan {
    path: String,
    saved: SavedState,
    navigate: bool,
}

impl LoadStatePlan {
    pub(super) fn new(args: &LoadStateArgs) -> Result<Self, ServerError> {
        let saved = read_saved_state_file(&args.path)?;
        let navigate = !args.no_navigate && !saved.url.is_empty();
        if navigate {
            crate::url_policy::ensure_url_allowed(&saved.url)
                .map_err(crate::url_policy::blocked)?;
        }
        Ok(Self {
            path: args.path.clone(),
            saved,
            navigate,
        })
    }

    pub(super) async fn run(self, tab: Arc<Tab>) -> Answer {
        let saved = &self.saved;
        let reload_after_restore = if self.navigate {
            tab.page.goto(&saved.url).await?;
            let _ = wait_for_stable(&tab.page).await;
            state_url_can_reload(&saved.url)
        } else {
            page_url_can_reload_state(&tab.page).await
        };
        let restored = restore_state_and_maybe_reload(&tab, saved, reload_after_restore).await?;

        Ok(Reply::text(format!(
            "Loaded state from {} ({} cookies, {} localStorage, {} sessionStorage).{}",
            self.path,
            saved.cookies.len(),
            restored.local_restored,
            restored.session_restored,
            restored.notice(&saved.url)
        )))
    }
}

impl Engine {
    pub(super) async fn cmd_load_state(&mut self, args: &LoadStateArgs) -> Answer {
        let plan = LoadStatePlan::new(args)?;
        self.ensure_browser().await?;
        let state = self.require_state_mut()?;
        let tab = match state.current_tab() {
            Some(tab) => tab,
            None if plan.navigate => state.ensure_blank_tab().await?,
            None => return Err(no_tab()),
        };
        plan.run(tab).await
    }
}

pub(super) async fn restore_state_and_maybe_reload(
    tab: &crate::tabs::Tab,
    saved: &SavedState,
    reload_after_restore: bool,
) -> eoka::Result<crate::saved_state::StorageRestoreReport> {
    let restored = restore_state(&tab.page, saved).await?;

    if reload_after_restore {
        tab.page.act(eoka::Action::reload()).await?;
        let _ = wait_for_stable(&tab.page).await;
    }

    Ok(restored)
}

pub(super) async fn page_url_can_reload_state(page: &eoka::Page) -> bool {
    page.url().await.is_ok_and(|url| state_url_can_reload(&url))
}

pub(super) fn state_url_can_reload(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

#[expect(
    clippy::string_slice,
    reason = "indices come from find on ASCII delimiters"
)]
pub(super) fn web_origin(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let scheme = url[..scheme_end].to_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let rest = &url[scheme_end + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    if authority_end == 0 {
        return None;
    }
    Some(format!(
        "{}://{}",
        scheme,
        rest[..authority_end].to_lowercase()
    ))
}

pub(super) fn same_web_origin(left: &str, right: &str) -> bool {
    match (web_origin(left), web_origin(right)) {
        (Some(left_origin), Some(right_origin)) => left_origin == right_origin,
        _ => false,
    }
}

pub(super) fn read_saved_state_file(path: &str) -> Result<SavedState, ServerError> {
    let unreadable = |error: &dyn std::fmt::Display| {
        ServerError::coded(
            eoka_protocol::DetailCode::StateFileUnreadable,
            format!("{path}: {error}"),
        )
    };
    crate::file_policy::ensure_path_allowed(path, crate::file_policy::Access::Read)
        .map_err(|message| ServerError::coded(eoka_protocol::DetailCode::InvalidInput, message))?;
    let json = std::fs::read_to_string(path).map_err(|e| unreadable(&e))?;
    let saved: SavedState = serde_json::from_str(&json).map_err(|e| unreadable(&e))?;
    crate::url_policy::ensure_url_allowed(&saved.url)
        .map_err(|error| crate::url_policy::blocked(&format!("{path}: {error}")))?;
    Ok(saved)
}

fn check_cookie(name: &str, value: &str) -> Result<(), ServerError> {
    let unsafe_char = |c: char| c.is_control() || c == ';';
    if name.is_empty() || name.contains(|c: char| unsafe_char(c) || c == '=') {
        return Err(ServerError::invalid_params(
            "A cookie name must be non-empty, without `=`, `;` or control characters",
        ));
    }
    if value.contains(unsafe_char) {
        return Err(ServerError::invalid_params(
            "A cookie value cannot hold `;` or control characters; percent-encode them (`%3B`)",
        ));
    }
    Ok(())
}

pub(super) fn resolve_open_url_for_state(
    url: &str,
    saved: Option<&SavedState>,
) -> Result<String, ServerError> {
    if url.starts_with('/') && !url.starts_with("//") {
        let relative = || {
            let path = url.split(['?', '#']).next().unwrap_or_default();
            ServerError::coded(
                eoka_protocol::DetailCode::InvalidInput,
                format!(
                    "{path} is relative; pass the full URL, such as https://example.com{path}, open an http(s) page first, or load a saved state whose http(s) URL gives the site"
                ),
            )
        };
        let saved = saved.ok_or_else(relative)?;
        let origin = web_origin(&saved.url).ok_or_else(relative)?;
        return Ok(format!("{origin}{url}"));
    }
    checked_navigation_url(url)?;
    Ok(url.to_string())
}

fn no_web_storage(error: ServerError) -> ServerError {
    if !error
        .message
        .contains("SecurityError: Failed to read the '")
    {
        return error;
    }
    ServerError::coded(
        eoka_protocol::DetailCode::PreconditionFailed,
        "this page has no web storage (about:blank, data: URLs and sandboxed pages have none); open an http(s) page first",
    )
}

pub(super) fn checked_navigation_url(url: &str) -> Result<(), ServerError> {
    let refused = |why: String| {
        Err(ServerError::coded(
            eoka_protocol::DetailCode::InvalidInput,
            why,
        ))
    };
    match url::Url::parse(url) {
        Err(error) => refused(format!(
            "{url:?} is not a URL ({error}); pass a full URL such as https://example.com/ or a path relative to an open http(s) page"
        )),
        Ok(parsed) if parsed.scheme() == "javascript" => {
            refused("javascript: URLs are not opened; run script with eval".to_owned())
        }
        Ok(parsed)
            if parsed.cannot_be_a_base()
                && parsed.path().starts_with(|c: char| c.is_ascii_digit()) =>
        {
            refused(format!(
                "{url:?} has no scheme; pass http://{url} or https://{url}"
            ))
        }
        Ok(_) => Ok(()),
    }
}

pub(super) fn state_should_prime_open(saved: &SavedState, url: &str) -> bool {
    same_web_origin(&saved.url, url)
        && (!saved.local_storage.is_empty() || !saved.session_storage.is_empty())
}

pub(super) fn build_storage_seed_js(saved: &SavedState) -> Option<String> {
    if saved.local_storage.is_empty() && saved.session_storage.is_empty() {
        return None;
    }

    let origin = web_origin(&saved.url)?;
    let local = serde_json::to_string(&saved.local_storage).ok()?;
    let session = serde_json::to_string(&saved.session_storage).ok()?;
    Some(format!(
        "(() => {{\
            if (location.origin !== {origin}) return;\
            try {{ const d = {local}; for (const [k,v] of Object.entries(d)) localStorage.setItem(k,v); }} catch (_e) {{}}\
            try {{ const d = {session}; for (const [k,v] of Object.entries(d)) sessionStorage.setItem(k,v); }} catch (_e) {{}}\
        }})();",
        origin = json_str(&origin)
    ))
}

impl super::scope::PageScope {
    pub(super) async fn cmd_cookies(&self) -> Answer {
        let tab = self.require_tab()?;
        let cookies = tab.page.cookies().await?;
        let cookies: Vec<eoka_protocol::Cookie> = cookies
            .into_iter()
            .map(|c| eoka_protocol::Cookie {
                name: c.name,
                value: c.value,
                domain: c.domain,
                path: c.path,
                http_only: c.http_only,
                secure: c.secure,
                same_site: c.same_site,
                expires: c.expires,
                partition_key: c.partition_key.map(|key| eoka_protocol::CookiePartition {
                    top_level_site: key.top_level_site,
                    has_cross_site_ancestor: key.has_cross_site_ancestor,
                }),
            })
            .collect();
        Reply::json(cookies)
    }

    pub(super) async fn cmd_set_cookie(&self, args: &SetCookieArgs) -> Answer {
        let name = args.name.as_str();
        let value = args.value.as_str();
        let path = args.path.as_deref().unwrap_or("/");
        check_cookie(name, value)?;

        let tab = self.require_tab()?;
        let domain = match args.domain.as_deref() {
            Some(d) => d.to_string(),
            None => tab.page.eval("location.hostname").no_await().await?,
        };
        if domain.is_empty() {
            return Err(ServerError::invalid_params(
                "This page has no host to set a cookie for; pass --domain or open a site first",
            ));
        }

        let cookie = {
            let mut built = eoka::SessionCookie::default();
            built.name = name.to_string();
            built.value = value.to_string();
            built.domain = domain;
            built.path = path.to_string();
            built.secure = false;
            built.http_only = false;
            built.same_site = None;
            built.expires = None;
            built
        };
        tab.page.set_cookies([cookie]).await?;
        Ok(Reply::text(format!("Set cookie: {name}={value}")))
    }

    pub(super) async fn cmd_delete_cookie(&self, args: &DeleteCookieArgs) -> Answer {
        let name = args.name.as_str();
        let tab = self.require_tab()?;
        let (host, exact) = match args.domain.as_deref() {
            Some(domain) => (domain.trim_start_matches('.').to_ascii_lowercase(), true),
            None => (
                tab.page
                    .eval::<String>("location.hostname")
                    .no_await()
                    .await?
                    .to_ascii_lowercase(),
                false,
            ),
        };
        let matching: Vec<_> = tab
            .page
            .all_cookies()
            .await?
            .into_iter()
            .filter(|c| {
                let domain = c.domain.to_ascii_lowercase();
                c.name == name
                    && match domain.strip_prefix('.') {
                        Some(parent) if !exact => host == parent || host.ends_with(&domain),
                        Some(parent) => host == parent,
                        None => host == domain,
                    }
            })
            .collect();
        if matching.is_empty() {
            return Ok(Reply::text(format!(
                "No cookie named {name} on {host}; nothing deleted"
            )));
        }
        for cookie in &matching {
            let mut params = json!({ "name": name, "domain": cookie.domain, "path": cookie.path });
            if let Some(key) = &cookie.partition_key {
                params["partitionKey"] = json!({
                    "topLevelSite": key.top_level_site,
                    "hasCrossSiteAncestor": key.has_cross_site_ancestor,
                });
            }
            tab.page
                .session()
                .send::<_, Value>("Network.deleteCookies", &params)
                .await?;
        }
        Ok(Reply::text(match matching.as_slice() {
            [one] => format!("Deleted cookie: {name} ({}{})", one.domain, one.path),
            many => format!("Deleted {} cookies named {name}", many.len()),
        }))
    }

    pub(super) async fn cmd_clear_cookies(&self) -> Answer {
        let tab = self.require_tab()?;
        tab.page.clear_all_cookies().await?;
        Ok(Reply::text("Cleared all cookies"))
    }

    pub(super) async fn cmd_storage(&self, args: &StorageArgs) -> Answer {
        let key = args.key.as_deref();
        let session = args.session_storage;
        let s = if session {
            "sessionStorage"
        } else {
            "localStorage"
        };
        let tab = self.require_tab()?;

        if let Some(k) = key {
            let js = format!("{}.getItem({})", s, json_str(k));
            let val: Value = tab
                .page
                .eval(&js)
                .await
                .map_err(|error| no_web_storage(error.into()))?;
            Ok(Reply::Data(val))
        } else {
            let js = format!("JSON.stringify(Object.fromEntries(Object.entries({s})))");
            Ok(Reply::Data(
                eval_json_or_string(&tab.page, &js)
                    .await
                    .map_err(no_web_storage)?,
            ))
        }
    }

    pub(super) async fn cmd_set_storage(&self, args: &SetStorageArgs) -> Answer {
        let key = args.key.as_str();
        let value = args.value.as_str();
        let session = args.session_storage;
        let s = if session {
            "sessionStorage"
        } else {
            "localStorage"
        };
        let tab = self.require_tab()?;
        let js = format!("{}.setItem({}, {})", s, json_str(key), json_str(value));
        tab.page
            .eval(&js)
            .no_await()
            .discard()
            .await
            .map_err(|error| no_web_storage(error.into()))?;
        Ok(Reply::text(format!("Set {s}.{key} = \"{value}\"")))
    }

    pub(super) async fn cmd_dump_storage(&self) -> Answer {
        let tab = self.require_tab()?;
        let js = "JSON.stringify({\
                    localStorage: Object.fromEntries(Object.entries(localStorage)),\
                    sessionStorage: Object.fromEntries(Object.entries(sessionStorage))\
                })";
        Ok(Reply::Data(
            eval_json_or_string(&tab.page, js)
                .await
                .map_err(no_web_storage)?,
        ))
    }

    pub(super) async fn cmd_save_state(&self, args: &PathArgs) -> Answer {
        let path = args.path.as_str();
        let tab = self.require_tab()?;
        let state = capture_state(&tab.page).await?;
        let json = serde_json::to_string_pretty(&state)?;
        crate::saved_state::write_state_file(std::path::Path::new(path), json.as_bytes())?;
        Ok(Reply::text(format!(
            "Saved state to {} ({} cookies, {} localStorage, {} sessionStorage)",
            path,
            state.cookies.len(),
            state.local_storage.len(),
            state.session_storage.len()
        )))
    }
}

#[cfg(test)]
mod tests;
