use super::*;
use eoka_protocol::{
    ApiCallArgs, ApiCallResult, ApiCompileArgs, ApiCompileResult, ApiSpec, ApiToken, ApiTokenSource,
};
use serde_json::Map;

use crate::script::refused;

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

fn signed_out(
    endpoint: &eoka_protocol::ApiEndpoint,
    response: &eoka::BoundedFetchResponse,
) -> Option<String> {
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
        self.api_tokens
            .retain(|key, _| !key.starts_with(&format!("{kept}\u{0}")));
        Reply::json(ApiCompileResult {
            kept,
            spec,
            warnings,
        })
    }

    pub(super) async fn api_call(&mut self, args: ApiCallArgs) -> Answer {
        let spec = crate::api::library::load(&args.name)
            .map_err(|message| refused("api_invalid", message))?;
        let endpoint = crate::api::endpoint(&spec, &args.endpoint)
            .map_err(|message| refused("api_invalid", message))?
            .clone();
        let values = crate::api::values(&endpoint, &args.args)
            .map_err(|message| refused("api_invalid", message))?;
        let page = self.api_page(&spec).await?;
        let mut refreshed = false;
        loop {
            let tokens = self
                .api_token_values(&spec, &page, &endpoint.tokens, refreshed)
                .await?;
            let pairs: Vec<(&ApiToken, String)> = endpoint.tokens.iter().zip(tokens).collect();
            let prepared = crate::api::prepare(&spec, &endpoint, &values, &pairs)
                .map_err(|message| refused("api_invalid", message))?;
            let mut request = eoka::BoundedFetchRequest::get(prepared.url);
            request.method = prepared.method;
            request.headers = prepared.headers.into_iter().collect();
            request.body = prepared.body;
            request.max_bytes = eoka::MAX_TEXT_FETCH_BYTES;
            let response = page.fetch_bounded(&request).await.map_err(|error| {
                ServerError::from_detail(
                    eoka_protocol::ErrorDetail::new("fetch_failed", error.to_string())
                        .retryable(false),
                )
            })?;
            let signed_out = signed_out(&endpoint, &response);
            if (REFUSED.contains(&response.status) || signed_out.is_some()) && !refreshed {
                page.goto(&spec.page).await?;
                refreshed = true;
                continue;
            }
            if REFUSED.contains(&response.status) {
                return Err(refused(
                    "api_refused",
                    format!(
                        "{} answered {} even after loading {} again. Sign in or clear its challenge in the browser, or do the task with its kept script, then call again",
                        spec.site, response.status, spec.page
                    ),
                ));
            }
            if let Some(landing) = signed_out {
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
                .then(|| crate::api::next(&endpoint, &values, &data))
                .flatten();
            return Reply::json(ApiCallResult {
                status: response.status,
                data,
                next,
                refreshed,
            });
        }
    }

    async fn api_page(&mut self, spec: &ApiSpec) -> Result<eoka::Page, ServerError> {
        self.ensure_browser().await?;
        let wanted = origin(&spec.page);
        if let Some(tab) = self.require_state()?.current_tab() {
            if origin(&tab.page.url().await.unwrap_or_default()) == wanted {
                return Ok(tab.page.clone());
            }
        }
        for page in self.open_pages() {
            if origin(&page.url().await.unwrap_or_default()) == wanted {
                return Ok(page);
            }
        }
        let (_, tab) = self.require_state_mut()?.new_tab(Some(&spec.page)).await?;
        Ok(tab.page.clone())
    }

    async fn api_token_values(
        &mut self,
        spec: &ApiSpec,
        page: &eoka::Page,
        tokens: &[ApiToken],
        fresh: bool,
    ) -> Result<Vec<String>, ServerError> {
        if tokens.is_empty() {
            return Ok(Vec::new());
        }
        let missing = |token: &ApiToken| {
            refused(
                "api_token_missing",
                format!(
                    "{} {} comes from {:?}, which {} does not have now. Load the page and compile again if the site changed",
                    token.location_name(),
                    token.name,
                    token.from,
                    spec.page
                ),
            )
        };
        let cookies: Map<String, serde_json::Value> = if tokens
            .iter()
            .any(|token| matches!(token.from, ApiTokenSource::Cookie(_)))
        {
            page.cookies()
                .await?
                .into_iter()
                .map(|cookie| (cookie.name, serde_json::Value::String(cookie.value)))
                .collect()
        } else {
            Map::new()
        };
        let wanted: Vec<&ApiTokenSource> = tokens
            .iter()
            .map(|token| &token.from)
            .filter(|source| crate::api::needs_page(source))
            .filter(|source| fresh || !self.api_tokens.contains_key(&cache_key(&spec.name, source)))
            .collect();
        if !wanted.is_empty() {
            let names = |kind: fn(&ApiTokenSource) -> Option<&String>| {
                wanted
                    .iter()
                    .filter_map(|source| kind(source))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let request = serde_json::json!({
                "page": spec.page,
                "metas": names(|source| match source { ApiTokenSource::Meta(name) => Some(name), _ => None }),
                "inputs": names(|source| match source { ApiTokenSource::Input(name) => Some(name), _ => None }),
            });
            let found: Map<String, serde_json::Value> = page
                .eval(&format!("({})({request})", crate::api::PAGE_TOKENS_SCRIPT))
                .await?;
            for source in wanted {
                let label = match source {
                    ApiTokenSource::Meta(name) => format!("meta:{name}"),
                    ApiTokenSource::Input(name) => format!("input:{name}"),
                    _ => continue,
                };
                if let Some(value) = found.get(&label).and_then(serde_json::Value::as_str) {
                    self.api_tokens
                        .insert(cache_key(&spec.name, source), value.to_owned());
                }
            }
        }
        let mut values = Vec::new();
        for token in tokens {
            let value = match &token.from {
                ApiTokenSource::Cookie(name) => cookies
                    .get(name)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                ApiTokenSource::Storage(key) => {
                    page.eval::<Option<String>>(&format!(
                        "localStorage.getItem({0}) ?? sessionStorage.getItem({0})",
                        serde_json::Value::String(key.clone())
                    ))
                    .await?
                }
                source => self.api_tokens.get(&cache_key(&spec.name, source)).cloned(),
            };
            values.push(value.ok_or_else(|| missing(token))?);
        }
        Ok(values)
    }
}

trait LocationName {
    fn location_name(&self) -> &'static str;
}

impl LocationName for ApiToken {
    fn location_name(&self) -> &'static str {
        match self.location {
            eoka_protocol::ApiLocation::Header => "Header",
            eoka_protocol::ApiLocation::Query => "Query param",
            eoka_protocol::ApiLocation::Body => "Body field",
            eoka_protocol::ApiLocation::Path => "Path param",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::signed_out;
    use serde_json::json;

    fn response(url: &str, body: &str) -> eoka::BoundedFetchResponse {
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
