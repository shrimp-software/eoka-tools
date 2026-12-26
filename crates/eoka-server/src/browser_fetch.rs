use eoka::{Browser, BrowserContext, FetchRequest, FetchResponse, Page};
use eoka_protocol::sidecar::ServerError;
use eoka_protocol::{Answer, ChallengeVendor, ErrorDetail, FetchArgs, FetchedResponse, Reply};

use crate::clearance::{self, Refresh, Site};

#[derive(Clone, Copy)]
pub struct Network<'a> {
    pub page: Option<&'a Page>,
    pub browser: Option<&'a Browser>,
    pub context: Option<&'a BrowserContext>,
}

#[derive(Clone, Copy)]
enum Sender<'a> {
    Page(&'a Page),
    Browser(&'a Browser),
    Context(&'a BrowserContext),
}

impl Sender<'_> {
    async fn send(self, request: &FetchRequest) -> eoka::Result<FetchResponse> {
        match self {
            Self::Page(page) => page.fetch(request).await,
            Self::Browser(browser) => browser.fetch(request).await,
            Self::Context(context) => context.fetch(request).await,
        }
    }
}

impl<'a> Network<'a> {
    async fn sender(self, from: bool) -> Result<Sender<'a>, ServerError> {
        if let Some(page) = self.page {
            if !from && on_web_page(page).await {
                return Ok(Sender::Page(page));
            }
        }
        match (self.context, self.browser) {
            (Some(context), _) => Ok(Sender::Context(context)),
            (None, Some(browser)) => Ok(Sender::Browser(browser)),
            (None, None) => Err(crate::engine::no_tab()),
        }
    }
}

async fn on_web_page(page: &Page) -> bool {
    page.url().await.is_ok_and(|url| {
        url::Url::parse(&url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    })
}

pub async fn fetch(network: Network<'_>, args: FetchArgs) -> Answer {
    let failed =
        |code: &str, message: &str| ServerError::from_detail(ErrorDetail::new(code, message));
    let sender = network.sender(args.from.is_some()).await?;
    let mut request = FetchRequest::get(args.url);
    request.max_bytes = 8192;
    request.body = args.body;
    request.referrer = args.from;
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
    let tabs = network.browser.map(|browser| Tabs {
        browser,
        context: network.context,
    });
    let site = tabs.map(|tabs| Site::of(tabs, &request.url));
    let generation = site.as_ref().and_then(Site::generation);
    let mut result = send(sender, &request).await?;
    if let (Some(vendor), Some(tabs), Some(site)) = (clearance::challenge(&result), tabs, &site) {
        let landed = Site::of(tabs, &result.url);
        let seen = generation.filter(|_| landed.same_as(site));
        let refresh = landed.refresh(seen).await;
        result = cleared(sender, tabs, &request, vendor, &result, refresh).await?;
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

async fn send(sender: Sender<'_>, request: &FetchRequest) -> Result<FetchedResponse, ServerError> {
    sender
        .send(request)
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

#[derive(Clone, Copy)]
pub struct Tabs<'a> {
    pub browser: &'a Browser,
    pub context: Option<&'a BrowserContext>,
}

impl Tabs<'_> {
    pub fn have_their_own_windows(self) -> bool {
        match self.context {
            Some(context) => context.timezone().is_some(),
            None => self.browser.owns_process(),
        }
    }
}

async fn cleared(
    sender: Sender<'_>,
    tabs: Tabs<'_>,
    request: &FetchRequest,
    vendor: ChallengeVendor,
    challenged: &FetchedResponse,
    mut refresh: Refresh<'_>,
) -> Result<FetchedResponse, ServerError> {
    let url = &challenged.url;
    if refresh.raced() {
        let waited = send(sender, request).await?;
        if clearance::challenge(&waited).is_none() {
            return Ok(waited);
        }
    }
    let clearance = refresh
        .clear(tabs, url, &request.method, vendor)
        .await
        .map_err(|error| unresolved(vendor, &error, challenged))?;
    drop(refresh);
    let mut response = send(sender, request).await?;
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
