use eoka::{BoundedFetchRequest, Browser, Page};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Answer, ChallengeVendor, ErrorDetail, FetchArgs, FetchedResponse, Reply};

use crate::clearance::{self, Refresh};

pub async fn fetch(page: &Page, browser: Option<&Browser>, args: FetchArgs) -> Answer {
    let failed =
        |code: &str, message: &str| ServerError::from_detail(ErrorDetail::new(code, message));
    let mut request = BoundedFetchRequest::get(args.url);
    request.body = args.body;
    if let Some(method) = args.method {
        request.method = method;
    }
    if let Some(redirect) = args.redirect {
        request.redirect = redirect;
    }
    if let Some(max_bytes) = args.max_body {
        request.max_bytes = max_bytes;
    }
    if let Some(headers) = args.headers {
        request.headers = serde_json::from_value(headers).map_err(|_| {
            failed(
                "invalid_input",
                "Headers must be an object of string values",
            )
        })?;
    }
    if request.method.is_empty()
        || !request
            .method
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c))
    {
        return Err(failed(
            "invalid_input",
            &format!("{:?} is not an HTTP method", request.method),
        ));
    }
    if request.body.is_some()
        && ["GET", "HEAD"]
            .iter()
            .any(|method| request.method.eq_ignore_ascii_case(method))
    {
        return Err(failed(
            "invalid_input",
            &format!(
                "a {} request cannot have a body; send it as POST",
                request.method.to_ascii_uppercase()
            ),
        ));
    }
    let generation = Refresh::generation();
    let mut result = send(page, &request).await?;
    if let (Some(vendor), Some(browser)) = (clearance::challenge(&result), browser) {
        result = cleared(page, browser, &request, vendor, &result, generation).await?;
    }
    if !args.body_only {
        return Reply::json(result);
    }
    if result.body_omitted.as_deref() == Some("binary") {
        return Err(failed(
            "fetch_binary_body",
            "Binary body omitted; use eoka download --url or --click with --out",
        ));
    }
    if !result.truncated {
        return Ok(Reply::text(result.body));
    }
    Err(failed(
        "fetch_body_truncated",
        "Body-only output exceeded max_body; increase the bounded limit or inspect JSON output",
    )
    .with_result(serde_json::to_value(result)?))
}

async fn send(page: &Page, request: &BoundedFetchRequest) -> Result<FetchedResponse, ServerError> {
    page.fetch_bounded(request)
        .await
        .map(FetchedResponse::from)
        .map_err(|error| {
            if error.code() == eoka::ErrorCode::InvalidArgument {
                return ServerError::from(error);
            }
            ServerError::from_detail(
                ErrorDetail::new("fetch_failed", error.to_string()).retryable(false),
            )
        })
}

async fn cleared(
    page: &Page,
    browser: &Browser,
    request: &BoundedFetchRequest,
    vendor: ChallengeVendor,
    challenged: &FetchedResponse,
    generation: Option<u64>,
) -> Result<FetchedResponse, ServerError> {
    let url = &challenged.url;
    let before = clearance::cookie(page, vendor).await;
    let mut refresh = Refresh::begin(generation).await;
    if refresh.raced() {
        let waited = send(page, request).await?;
        if clearance::challenge(&waited).is_none() {
            return Ok(waited);
        }
    }
    let clearance = refresh
        .clear(browser, url, &request.method, vendor, before)
        .await
        .map_err(|error| unresolved(vendor, &error.to_string(), challenged))?;
    drop(refresh);
    let mut response = send(page, request).await?;
    if clearance::challenge(&response).is_some() {
        return Err(unresolved(
            vendor,
            "the retry was challenged again",
            &response,
        ));
    }
    response.clearance = Some(clearance);
    Ok(response)
}

fn unresolved(vendor: ChallengeVendor, why: &str, response: &FetchedResponse) -> ServerError {
    let vendor = serde_json::to_value(vendor)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    let error = ServerError::from_detail(ErrorDetail::new(
        "challenge_unresolved",
        format!(
            "A {vendor} challenge answered the request and a browser tab could not clear it: {why}"
        ),
    ));
    match serde_json::to_value(response) {
        Ok(result) => error.with_result(result),
        Err(_) => error,
    }
}
