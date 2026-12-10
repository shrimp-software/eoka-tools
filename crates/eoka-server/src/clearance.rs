use std::time::{Duration, Instant};

use eoka::{Browser, Page};
use eoka_protocol::{ChallengeVendor, Clearance, FetchedResponse};

const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);
const AKAMAI_SENSOR: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_millis(500);

// Akamai serves its challenge page with status 200, and writes the URL on its
// denial page with character references.
const AKAMAI_CHALLENGE_PAGE: &str = r#"id="sec-if-cpt-container""#;
const AKAMAI_DENIAL_PAGE: [&str; 2] = ["errors.edgesuite.net", "errors&#46;edgesuite&#46;net"];

static REFRESHING: tokio::sync::Mutex<u64> = tokio::sync::Mutex::const_new(0);

pub fn challenge(response: &FetchedResponse) -> Option<ChallengeVendor> {
    let header = |name: &str| {
        response
            .headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_ascii_lowercase())
    };
    if header("cf-mitigated").as_deref() == Some("challenge") {
        return Some(ChallengeVendor::Cloudflare);
    }
    let body = &response.body;
    if body.contains(AKAMAI_CHALLENGE_PAGE) {
        return Some(ChallengeVendor::Akamai);
    }
    if !matches!(response.status, 403 | 429 | 503) {
        return None;
    }
    let server = header("server").unwrap_or_default();
    if server == "cloudflare" && body.contains("/cdn-cgi/challenge-platform/") {
        return Some(ChallengeVendor::Cloudflare);
    }
    if header("x-datadome").is_some() || body.contains("captcha-delivery.com") {
        return Some(ChallengeVendor::Datadome);
    }
    if server.contains("akamaighost")
        || AKAMAI_DENIAL_PAGE
            .iter()
            .any(|marker| body.contains(marker))
    {
        return Some(ChallengeVendor::Akamai);
    }
    None
}

pub struct Refresh {
    turn: tokio::sync::MutexGuard<'static, u64>,
    raced: bool,
}

impl Refresh {
    pub fn generation() -> Option<u64> {
        REFRESHING.try_lock().map(|count| *count).ok()
    }

    pub async fn begin(seen: Option<u64>) -> Self {
        let turn = REFRESHING.lock().await;
        let raced = seen != Some(*turn);
        Self { turn, raced }
    }

    pub fn raced(&self) -> bool {
        self.raced
    }

    pub async fn clear(
        &mut self,
        browser: &Browser,
        url: &str,
        method: &str,
        vendor: ChallengeVendor,
    ) -> eoka::Result<Clearance> {
        let started = Instant::now();
        *self.turn += 1;
        let target = landing(url, method);
        let page = browser.new_page(&target).await?;
        let cleared = tokio::time::timeout(REFRESH_TIMEOUT, pass(&page, vendor)).await;
        let expires = match &cleared {
            Ok(Ok(())) => expiry(&page, vendor).await,
            _ => None,
        };
        if let Err(error) = browser.close_tab(page.target_id()).await {
            tracing::debug!(%error, "clearance tab did not close");
        }
        match cleared {
            Ok(result) => result?,
            Err(_) => {
                return Err(eoka::Error::timeout(format!(
                    "the challenge did not clear within {}s",
                    REFRESH_TIMEOUT.as_secs()
                )))
            }
        }
        Ok(Clearance {
            vendor,
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            expires,
        })
    }
}

fn landing(url: &str, method: &str) -> String {
    if method.eq_ignore_ascii_case("GET") {
        return url.to_owned();
    }
    url::Url::parse(url).map_or_else(
        |_| url.to_owned(),
        |parsed| format!("{}/", parsed.origin().ascii_serialization()),
    )
}

async fn pass(page: &Page, vendor: ChallengeVendor) -> eoka::Result<()> {
    match vendor {
        ChallengeVendor::Cloudflare => {
            crate::cloudflare::solve_turnstile(page, REFRESH_TIMEOUT).await?;
        }
        ChallengeVendor::Datadome => datadome(page).await?,
        ChallengeVendor::Akamai => akamai(page).await,
    }
    tokio::time::sleep(SETTLE).await;
    Ok(())
}

async fn akamai(page: &Page) {
    let deadline = Instant::now() + AKAMAI_SENSOR;
    while Instant::now() < deadline {
        let validated = page.cookies().await.is_ok_and(|cookies| {
            cookies
                .iter()
                .any(|cookie| cookie.name == "_abck" && cookie.value.contains("~0~"))
        });
        if validated {
            return;
        }
        tokio::time::sleep(SETTLE).await;
    }
}

#[cfg(feature = "datadome")]
async fn datadome(page: &Page) -> eoka::Result<()> {
    use eoka_solvers::datadome::{DataDomeSolver, SolveError, SolveOutcome};
    match DataDomeSolver::new().solve(page).await {
        Ok(SolveOutcome::ChallengeCleared | SolveOutcome::NotPresent) => Ok(()),
        Ok(outcome) => Err(eoka::Error::timeout(format!(
            "DataDome answered {outcome:?}"
        ))),
        Err(SolveError::Browser(error)) => Err(error),
        Err(error) => Err(eoka::Error::timeout(error.to_string())),
    }
}

#[cfg(not(feature = "datadome"))]
async fn datadome(_page: &Page) -> eoka::Result<()> {
    Ok(())
}

async fn expiry(page: &Page, vendor: ChallengeVendor) -> Option<f64> {
    let name = match vendor {
        ChallengeVendor::Cloudflare => "cf_clearance",
        ChallengeVendor::Datadome => "datadome",
        ChallengeVendor::Akamai => "_abck",
    };
    page.cookies()
        .await
        .ok()?
        .into_iter()
        .find(|cookie| cookie.name == name)
        .and_then(|cookie| cookie.expires)
        .filter(|expires| *expires > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn response(status: u16, headers: &[(&str, &str)], body: &str) -> FetchedResponse {
        FetchedResponse {
            url: "https://shop.test/api".into(),
            status,
            status_text: String::new(),
            kind: "basic".into(),
            redirected: false,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect::<BTreeMap<_, _>>(),
            body: body.into(),
            truncated: false,
            bytes_read: body.len(),
            body_omitted: None,
            clearance: None,
        }
    }

    #[test]
    fn vendors_are_recognized_from_their_challenge_responses() {
        let cases = [
            (
                response(403, &[("CF-Mitigated", "challenge")], ""),
                ChallengeVendor::Cloudflare,
            ),
            (
                response(
                    503,
                    &[("server", "cloudflare")],
                    "<script src=/cdn-cgi/challenge-platform/h/b/orchestrate/jsch/v1>",
                ),
                ChallengeVendor::Cloudflare,
            ),
            (
                response(403, &[("x-datadome", "protected")], "{}"),
                ChallengeVendor::Datadome,
            ),
            (
                response(
                    403,
                    &[],
                    r#"{"url":"https://geo.captcha-delivery.com/captcha/?initialCid=x"}"#,
                ),
                ChallengeVendor::Datadome,
            ),
            (
                response(403, &[("server", "AkamaiGHost")], "Access Denied"),
                ChallengeVendor::Akamai,
            ),
            (
                response(
                    403,
                    &[],
                    "<H1>Access Denied</H1>\n<P>https&#58;&#47;&#47;errors&#46;edgesuite&#46;net&#47;18&#46;0a0a0a0a&#46;1700000000&#46;1a2b3c4d</P>",
                ),
                ChallengeVendor::Akamai,
            ),
            (
                response(
                    200,
                    &[("content-type", "text/html")],
                    r#"<!DOCTYPE html><html><body><script src="/a/b?v=1&amp;t=2"></script><div id="sec-if-cpt-container" role="main" style="display: none">"#,
                ),
                ChallengeVendor::Akamai,
            ),
        ];
        for (response, vendor) in cases {
            assert_eq!(challenge(&response), Some(vendor), "{response:?}");
        }
    }

    #[test]
    fn ordinary_errors_and_protected_successes_are_not_challenges() {
        for response in [
            response(200, &[("x-datadome", "protected")], "{}"),
            response(403, &[("server", "cloudflare")], "Forbidden"),
            response(404, &[], "captcha-delivery.com"),
            response(500, &[("server", "AkamaiGHost")], "oops"),
            response(200, &[("server", "AkamaiGHost")], "<title>shop</title>"),
            response(200, &[], "errors&#46;edgesuite&#46;net"),
        ] {
            assert_eq!(challenge(&response), None, "{response:?}");
        }
    }

    #[test]
    fn only_a_get_lands_on_its_own_url() {
        assert_eq!(
            landing("https://shop.test/api/items?q=1", "get"),
            "https://shop.test/api/items?q=1"
        );
        assert_eq!(
            landing("https://shop.test:8443/api/cart", "POST"),
            "https://shop.test:8443/"
        );
    }
}
