use super::*;
use eoka_protocol::{
    ApiCallArgs, ApiCallResult, ApiCompileArgs, ApiCompileResult, ApiEndpoint, ApiSpec, ApiToken,
    ApiTokenSource, FetchArgs, FetchedResponse,
};
use futures_util::future::FutureExt;
use futures_util::stream::{FuturesUnordered, StreamExt};
use serde_json::Map;
use std::collections::HashSet;
use std::sync::Mutex;
use tokio::sync::RwLock;

use crate::script::refused;
use crate::sync::lock;

const REFUSED: [u16; 3] = [401, 403, 419];

#[derive(serde::Deserialize, Default)]
struct PageClues {
    metas: Vec<(String, String)>,
    inputs: Vec<(String, String)>,
    storage: Vec<(String, String)>,
}

fn origin(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .map(|url| url.origin().ascii_serialization())
}

fn cache_key(api: &str, source: &ApiTokenSource) -> String {
    format!("{api}\u{0}{source:?}")
}

fn signed_out(endpoint: &ApiEndpoint, response: &FetchedResponse) -> Option<String> {
    let html = endpoint.returns.is_some()
        && (200..300).contains(&response.status)
        && serde_json::from_str::<serde_json::Value>(&response.body).is_err()
        && response.body.trim_start().starts_with('<');
    html.then(|| {
        url::Url::parse(&response.url)
            .map_or_else(|_| response.url.clone(), |url| url.path().to_owned())
    })
}

impl Engine {
    pub(super) async fn api_compile(&mut self, args: ApiCompileArgs) -> Answer {
        crate::script::library::key(&args.name)
            .map_err(|message| refused("invalid_input", message))?;
        let page = self.require_tab()?.page.clone();
        let Some(recorder) = self.network.clone() else {
            return Err(refused(
                "api_not_recorded",
                "Nothing was recorded. Start network recording, do the task once, then compile",
            ));
        };
        let exchanges = recorder.exchanges().await;
        let url = page.url().await?;
        let found: PageClues = page
            .eval::<Option<PageClues>>(crate::api::CLUES_SCRIPT)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let cookies = page
            .cookies()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|cookie| (cookie.name, cookie.value))
            .collect();
        let clues = crate::api::Clues {
            page: url,
            typed: crate::api::typed_values(&self.operations.script().steps()),
            cookies,
            metas: found.metas,
            inputs: found.inputs,
            storage: found.storage,
        };
        let (spec, warnings) = crate::api::compile(&args.name, &exchanges, &clues);
        if spec.endpoints.is_empty() {
            return Err(refused("api_not_recorded", warnings.join("; ")));
        }
        let spec = match crate::api::library::existing(&args.name)
            .map_err(|message| refused("api_not_kept", message))?
        {
            Some(kept) => crate::api::merged(kept, spec),
            None => spec,
        };
        let kept = crate::api::library::keep_spec(&spec)
            .map_err(|message| refused("api_not_kept", message))?;
        self.api_tokens.forget(&kept);
        Reply::json(ApiCompileResult {
            kept,
            spec,
            warnings,
        })
    }

    pub(super) async fn api_call(&mut self, args: ApiCallArgs) -> Answer {
        let call = ApiCall::new(&args)?;
        self.ensure_browser().await?;
        let mut client = self.api_client()?;
        let answer = client.answer(&call).await;
        if let Some(opened) = client.opened {
            self.require_state_mut()?.current_tab_id = Some(opened);
        }
        answer
    }

    pub(super) fn api_client(&self) -> Result<ApiClient, ServerError> {
        let state = self.require_state()?;
        Ok(ApiClient {
            browser: state.browser.clone(),
            context: state.context(),
            tabs: state.tabs.clone(),
            tab: state.current_tab(),
            opened: None,
            tokens: self.api_tokens.clone(),
            sync_next_selected: self.sync_next_selected.clone(),
        })
    }
}

#[derive(Clone, Default)]
pub(super) struct ApiTokens {
    values: Arc<Mutex<HashMap<String, String>>>,
    sites: Arc<Mutex<HashMap<Option<String>, SharedSite>>>,
    walks: crate::api::Walks,
}

type SharedSite = Arc<RwLock<Renewals>>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Renewals(u64);

impl ApiTokens {
    fn forget(&self, api: &str) {
        lock(&self.values).retain(|key, _| !key.starts_with(&format!("{api}\u{0}")));
    }

    fn get(&self, api: &str, source: &ApiTokenSource) -> Option<String> {
        lock(&self.values).get(&cache_key(api, source)).cloned()
    }

    fn keep(&self, api: &str, source: &ApiTokenSource, value: String) {
        lock(&self.values).insert(cache_key(api, source), value);
    }

    fn site(&self, page: &str) -> SharedSite {
        lock(&self.sites).entry(origin(page)).or_default().clone()
    }
}

pub(super) struct ApiCall {
    spec: ApiSpec,
    endpoint: ApiEndpoint,
    values: Map<String, Value>,
}

impl ApiCall {
    pub(super) fn new(args: &ApiCallArgs) -> Result<Self, ServerError> {
        let spec = crate::api::library::load(&args.name)
            .map_err(|message| refused("api_invalid", message))?;
        let endpoint = crate::api::endpoint(&spec, &args.endpoint)
            .map_err(|message| refused("api_invalid", message))?
            .clone();
        let values = crate::api::values(&endpoint, &args.args)
            .map_err(|message| refused("api_invalid", message))?;
        Ok(Self {
            spec,
            endpoint,
            values,
        })
    }

    fn page_tokens(&self) -> impl Iterator<Item = &ApiTokenSource> {
        self.endpoint
            .tokens
            .iter()
            .map(|token| &token.from)
            .filter(|source| crate::api::needs_page(source))
    }

    fn reads_storage(&self) -> bool {
        self.endpoint
            .tokens
            .iter()
            .any(|token| matches!(token.from, ApiTokenSource::Storage(_)))
    }

    fn reads_cookies(&self) -> bool {
        self.endpoint
            .tokens
            .iter()
            .any(|token| matches!(token.from, ApiTokenSource::Cookie(_)))
    }

    fn was_refused(&self, response: &FetchedResponse) -> bool {
        REFUSED.contains(&response.status) || signed_out(&self.endpoint, response).is_some()
    }
}

pub(super) struct ApiClient {
    browser: Arc<eoka::Browser>,
    context: Option<Arc<eoka::BrowserContext>>,
    tabs: crate::tabs::Tabs,
    tab: Option<Arc<Tab>>,
    opened: Option<String>,
    tokens: ApiTokens,
    sync_next_selected: Arc<AtomicBool>,
}

impl ApiClient {
    pub(super) async fn answer(&mut self, call: &ApiCall) -> Answer {
        let site = self.tokens.site(&call.spec.page);
        let (renewals, first) = self.send_beside_others(call, &site).await?;
        let refreshed = call.was_refused(&first);
        let response = if refreshed {
            self.send_renewed(call, &site, renewals).await?
        } else {
            first
        };
        let spec = &call.spec;
        if REFUSED.contains(&response.status) {
            return Err(refused(
                "api_refused",
                format!(
                    "{} answered {} even after loading {} again. Sign in or clear its challenge in the browser, or do the task with its kept script, then call again",
                    spec.site, response.status, spec.page
                ),
            ));
        }
        if let Some(landing) = signed_out(&call.endpoint, &response) {
            return Err(refused(
                "api_refused",
                format!(
                    "{} answered with a page from {landing} instead of JSON, even after loading {} again; the browser is probably signed out. Sign in in the browser or load a saved state, then call again",
                    spec.site, spec.page
                ),
            ));
        }
        if response.truncated || response.body_omitted.is_some() {
            return Err(refused(
                "api_response_unreadable",
                format!(
                    "{} answered {} with a body eoka cannot return as text ({})",
                    spec.site,
                    response.status,
                    response.body_omitted.as_deref().unwrap_or("over 16 MiB")
                ),
            ));
        }
        let data = serde_json::from_str(&response.body)
            .unwrap_or_else(|_| serde_json::Value::String(response.body.clone()));
        let next = (200..300)
            .contains(&response.status)
            .then(|| {
                self.tokens
                    .walks
                    .next(&spec.name, &call.endpoint, &call.values, &data)
            })
            .flatten();
        Reply::json(ApiCallResult {
            status: response.status,
            data,
            next,
            refreshed,
        })
    }

    async fn send_beside_others(
        &mut self,
        call: &ApiCall,
        site: &RwLock<Renewals>,
    ) -> Result<(Renewals, FetchedResponse), ServerError> {
        let mut shared = site.read().await;
        let mut page = self.storage_page(call).await;
        if self.lacks_page_token(call) || (page.is_none() && call.reads_storage()) {
            drop(shared);
            let alone = site.write().await;
            if self.lacks_page_token(call) {
                self.load_page_tokens(call).await?;
            }
            if call.reads_storage() {
                page = match self.open_page(&call.spec).await {
                    Some(page) => Some(page),
                    None => Some(self.load_page(&call.spec).await?),
                };
            }
            drop(alone);
            shared = site.read().await;
        }
        let response = self.send(call, page.as_ref()).await?;
        Ok((*shared, response))
    }

    async fn send_renewed(
        &mut self,
        call: &ApiCall,
        site: &RwLock<Renewals>,
        refused_at: Renewals,
    ) -> Result<FetchedResponse, ServerError> {
        let mut alone = site.write().await;
        let already_reloaded = *alone != refused_at;
        let page = match self.open_page(&call.spec).await {
            Some(page) if already_reloaded && !call.reads_storage() => page,
            Some(page) => {
                page.goto(&call.spec.page).await?;
                alone.0 += 1;
                page
            }
            None => {
                let page = self.load_page(&call.spec).await?;
                alone.0 += 1;
                page
            }
        };
        self.load_page_tokens(call).await?;
        self.send(call, Some(&page)).await
    }

    async fn send(
        &mut self,
        call: &ApiCall,
        page: Option<&eoka::Page>,
    ) -> Result<FetchedResponse, ServerError> {
        let tokens = self.token_values(call, page).await?;
        let pairs: Vec<(&ApiToken, String)> = call.endpoint.tokens.iter().zip(tokens).collect();
        let prepared = crate::api::prepare(&call.spec, &call.endpoint, &call.values, &pairs)
            .map_err(|message| refused("api_invalid", message))?;
        self.fetch(
            &call.spec,
            FetchArgs {
                url: prepared.url,
                method: Some(prepared.method),
                headers: Some(serde_json::to_value(prepared.headers)?),
                body: prepared.body,
                redirect: None,
                body_only: false,
                max_body: Some(eoka::MAX_TEXT_FETCH_BYTES),
                from: Some(call.spec.page.clone()),
            },
        )
        .await
    }

    async fn fetch(&self, spec: &ApiSpec, args: FetchArgs) -> Result<FetchedResponse, ServerError> {
        crate::url_policy::ensure_url_allowed(&args.url).map_err(|error| {
            ServerError::coded(eoka_protocol::DetailCode::FileUrlBlocked, error)
        })?;
        let network = crate::browser_fetch::Network {
            page: None,
            browser: Some(&self.browser),
            context: self.context.as_deref(),
        };
        let reply = crate::browser_fetch::fetch(network, args).await?;
        let failed = || {
            refused(
                "api_call_failed",
                format!("{} answered in a form eoka could not read", spec.site),
            )
        };
        let Reply::Data(data) = reply else {
            return Err(failed());
        };
        serde_json::from_value(data).map_err(|_| failed())
    }

    pub(super) async fn open_page(&self, spec: &ApiSpec) -> Option<eoka::Page> {
        let wanted = origin(&spec.page);
        let listed = async {
            let tabs = self.browser.tabs().await.unwrap_or_default();
            tabs.into_iter()
                .filter(|tab| origin(&tab.url) == wanted)
                .map(|tab| tab.id.to_string())
                .collect::<HashSet<_>>()
        }
        .shared();
        let mut answers: FuturesUnordered<_> = self
            .tabs
            .entries()
            .into_iter()
            .map(|(id, page)| {
                let (listed, wanted) = (listed.clone(), &wanted);
                async move {
                    let listed_elsewhere = async {
                        if listed.await.contains(&id) {
                            std::future::pending::<()>().await;
                        }
                    };
                    tokio::select! {
                        biased;
                        shown = page.url() => (origin(&shown.ok()?) == *wanted).then_some(page),
                        () = listed_elsewhere => None,
                    }
                }
            })
            .collect();
        while let Some(page) = answers.next().await {
            if page.is_some() {
                return page;
            }
        }
        None
    }

    async fn storage_page(&self, call: &ApiCall) -> Option<eoka::Page> {
        if call.reads_storage() {
            self.open_page(&call.spec).await
        } else {
            None
        }
    }

    async fn load_page(&mut self, spec: &ApiSpec) -> Result<eoka::Page, ServerError> {
        let tab = self.new_tab(Some(&spec.page)).await?;
        self.browser.activate_tab(tab.page.target_id()).await?;
        Ok(tab.page.clone())
    }

    async fn new_tab(&mut self, url: Option<&str>) -> Result<Arc<Tab>, ServerError> {
        let page = state::open_page(&self.browser, self.context.as_deref(), url).await?;
        let id = page.target_id().to_string();
        let tab = self.tabs.insert(id.clone(), page);
        self.sync_next_selected.store(true, Ordering::SeqCst);
        self.tab = Some(tab.clone());
        self.opened = Some(id);
        Ok(tab)
    }

    fn lacks_page_token(&self, call: &ApiCall) -> bool {
        call.page_tokens()
            .any(|source| self.tokens.get(&call.spec.name, source).is_none())
    }

    async fn load_page_tokens(&self, call: &ApiCall) -> Result<(), ServerError> {
        let spec = &call.spec;
        if call.page_tokens().next().is_none() {
            return Ok(());
        }
        let request = FetchArgs {
            url: spec.page.clone(),
            method: None,
            headers: Some(serde_json::json!({"accept": "text/html"})),
            body: None,
            redirect: None,
            body_only: false,
            max_body: Some(eoka::MAX_TEXT_FETCH_BYTES),
            from: Some(spec.page.clone()),
        };
        let html = self.fetch(spec, request).await?.body;
        for source in call.page_tokens() {
            if let Some(value) = crate::api::page_token(&html, source) {
                self.tokens.keep(&spec.name, source, value);
            }
        }
        Ok(())
    }

    async fn token_values(
        &mut self,
        call: &ApiCall,
        page: Option<&eoka::Page>,
    ) -> Result<Vec<String>, ServerError> {
        let spec = &call.spec;
        let missing = |token: &ApiToken| {
            let location = match token.location {
                eoka_protocol::ApiLocation::Header => "Header",
                eoka_protocol::ApiLocation::Query => "Query param",
                eoka_protocol::ApiLocation::Body => "Body field",
                eoka_protocol::ApiLocation::Path => "Path param",
            };
            refused(
                "api_token_missing",
                format!(
                    "{location} {} comes from {:?}, which {} does not have now. Load the page and compile again if the site changed",
                    token.name,
                    token.from,
                    spec.page
                ),
            )
        };
        let cookies = if call.reads_cookies() {
            self.cookies(spec).await?
        } else {
            Map::new()
        };
        let mut values = Vec::new();
        for token in &call.endpoint.tokens {
            let value = match (&token.from, page) {
                (ApiTokenSource::Cookie(name), _) => cookies
                    .get(name)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                (ApiTokenSource::Storage(key), Some(page)) => {
                    page.eval::<Option<String>>(&format!(
                        "localStorage.getItem({0}) ?? sessionStorage.getItem({0})",
                        serde_json::Value::String(key.clone())
                    ))
                    .await?
                }
                (source, _) => self.tokens.get(&spec.name, source),
            };
            values.push(value.ok_or_else(|| missing(token))?);
        }
        Ok(values)
    }

    async fn cookies(
        &mut self,
        spec: &ApiSpec,
    ) -> Result<Map<String, serde_json::Value>, ServerError> {
        let tab = match &self.tab {
            Some(tab) => tab.clone(),
            None => self.new_tab(None).await?,
        };
        let host = url::Url::parse(&spec.site)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default();
        Ok(tab
            .page
            .all_cookies()
            .await?
            .into_iter()
            .filter(|cookie| {
                let domain = cookie.domain.trim_start_matches('.');
                host == domain || host.ends_with(&format!(".{domain}"))
            })
            .map(|cookie| (cookie.name, serde_json::Value::String(cookie.value)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::signed_out;
    use serde_json::json;

    fn response(url: &str, body: &str) -> eoka_protocol::FetchedResponse {
        serde_json::from_value(json!({"url":url,"status":200,"statusText":"OK","type":"basic",
            "redirected":true,"headers":{},"body":body,"truncated":false,"bytesRead":body.len(),"bodyOmitted":null}))
        .unwrap()
    }

    #[test]
    fn a_json_endpoint_answering_a_login_page_reads_as_signed_out() {
        let endpoint = eoka_protocol::ApiEndpoint {
            returns: Some(json!({"type":"object"})),
            ..Default::default()
        };
        let login = response(
            "http://shop.test/login?next=/api/orders",
            "<!doctype html><form>",
        );
        assert_eq!(signed_out(&endpoint, &login).as_deref(), Some("/login"));
        let json = response("http://shop.test/api/orders", r#"{"items":[]}"#);
        assert_eq!(signed_out(&endpoint, &json), None);
        let text = eoka_protocol::ApiEndpoint::default();
        assert_eq!(signed_out(&text, &login), None);
    }
}
