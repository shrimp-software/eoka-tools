use anyhow::{anyhow, bail, Context, Result};
use eoka::{Browser, Frame, Page};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const PAGE_JS: &str = include_str!("page.js");
const TURBO_FRAME: &str = "#turbo-checkout-iframe";
const CONFIRM_WINDOW: Duration = Duration::from_mins(10);
const SIGN_IN_WINDOW: Duration = Duration::from_mins(5);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    signed_in: bool,
    #[serde(flatten)]
    view: View,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum View {
    Captcha,
    Signin,
    Placed {
        order: Option<String>,
        text: String,
    },
    Checkout {
        button: String,
        total: Option<String>,
        text: String,
    },
    Turbo,
    Results {
        items: Vec<SearchResult>,
    },
    #[serde(rename_all = "camelCase")]
    Product {
        title: Option<String>,
        price: Option<String>,
        availability: Option<String>,
        buy_now: bool,
    },
    Orders {
        orders: Vec<OrderSummary>,
    },
    Other {
        title: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub asin: String,
    pub title: Option<String>,
    pub price: Option<String>,
    pub rating: Option<String>,
    pub prime: bool,
    pub sponsored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderSummary {
    pub id: Option<String>,
    pub placed: Option<String>,
    pub total: Option<String>,
    pub status: Option<String>,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreparedOrder {
    pub asin: String,
    pub title: Option<String>,
    pub price: Option<String>,
    pub total: String,
    pub checkout: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlacedOrder {
    pub order: Option<String>,
    pub confirmation: String,
}

struct Pending {
    asin: String,
    total: String,
    at: Instant,
}

#[derive(Default)]
struct State {
    browser: Option<Browser>,
    page: Option<Page>,
    pending: Option<Pending>,
}

pub struct Amazon {
    base: String,
    profile: PathBuf,
    headless: bool,
    state: Mutex<State>,
}

const NOT_SIGNED_IN: &str =
    "Not signed in to Amazon. Call amazon_sign_in and ask the user to sign in in the window it opens.";
const CAPTCHA: &str =
    "Amazon showed a captcha. Call amazon_sign_in and ask the user to solve it in the window it opens.";

impl Amazon {
    pub fn new(base: impl Into<String>, profile: PathBuf, headless: bool) -> Self {
        Self {
            base: base.into().trim_end_matches('/').to_owned(),
            profile,
            headless,
            state: Mutex::default(),
        }
    }

    pub fn profile(&self) -> &std::path::Path {
        &self.profile
    }

    pub async fn search(&self, query: &str) -> Result<Vec<SearchResult>> {
        let mut state = self.state.lock().await;
        let url = url::Url::parse_with_params(&format!("{}/s", self.base), [("k", query)])?;
        if let Some(View::Results { items }) = self.fetched(&state, url.as_str()).await {
            return Ok(items);
        }
        let page = self.open(&mut state, url.as_str()).await?;
        match read(&page).await?.view {
            View::Results { items } => Ok(items),
            View::Captcha => bail!(CAPTCHA),
            view => bail!("Amazon showed no search results ({})", describe(&view)),
        }
    }

    pub async fn prepare_order(&self, asin: &str) -> Result<PreparedOrder> {
        let asin = checked_asin(asin)?;
        let mut state = self.state.lock().await;
        state.pending = None;
        let page = self
            .open(&mut state, &format!("{}/dp/{asin}", self.base))
            .await?;
        let product = read(&page).await?;
        let (title, price) = match product.view {
            View::Captcha => bail!(CAPTCHA),
            View::Product { .. } if !product.signed_in => bail!(NOT_SIGNED_IN),
            View::Product { buy_now: false, availability, .. } => bail!(
                "This item has no Buy Now button ({}). It may need an option such as size picked, or be unavailable.",
                availability.unwrap_or_else(|| "no availability shown".to_owned())
            ),
            View::Product { title, price, .. } => (title, price),
            view => bail!("{asin} did not open a product page ({})", describe(&view)),
        };
        page.click("#buy-now-button").await?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            match read(&page).await?.view {
                View::Checkout { total: Some(total), text, .. } => {
                    state.pending = Some(Pending { asin: asin.to_owned(), total: total.clone(), at: Instant::now() });
                    return Ok(PreparedOrder { asin: asin.to_owned(), title, price, total, checkout: text });
                }
                View::Checkout { text, .. } => bail!(
                    "Reached checkout but could not read the order total, so this order cannot be placed safely. Checkout page: {text}"
                ),
                View::Signin => bail!(NOT_SIGNED_IN),
                View::Captcha => bail!(CAPTCHA),
                View::Placed { .. } => bail!("Amazon placed the order straight from Buy Now. Check amazon_orders."),
                view if Instant::now() > deadline => {
                    bail!("Buy Now did not reach checkout within 30s ({})", describe(&view))
                }
                _ => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
    }

    pub async fn place_order(&self, asin: &str, total: &str) -> Result<PlacedOrder> {
        let mut state = self.state.lock().await;
        let pending = state
            .pending
            .take()
            .ok_or_else(|| anyhow!("No order is prepared. Call amazon_prepare_order first."))?;
        if pending.asin != asin.trim() || pending.total != total.trim() {
            state.pending = Some(pending);
            bail!("This does not match the prepared order. Nothing was ordered. Pass the asin and total exactly as amazon_prepare_order returned them, once the user has confirmed that total.");
        }
        if pending.at.elapsed() > CONFIRM_WINDOW {
            bail!("The prepared order is over 10 minutes old. Call amazon_prepare_order again and reconfirm with the user.");
        }
        let page = state.page.clone().ok_or_else(|| {
            anyhow!("The checkout page is gone. Call amazon_prepare_order again.")
        })?;
        let button = match read(&page).await?.view {
            View::Checkout { button, total: Some(now), .. } if now == pending.total => button,
            View::Checkout { total, .. } => bail!(
                "The checkout total changed from {} to {}. Nothing was ordered. Call amazon_prepare_order again and reconfirm with the user.",
                pending.total,
                total.unwrap_or_else(|| "an unreadable amount".to_owned())
            ),
            view => bail!("The checkout page is gone ({}). Nothing was ordered.", describe(&view)),
        };
        page.click(&button).await?;
        let deadline = Instant::now() + Duration::from_mins(1);
        loop {
            match read(&page).await?.view {
                View::Placed { order, text } => return Ok(PlacedOrder { order, confirmation: text }),
                view if Instant::now() > deadline => bail!(
                    "Clicked Place your order but saw no confirmation within 60s ({}). Do not retry: check amazon_orders first.",
                    describe(&view)
                ),
                _ => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
    }

    pub async fn orders(&self) -> Result<Vec<OrderSummary>> {
        let mut state = self.state.lock().await;
        let url = format!("{}/gp/css/order-history", self.base);
        if let Some(View::Orders { orders }) = self.fetched(&state, &url).await {
            return Ok(orders);
        }
        let page = self.open(&mut state, &url).await?;
        match read(&page).await?.view {
            View::Orders { orders } => Ok(orders),
            View::Signin => bail!(NOT_SIGNED_IN),
            View::Captcha => bail!(CAPTCHA),
            view => bail!(
                "Amazon did not show the order history ({})",
                describe(&view)
            ),
        }
    }

    pub async fn sign_in(&self) -> Result<String> {
        let mut state = self.state.lock().await;
        self.close_locked(&mut state).await;
        let browser = self.launch(false).await?;
        let page = browser
            .new_page(&format!("{}/gp/css/order-history", self.base))
            .await?;
        let deadline = Instant::now() + SIGN_IN_WINDOW;
        let outcome = loop {
            let done = matches!(
                read(&page).await,
                Ok(Read { signed_in: true, view }) if !matches!(view, View::Signin | View::Captcha)
            );
            if done {
                break Ok(format!(
                    "Signed in. The session is saved in {}.",
                    self.profile.display()
                ));
            }
            if Instant::now() > deadline {
                break Err(anyhow!(
                    "The user did not finish signing in within 5 minutes."
                ));
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        browser.close().await?;
        outcome
    }

    pub async fn close(&self) {
        let mut state = self.state.lock().await;
        self.close_locked(&mut state).await;
    }

    async fn close_locked(&self, state: &mut State) {
        state.page = None;
        state.pending = None;
        if let Some(browser) = state.browser.take() {
            let _ = browser.close().await;
        }
    }

    async fn launch(&self, headless: bool) -> Result<Browser> {
        std::fs::create_dir_all(&self.profile)
            .with_context(|| format!("creating {}", self.profile.display()))?;
        let profile = self.profile.to_string_lossy().into_owned();
        Ok(Browser::launch_with(|config| {
            config.headless = headless;
            config.user_data_dir = Some(profile);
        })
        .await?)
    }

    async fn fetched(&self, state: &State, url: &str) -> Option<View> {
        let page = state.page.as_ref()?;
        if !page.url().await.ok()?.starts_with(&self.base) {
            return None;
        }
        let script = format!(
            "async (url) => {{ const response = await fetch(url, {{ credentials: 'include' }}); \
             return response.status === 200 ? ({PAGE_JS})(await response.text(), response.url) : null; }}"
        );
        let read: Option<Read> = page
            .eval_fn(&script, &[Value::String(url.to_owned())])
            .await
            .ok()?;
        Some(read?.view)
    }

    async fn open(&self, state: &mut State, url: &str) -> Result<Page> {
        if let Some(page) = &state.page {
            if page.goto(url).await.is_ok() {
                return Ok(page.clone());
            }
            self.close_locked(state).await;
        }
        let browser = self.launch(self.headless).await?;
        let page = browser.new_page(url).await?;
        state.browser = Some(browser);
        state.page = Some(page.clone());
        Ok(page)
    }
}

async fn read(page: &Page) -> Result<Read> {
    let top: Read = page.eval_fn(PAGE_JS, &[Value::Null, Value::Null]).await?;
    if !matches!(top.view, View::Turbo) {
        return Ok(top);
    }
    let inner: Read = page
        .eval_fn(PAGE_JS, &[Value::Null, Value::Null])
        .frame(Frame::Selector(TURBO_FRAME.into()))
        .await?;
    Ok(Read {
        signed_in: top.signed_in,
        view: inner.view,
    })
}

fn describe(view: &View) -> String {
    match view {
        View::Captcha => "a captcha".to_owned(),
        View::Signin => "the sign-in page".to_owned(),
        View::Placed { .. } => "an order confirmation".to_owned(),
        View::Checkout { .. } | View::Turbo => "checkout".to_owned(),
        View::Results { .. } => "search results".to_owned(),
        View::Product { .. } => "a product page".to_owned(),
        View::Orders { .. } => "the order history".to_owned(),
        View::Other { title } => format!("a page titled {title:?}"),
    }
}

fn checked_asin(asin: &str) -> Result<&str> {
    let asin = asin.trim();
    if asin.len() == 10
        && asin
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    {
        Ok(asin)
    } else {
        bail!("{asin:?} is not an ASIN: use the 10-character asin from amazon_search")
    }
}
