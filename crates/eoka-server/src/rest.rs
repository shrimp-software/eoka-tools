use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka::cdp::Transport;
use eoka::Page;
use futures_util::future::join_all;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{sleep, sleep_until, timeout, Instant};

use crate::page_context::evaluate_in_world;
use crate::sync::lock;

const REST_AFTER: Duration = Duration::from_mins(10);
const SAMPLED_FOR: Duration = Duration::from_secs(5);
const BUSY_SHARE_OF_A_CORE: f64 = 0.01;
const ANSWER_LIMIT: Duration = Duration::from_secs(2);
const WORLD: &str = "eoka-rest";
const ANIMATES_IN_VIEW: &str = include_str!("js/animates_in_view.js");

pub fn suits(headless: bool, chrome_args: &[String]) -> bool {
    headless
        && !chrome_args
            .iter()
            .any(|arg| arg.starts_with("--remote-debugging-"))
}

#[derive(Clone)]
pub struct Rest {
    shared: Arc<Shared>,
}

struct Shared {
    after: Duration,
    clock: Mutex<Clock>,
    went_idle: Notify,
    parked: tokio::sync::Mutex<Parked>,
}

#[derive(Default)]
struct Clock {
    running: usize,
    due: Option<Instant>,
}

#[derive(Default)]
struct Parked {
    parking: Option<JoinHandle<()>>,
    windows: Windows,
}

type Windows = Arc<Mutex<Vec<Window>>>;

#[derive(Clone)]
struct Window {
    transport: Arc<Transport>,
    id: i64,
}

pub struct Awake {
    shared: Arc<Shared>,
}

impl Drop for Awake {
    fn drop(&mut self) {
        let mut clock = lock(&self.shared.clock);
        clock.running -= 1;
        if clock.running == 0 {
            clock.due = Some(Instant::now() + self.shared.after);
            self.shared.went_idle.notify_one();
        }
    }
}

impl Default for Rest {
    fn default() -> Self {
        Self::after(REST_AFTER)
    }
}

impl Rest {
    pub fn after(after: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                after,
                clock: Mutex::default(),
                went_idle: Notify::new(),
                parked: tokio::sync::Mutex::default(),
            }),
        }
    }

    pub async fn wake(&self) -> Awake {
        let awake = {
            let mut clock = lock(&self.shared.clock);
            clock.running += 1;
            clock.due = None;
            Awake {
                shared: self.shared.clone(),
            }
        };
        let mut parked = self.shared.parked.lock().await;
        if let Some(parking) = &mut parked.parking {
            parking.abort();
            let _ = parking.await;
            parked.parking = None;
        }
        let windows = lock(&parked.windows).clone();
        if !windows.is_empty() {
            join_all(windows.iter().map(|window| window.become_state("normal"))).await;
            lock(&parked.windows).clear();
        }
        awake
    }

    pub async fn due(&self) {
        loop {
            let due = {
                let mut clock = lock(&self.shared.clock);
                let now = Instant::now();
                if clock.due.is_some_and(|due| due <= now) {
                    clock.due = Some(now + self.shared.after);
                    return;
                }
                clock.due
            };
            match due {
                Some(due) => sleep_until(due).await,
                None => self.shared.went_idle.notified().await,
            }
        }
    }

    pub async fn park(&self, pages: Vec<Page>) {
        if pages.is_empty() {
            return;
        }
        let mut parked = self.shared.parked.lock().await;
        let still_parking = parked
            .parking
            .as_ref()
            .is_some_and(|parking| !parking.is_finished());
        if still_parking || lock(&self.shared.clock).running > 0 {
            return;
        }
        parked.parking = Some(tokio::spawn(minimize_drawing(
            pages,
            parked.windows.clone(),
        )));
    }

    pub async fn park_when_due<F>(self, pages: impl Fn() -> Option<F>)
    where
        F: Future<Output = Vec<Page>>,
    {
        loop {
            self.due().await;
            let Some(pages) = pages() else { return };
            self.park(pages.await).await;
        }
    }
}

impl Window {
    async fn holding(page: &Page) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Found {
            window_id: i64,
            bounds: Bounds,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Bounds {
            window_state: String,
        }
        let found: Found = answered(page, "Browser.getWindowForTarget").await?;
        (found.bounds.window_state == "normal").then(|| Self {
            transport: page.session().transport().clone(),
            id: found.window_id,
        })
    }

    async fn become_state(&self, state: &str) {
        let bounds = json!({ "windowId": self.id, "bounds": { "windowState": state } });
        let sent = self
            .transport
            .send::<_, Value>("Browser.setWindowBounds", &bounds);
        match timeout(ANSWER_LIMIT, sent).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => tracing::debug!(%error, state, "Window kept its state"),
            Err(_) => tracing::debug!(state, "Chrome has not confirmed the window state"),
        }
    }
}

async fn answered<T: serde::de::DeserializeOwned>(page: &Page, method: &str) -> Option<T> {
    timeout(ANSWER_LIMIT, page.session().send(method, &json!({})))
        .await
        .ok()?
        .ok()
}

async fn main_thread_seconds(page: &Page) -> Option<f64> {
    #[derive(Deserialize)]
    struct Metrics {
        metrics: Vec<Metric>,
    }
    #[derive(Deserialize)]
    struct Metric {
        name: String,
        value: f64,
    }
    answered::<Metrics>(page, "Performance.getMetrics")
        .await?
        .metrics
        .into_iter()
        .find(|metric| metric.name == "ThreadTime")
        .map(|metric| metric.value)
}

async fn animates_in_view(page: &Page) -> bool {
    let frame = page.target_id().as_str();
    let asked = evaluate_in_world(page.session(), frame, WORLD, ANIMATES_IN_VIEW);
    matches!(
        timeout(ANSWER_LIMIT, asked).await,
        Ok(Ok(Value::Bool(true)))
    )
}

async fn draws_on(page: &Page) -> Option<bool> {
    let animated = animates_in_view(page).await;
    let before = main_thread_seconds(page).await?;
    let started = Instant::now();
    sleep(SAMPLED_FOR).await;
    let worked = main_thread_seconds(page).await? - before;
    let busy = worked >= BUSY_SHARE_OF_A_CORE * started.elapsed().as_secs_f64();
    Some(busy || (animated && animates_in_view(page).await))
}

async fn keeps_drawing(page: &Page) -> bool {
    if answered::<Value>(page, "Performance.enable")
        .await
        .is_none()
    {
        return false;
    }
    let draws = draws_on(page).await;
    answered::<Value>(page, "Performance.disable").await;
    draws.unwrap_or(false)
}

async fn minimize(page: &Page, windows: &Windows) {
    if let Some(window) = Window::holding(page).await {
        lock(windows).push(window.clone());
        window.become_state("minimized").await;
    }
}

async fn minimize_drawing(pages: Vec<Page>, windows: Windows) {
    let settle = |page: Page| {
        let windows = windows.clone();
        async move {
            if keeps_drawing(&page).await {
                minimize(&page, &windows).await;
            }
        }
    };
    join_all(pages.into_iter().map(settle)).await;
}

#[cfg(test)]
mod tests;
