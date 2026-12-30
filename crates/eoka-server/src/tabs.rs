use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eoka::Page;

use crate::cloudflare::CloudflareWatcher;
use crate::sync::lock;

pub struct Tab {
    network_changes: AtomicU64,
    pub page: Page,
    console_injected: AtomicBool,
    extra_headers: Mutex<HashMap<String, String>>,
    witnessed: tokio::sync::OnceCell<()>,
}

struct NetworkChange<'a>(&'a AtomicU64);

impl<'a> NetworkChange<'a> {
    fn begin(changes: &'a AtomicU64) -> Self {
        changes.fetch_add(1, Ordering::AcqRel);
        Self(changes)
    }
}

impl Drop for NetworkChange<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

impl Tab {
    fn new(page: Page) -> Self {
        Self {
            network_changes: AtomicU64::new(0),
            page,
            console_injected: AtomicBool::new(false),
            extra_headers: Mutex::new(HashMap::new()),
            witnessed: tokio::sync::OnceCell::new(),
        }
    }

    pub async fn witness_documents(&self) {
        let _ = self
            .witnessed
            .get_or_try_init(|| crate::settle::witness(&self.page))
            .await;
    }

    pub fn extra_headers(&self) -> HashMap<String, String> {
        lock(&self.extra_headers).clone()
    }

    pub async fn set_extra_headers(&self, headers: HashMap<String, String>) -> eoka::Result<()> {
        self.apply_headers(headers.clone()).await?;
        *lock(&self.extra_headers) = headers;
        Ok(())
    }

    pub async fn apply_headers(&self, headers: HashMap<String, String>) -> eoka::Result<()> {
        let _change = NetworkChange::begin(&self.network_changes);
        self.page.set_extra_headers(headers).await
    }

    pub fn network_changes(&self) -> u64 {
        self.network_changes.load(Ordering::Acquire)
    }

    pub fn console_injected(&self) -> bool {
        self.console_injected.load(Ordering::Acquire)
    }

    pub fn mark_console_injected(&self) {
        self.console_injected.store(true, Ordering::Release);
    }
}

#[derive(Clone, Default)]
pub struct Tabs {
    registry: Arc<Mutex<Registry>>,
}

#[derive(Default)]
struct Registry {
    tabs: HashMap<String, Arc<Tab>>,
    cloudflare: Option<CloudflareWatcher>,
}

impl Registry {
    fn publish(&self) {
        if let Some(watcher) = &self.cloudflare {
            watcher.set_pages(self.tabs.iter().map(|(id, tab)| (id, &tab.page)));
        }
    }
}

impl Tabs {
    pub fn insert(&self, id: impl Into<String>, page: Page) -> Arc<Tab> {
        crate::engine::blockers::watch(&page);
        let tab = Arc::new(Tab::new(page));
        let mut registry = lock(&self.registry);
        registry.tabs.insert(id.into(), tab.clone());
        registry.publish();
        tab
    }

    pub fn insert_missing(&self, id: impl Into<String>, page: Page) -> Arc<Tab> {
        crate::engine::blockers::watch(&page);
        let mut registry = lock(&self.registry);
        let tab = registry
            .tabs
            .entry(id.into())
            .or_insert_with(|| Arc::new(Tab::new(page)))
            .clone();
        registry.publish();
        tab
    }

    pub fn get(&self, id: &str) -> Option<Arc<Tab>> {
        lock(&self.registry).tabs.get(id).cloned()
    }

    pub fn page(&self, id: &str) -> Option<Page> {
        self.get(id).map(|tab| tab.page.clone())
    }

    pub fn contains(&self, id: &str) -> bool {
        lock(&self.registry).tabs.contains_key(id)
    }

    pub fn len(&self) -> usize {
        lock(&self.registry).tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn next_id(&self) -> Option<String> {
        let tabs = self.entries();
        tabs.iter()
            .find(|(_, page)| {
                !crate::engine::blockers::closed(page)
                    && crate::engine::blockers::current(page).is_none()
            })
            .or(tabs.first())
            .map(|(id, _)| id.clone())
    }

    pub fn entries(&self) -> Vec<(String, Page)> {
        lock(&self.registry)
            .tabs
            .iter()
            .map(|(id, tab)| (id.clone(), tab.page.clone()))
            .collect()
    }

    pub fn pages(&self) -> Vec<Page> {
        lock(&self.registry)
            .tabs
            .values()
            .map(|tab| tab.page.clone())
            .collect()
    }

    pub fn all(&self) -> Vec<Arc<Tab>> {
        lock(&self.registry).tabs.values().cloned().collect()
    }

    pub fn remove(&self, id: &str) -> Option<Arc<Tab>> {
        let mut registry = lock(&self.registry);
        let tab = registry.tabs.remove(id);
        registry.publish();
        tab
    }

    pub fn clear(&self) {
        let mut registry = lock(&self.registry);
        registry.tabs.clear();
        registry.publish();
    }

    pub fn watch_cloudflare(&self, interval: Duration, timeout: Duration) {
        let mut registry = lock(&self.registry);
        registry.cloudflare = Some(CloudflareWatcher::start(interval, timeout));
        registry.publish();
    }

    pub fn watches_cloudflare(&self) -> bool {
        lock(&self.registry).cloudflare.is_some()
    }

    pub fn take_cloudflare(&self) -> Option<CloudflareWatcher> {
        lock(&self.registry).cloudflare.take()
    }
}
