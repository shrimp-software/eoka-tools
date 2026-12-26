use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eoka::Page;
use eoka_protocol::{ChallengeVendor, Clearance, FetchedResponse};

use crate::browser_fetch::Tabs;
use crate::sync::lock;

const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);
const AKAMAI_SENSOR: Duration = Duration::from_secs(5);
const PAGE_PASS: Duration = Duration::from_secs(8);
const SETTLE: Duration = Duration::from_millis(500);
const CLEARANCES_AT_ONCE: usize = 8;

const CLOUDFLARE_CHALLENGE_PAGE: &str = "_cf_chl_opt";

const AKAMAI_CHALLENGE_PAGE: &str = r#"id="sec-if-cpt-container""#;
const AKAMAI_INTERSTITIAL: &str = "triggerInterstitialChallenge";
const AKAMAI_CONTENT_PROTECTOR: &str = r#""cpr_chlge":"true""#;
const AKAMAI_PAGE: &str =
    r#"#sec-if-cpt-container, meta[http-equiv="refresh"][content*="bm-verify"]"#;
const DATADOME_PAGE: &str =
    r#"script[src*="captcha-delivery.com"], iframe[src*="captcha-delivery.com"]"#;
const AKAMAI_DENIAL_PAGE: [&str; 2] = ["errors.edgesuite.net", "errors&#46;edgesuite&#46;net"];

type Refreshes = Arc<tokio::sync::Mutex<u64>>;

static SITES: Mutex<BTreeMap<SiteKey, SharedSite>> = Mutex::new(BTreeMap::new());
static CLEARING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(CLEARANCES_AT_ONCE);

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
    if body.contains(AKAMAI_CHALLENGE_PAGE) || body.contains(AKAMAI_INTERSTITIAL) {
        return Some(ChallengeVendor::Akamai);
    }
    if !matches!(response.status, 403 | 429 | 503) {
        return None;
    }
    if body.contains(AKAMAI_CONTENT_PROTECTOR) {
        return Some(ChallengeVendor::Akamai);
    }
    if header("x-datadome").is_some() || body.contains("captcha-delivery.com") {
        return Some(ChallengeVendor::Datadome);
    }
    let server = header("server").unwrap_or_default();
    if server == "cloudflare" && body.contains(CLOUDFLARE_CHALLENGE_PAGE) {
        return Some(ChallengeVendor::Cloudflare);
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

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SiteKey {
    browser: usize,
    context: Option<String>,
    site: Option<String>,
}

struct SharedSite {
    holders: usize,
    refreshes: Refreshes,
}

pub struct Site {
    key: SiteKey,
    refreshes: Refreshes,
}

impl Site {
    pub fn of(tabs: Tabs<'_>, url: &str) -> Self {
        Self::hold(SiteKey {
            browser: std::ptr::from_ref(tabs.browser) as usize,
            context: tabs.context.map(|context| context.id().to_string()),
            site: if tabs.have_their_own_windows() {
                cookie_site(url)
            } else {
                None
            },
        })
    }

    fn hold(key: SiteKey) -> Self {
        let mut sites = lock(&SITES);
        let shared = sites.entry(key.clone()).or_insert_with(|| SharedSite {
            holders: 0,
            refreshes: Refreshes::default(),
        });
        shared.holders += 1;
        Self {
            key,
            refreshes: shared.refreshes.clone(),
        }
    }

    pub fn generation(&self) -> Option<u64> {
        self.refreshes.try_lock().map(|count| *count).ok()
    }

    pub fn same_as(&self, other: &Self) -> bool {
        self.key == other.key
    }

    pub async fn refresh(&self, seen: Option<u64>) -> Refresh<'_> {
        let turn = self.refreshes.lock().await;
        let raced = seen != Some(*turn);
        Refresh { turn, raced }
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        let mut sites = lock(&SITES);
        if let Some(shared) = sites.get_mut(&self.key) {
            shared.holders -= 1;
            if shared.holders == 0 {
                sites.remove(&self.key);
            }
        }
    }
}

fn cookie_site(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if !matches!(url.host(), Some(url::Host::Domain(_))) {
        return Some(host);
    }
    let labels: Vec<&str> = host.rsplitn(3, '.').take(2).collect();
    Some(labels.into_iter().rev().collect::<Vec<_>>().join("."))
}

pub struct Refresh<'a> {
    turn: tokio::sync::MutexGuard<'a, u64>,
    raced: bool,
}

impl Refresh<'_> {
    pub fn raced(&self) -> bool {
        self.raced
    }

    pub async fn clear(
        &mut self,
        tabs: Tabs<'_>,
        url: &str,
        method: &str,
        vendor: ChallengeVendor,
    ) -> Result<Clearance, String> {
        let _clearing = CLEARING
            .acquire()
            .await
            .map_err(|error| error.to_string())?;
        let started = Instant::now();
        *self.turn += 1;
        let opened = match tabs.context {
            Some(context) => context.new_page("about:blank").await,
            None => tabs.browser.new_page("about:blank").await,
        };
        let page = opened.map_err(|error| error.to_string())?;
        let cleared = tokio::time::timeout(REFRESH_TIMEOUT, async {
            let before = site_cookie(&page, url, vendor).await;
            page.goto(landing(url, method))
                .await
                .map_err(|error| error.to_string())?;
            pass(&page, vendor, before.as_deref()).await
        })
        .await;
        let expires = match &cleared {
            Ok(Ok(())) => expiry(&page, vendor).await,
            _ => None,
        };
        if let Err(error) = tabs.browser.close_tab(page.target_id()).await {
            tracing::debug!(%error, "clearance tab did not close");
        }
        match cleared {
            Ok(result) => result?,
            Err(_) => {
                return Err(format!(
                    "the challenge did not clear within {}s",
                    REFRESH_TIMEOUT.as_secs()
                ))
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

async fn pass(page: &Page, vendor: ChallengeVendor, before: Option<&str>) -> Result<(), String> {
    match vendor {
        ChallengeVendor::Cloudflare => cloudflare(page, before).await?,
        ChallengeVendor::Datadome => {
            datadome(page).await?;
            left(page, DATADOME_PAGE).await;
        }
        ChallengeVendor::Akamai => {
            left(page, AKAMAI_PAGE).await;
            akamai(page).await;
        }
    }
    tokio::time::sleep(SETTLE).await;
    Ok(())
}

async fn cloudflare(page: &Page, before: Option<&str>) -> Result<(), String> {
    let deadline = Instant::now() + REFRESH_TIMEOUT;
    while !fresh(page, ChallengeVendor::Cloudflare, before).await {
        let clicked = crate::cloudflare::click_checkbox(page, deadline)
            .await
            .map_err(|error| error.to_string())?;
        if let Some(Err(error)) = clicked {
            tracing::debug!(%error, "Turnstile click failed");
        }
        tokio::time::sleep(SETTLE).await;
    }
    Ok(())
}

async fn left(page: &Page, challenge: &str) {
    let deadline = Instant::now() + PAGE_PASS;
    while Instant::now() < deadline
        && page
            .locator(challenge)
            .count()
            .await
            .map_or(true, |found| found > 0)
    {
        tokio::time::sleep(SETTLE).await;
    }
}

async fn fresh(page: &Page, vendor: ChallengeVendor, before: Option<&str>) -> bool {
    cookie(page, vendor)
        .await
        .is_some_and(|cookie| Some(cookie.value.as_str()) != before)
}

async fn cookie(page: &Page, vendor: ChallengeVendor) -> Option<eoka::SessionCookie> {
    let name = cookie_name(vendor);
    page.cookies()
        .await
        .ok()?
        .into_iter()
        .find(|cookie| cookie.name == name)
}

async fn site_cookie(page: &Page, url: &str, vendor: ChallengeVendor) -> Option<String> {
    let host = url::Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
    let name = cookie_name(vendor);
    page.all_cookies()
        .await
        .ok()?
        .into_iter()
        .find(|cookie| {
            let domain = cookie.domain.trim_start_matches('.').to_ascii_lowercase();
            cookie.name == name && (host == domain || host.ends_with(&format!(".{domain}")))
        })
        .map(|cookie| cookie.value)
}

fn cookie_name(vendor: ChallengeVendor) -> &'static str {
    match vendor {
        ChallengeVendor::Cloudflare => "cf_clearance",
        ChallengeVendor::Datadome => "datadome",
        ChallengeVendor::Akamai => "_abck",
    }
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
async fn datadome(page: &Page) -> Result<(), String> {
    use eoka_solvers::datadome::{DataDomeSolver, SolveOutcome};
    match DataDomeSolver::new().solve(page).await {
        Ok(SolveOutcome::ChallengeCleared | SolveOutcome::NotPresent) => Ok(()),
        Ok(outcome) => Err(format!("DataDome answered {outcome:?}")),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(not(feature = "datadome"))]
async fn datadome(_page: &Page) -> Result<(), String> {
    Ok(())
}

async fn expiry(page: &Page, vendor: ChallengeVendor) -> Option<f64> {
    cookie(page, vendor)
        .await?
        .expires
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
                    "<title>Security Check</title><script>window._cf_chl_opt={cvId:'3'}</script>",
                ),
                ChallengeVendor::Cloudflare,
            ),
            (
                response(
                    403,
                    &[("server", "cloudflare")],
                    "<script src=/cdn-cgi/challenge-platform/scripts/jsd/main.js></script>\
                     <script>var dd={'host':'geo.captcha-delivery.com'}</script>",
                ),
                ChallengeVendor::Datadome,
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
                response(
                    200,
                    &[("content-type", "text/html")],
                    r#"<meta http-equiv="refresh" content="5; URL='/us/?bm-verify=AAQ'" /><script> function triggerInterstitialChallenge() {}</script>"#,
                ),
                ChallengeVendor::Akamai,
            ),
            (
                response(429, &[("content-type", "application/json")], r#"{"cpr_chlge":"true","t":"960755504"}"#),
                ChallengeVendor::Akamai,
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
            response(
                403,
                &[("server", "cloudflare")],
                "<title>Attention Required! | Cloudflare</title><div id=cf-error-details>\
                 <script src=/cdn-cgi/challenge-platform/scripts/jsd/main.js></script>",
            ),
            response(404, &[], "captcha-delivery.com"),
            response(500, &[("server", "AkamaiGHost")], "oops"),
            response(200, &[("server", "AkamaiGHost")], "<title>shop</title>"),
            response(200, &[], "errors&#46;edgesuite&#46;net"),
        ] {
            assert_eq!(challenge(&response), None, "{response:?}");
        }
    }

    fn key(site: &str) -> SiteKey {
        SiteKey {
            browser: 0,
            context: None,
            site: Some(site.into()),
        }
    }

    fn held(site: &str) -> usize {
        lock(&SITES)
            .get(&key(site))
            .map_or(0, |shared| shared.holders)
    }

    #[test]
    fn hosts_that_can_share_a_cookie_share_a_site() {
        let site = |url: &str| cookie_site(url).unwrap();
        for (url, expected) in [
            ("https://shop.test/a?b=1", "shop.test"),
            ("https://WWW.shop.test:8443/", "shop.test"),
            ("https://api.eu.shop.test./", "shop.test"),
            ("https://a.shop.co.uk/", "co.uk"),
            ("http://localhost:3000/", "localhost"),
            ("http://one.localhost/", "one.localhost"),
            ("http://127.0.0.1:3000/", "127.0.0.1"),
            ("http://[::1]:3000/", "[::1]"),
        ] {
            assert_eq!(site(url), expected, "{url}");
        }
        assert_eq!(cookie_site("not a url"), None);
    }

    #[tokio::test]
    async fn one_site_takes_turns_while_other_sites_and_contexts_go_ahead() {
        let first = Site::hold(key("turns.test"));
        let second = Site::hold(key("turns.test"));
        let other_site = Site::hold(key("other.test"));
        let other_context = Site::hold(SiteKey {
            context: Some("incognito".into()),
            ..key("turns.test")
        });
        let seen = second.generation();
        let mut turn = first.refresh(first.generation()).await;
        assert!(!turn.raced());
        *turn.turn += 1;
        assert_eq!(second.generation(), None);
        assert!(!other_site.refresh(Some(0)).await.raced());
        assert!(!other_context.refresh(Some(0)).await.raced());
        let mut waiting = Box::pin(second.refresh(seen));
        assert!(futures_util::poll!(&mut waiting).is_pending());
        drop(turn);
        assert!(waiting.await.raced());
    }

    #[tokio::test]
    async fn a_site_is_forgotten_with_its_last_caller_even_when_cancelled() {
        let site = "forgotten.test";
        let first = Site::hold(key(site));
        let turn = first.refresh(first.generation()).await;
        let queued = tokio::spawn(async move {
            let second = Site::hold(key(site));
            let raced = second.refresh(None).await.raced();
            raced
        });
        while held(site) < 2 {
            tokio::task::yield_now().await;
        }
        queued.abort();
        assert!(queued.await.unwrap_err().is_cancelled());
        assert_eq!(held(site), 1);
        drop(turn);
        assert_eq!(first.generation(), Some(0));
        drop(first);
        assert_eq!(held(site), 0);
        assert!(!lock(&SITES).contains_key(&key(site)));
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
