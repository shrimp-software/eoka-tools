use eoka::{FetchRequest, Page};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Answer, ErrorDetail, FetchArgs, Reply};

pub async fn fetch(page: &Page, args: FetchArgs) -> Answer {
    let failed =
        |code: &str, message: &str| ServerError::from_detail(ErrorDetail::new(code, message));
    let mut request = FetchRequest::get(args.url);
    request.max_bytes = 8192;
    request.body = args.body;
    if let Some(method) = args.method {
        request.method = method;
    }
    if let Some(redirect) = args.redirect {
        request.redirect = serde_json::from_value(serde_json::Value::String(redirect))
            .map_err(|_| failed("invalid_input", "redirect must be follow, manual, or error"))?;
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
    let result = page.fetch(&request).await.map_err(|error| {
        ServerError::from_detail(
            ErrorDetail::new("fetch_failed", error.to_string()).retryable(false),
        )
    })?;
    if !args.body_only {
        return Reply::json(eoka_protocol::FetchedResponse::from(result));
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
    .with_result(serde_json::to_value(eoka_protocol::FetchedResponse::from(
        result,
    ))?))
}
