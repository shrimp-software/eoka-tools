use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use eoka_protocol::{InterceptLogRecord, InterceptRuleSummary};
use serde_json::{json, Value};

use super::network::url_matches;

#[derive(Clone)]
pub struct InterceptRule {
    pub id: usize,
    pub url_pattern: String,
    pub capture_path: Option<PathBuf>,
    pub respond_path: Option<PathBuf>,
    pub respond_status: u16,
}

impl InterceptRule {
    pub fn matches_url(&self, url: &str) -> bool {
        url_matches(&self.url_pattern, url)
    }
}

#[derive(Clone)]
pub struct InterceptLogEntry {
    pub rule_id: usize,
    pub url: String,
    pub method: String,
    pub has_body: bool,
    pub action: String,
    pub session_id: Option<String>,
    pub network_id: Option<String>,
    pub network_entry_id: Option<u64>,
}

const MAX_LOG_ENTRIES: usize = 1000;

#[derive(Default)]
struct InterceptLog {
    entries: VecDeque<InterceptLogEntry>,
    evicted: usize,
}

impl InterceptLog {
    fn push(&mut self, entry: InterceptLogEntry) {
        if self.entries.len() == MAX_LOG_ENTRIES {
            self.entries.pop_front();
            self.evicted += 1;
        }
        self.entries.push_back(entry);
    }

    fn clear(&mut self) {
        self.evicted += self.entries.len();
        self.entries.clear();
    }

    fn get_mut(&mut self, position: usize) -> Option<&mut InterceptLogEntry> {
        self.entries.get_mut(position.checked_sub(self.evicted)?)
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Default)]
pub(super) struct SharedIntercept {
    rules: Arc<RwLock<Vec<InterceptRule>>>,
    log: Arc<Mutex<InterceptLog>>,
}

impl SharedIntercept {
    fn rules(&self) -> RwLockReadGuard<'_, Vec<InterceptRule>> {
        self.rules.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn rules_mut(&self) -> RwLockWriteGuard<'_, Vec<InterceptRule>> {
        self.rules.write().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn matching_rule(&self, url: &str) -> Option<InterceptRule> {
        self.rules()
            .iter()
            .find(|rule| rule.matches_url(url))
            .cloned()
    }

    pub(super) fn record(&self, entry: InterceptLogEntry) {
        locked(&self.log).push(entry);
    }
}

pub struct InterceptState {
    shared: SharedIntercept,
    next_id: usize,
    pub enabled: bool,
}

impl InterceptState {
    pub fn new() -> Self {
        Self {
            shared: SharedIntercept::default(),
            next_id: 1,
            enabled: false,
        }
    }

    pub(super) fn shared(&self) -> SharedIntercept {
        self.shared.clone()
    }

    pub fn add_rule(
        &mut self,
        url_pattern: String,
        capture_path: Option<PathBuf>,
        respond_path: Option<PathBuf>,
        respond_status: u16,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.shared.rules_mut().push(InterceptRule {
            id,
            url_pattern,
            capture_path,
            respond_path,
            respond_status,
        });
        id
    }

    pub fn remove_rule(&mut self, id: usize) -> bool {
        let mut rules = self.shared.rules_mut();
        let len = rules.len();
        rules.retain(|r| r.id != id);
        rules.len() < len
    }

    pub fn remove_all(&mut self) {
        self.shared.rules_mut().clear();
    }

    pub fn is_empty(&self) -> bool {
        self.shared.rules().is_empty()
    }

    pub fn fetch_patterns_json(&self) -> Value {
        Value::Array(
            self.shared
                .rules()
                .iter()
                .map(|r| {
                    json!({
                        "urlPattern": r.url_pattern,
                        "requestStage": "Request",
                    })
                })
                .collect(),
        )
    }

    pub fn clear_log(&mut self) {
        locked(&self.shared.log).clear();
    }

    pub async fn resolve_network_links<F, Fut>(&mut self, mut resolve: F)
    where
        F: FnMut(Option<&str>, Option<&str>, &str, &str) -> Fut,
        Fut: std::future::Future<Output = Option<u64>>,
    {
        let unresolved: Vec<(usize, InterceptLogEntry)> = {
            let log = locked(&self.shared.log);
            log.entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.network_entry_id.is_none())
                .map(|(index, entry)| (log.evicted + index, entry.clone()))
                .collect()
        };
        for (position, entry) in unresolved {
            let Some(network_entry_id) = resolve(
                entry.session_id.as_deref(),
                entry.network_id.as_deref(),
                &entry.url,
                &entry.method,
            )
            .await
            else {
                continue;
            };
            if let Some(entry) = locked(&self.shared.log).get_mut(position) {
                entry.network_entry_id = Some(network_entry_id);
            }
        }
    }

    pub fn list(&self) -> Vec<InterceptRuleSummary> {
        self.shared
            .rules()
            .iter()
            .map(|r| InterceptRuleSummary {
                id: r.id,
                pattern: r.url_pattern.clone(),
                capture: r
                    .capture_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                respond: r
                    .respond_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                status: r.respond_status,
            })
            .collect()
    }

    pub fn log(&self) -> Vec<InterceptLogRecord> {
        locked(&self.shared.log)
            .entries
            .iter()
            .map(|e| InterceptLogRecord {
                rule_id: e.rule_id,
                url: e.url.clone(),
                method: e.method.clone(),
                has_body: e.has_body,
                action: e.action.clone(),
                session_id: e.session_id.clone(),
                network_id: e.network_id.clone(),
                network_entry_id: e.network_entry_id,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rule_id: usize) -> InterceptLogEntry {
        InterceptLogEntry {
            rule_id,
            url: format!("https://fixture.invalid/{rule_id}"),
            method: "GET".into(),
            has_body: false,
            action: "continue".into(),
            session_id: Some("session".into()),
            network_id: Some(format!("network-{rule_id}")),
            network_entry_id: None,
        }
    }

    #[test]
    fn the_shared_log_retains_only_the_latest_entries() {
        let mut state = InterceptState::new();
        let worker = state.shared();
        for id in 0..MAX_LOG_ENTRIES * 3 {
            worker.record(entry(id));
        }
        let logs = state.log();
        assert_eq!(logs.len(), MAX_LOG_ENTRIES);
        assert_eq!(logs[0].rule_id, MAX_LOG_ENTRIES * 2);
        assert_eq!(logs[MAX_LOG_ENTRIES - 1].rule_id, MAX_LOG_ENTRIES * 3 - 1);
        state.clear_log();
        assert!(state.log().is_empty());
    }

    #[test]
    fn rule_changes_reach_the_worker_without_a_restart() {
        let mut state = InterceptState::new();
        let worker = state.shared();
        assert!(worker
            .matching_rule("https://fixture.invalid/api/x")
            .is_none());
        let id = state.add_rule("*/api/x".into(), None, None, 200);
        assert_eq!(
            worker
                .matching_rule("https://fixture.invalid/api/x")
                .map(|rule| rule.id),
            Some(id)
        );
        assert!(state.remove_rule(id));
        assert!(worker
            .matching_rule("https://fixture.invalid/api/x")
            .is_none());
    }

    #[tokio::test]
    async fn links_resolved_while_the_worker_appends_land_on_their_own_entries() {
        let mut state = InterceptState::new();
        let worker = state.shared();
        for id in 0..MAX_LOG_ENTRIES {
            worker.record(entry(id));
        }
        state
            .resolve_network_links(|_, network, _, _| {
                worker.record(entry(MAX_LOG_ENTRIES + 1));
                let resolved = network
                    .and_then(|network| network.strip_prefix("network-"))
                    .and_then(|id| id.parse().ok());
                std::future::ready(resolved)
            })
            .await;
        for record in state.log() {
            if record.rule_id < MAX_LOG_ENTRIES {
                assert_eq!(record.network_entry_id, Some(record.rule_id as u64));
            } else {
                assert_eq!(record.network_entry_id, None);
            }
        }
    }

    #[tokio::test]
    async fn retained_logs_can_still_resolve_network_links() {
        let mut state = InterceptState::new();
        state.shared().record(InterceptLogEntry {
            rule_id: 1,
            url: "https://fixture.invalid/".into(),
            method: "GET".into(),
            has_body: false,
            action: "continue".into(),
            session_id: Some("session".into()),
            network_id: Some("network".into()),
            network_entry_id: None,
        });
        state
            .resolve_network_links(|session, network, url, method| {
                assert_eq!(session, Some("session"));
                assert_eq!(network, Some("network"));
                assert_eq!(url, "https://fixture.invalid/");
                assert_eq!(method, "GET");
                std::future::ready(Some(42))
            })
            .await;
        assert_eq!(state.log()[0].network_entry_id, Some(42));
        state
            .resolve_network_links(|_, _, _, _| async {
                panic!("already resolved entries must not be queried again");
            })
            .await;
    }

    #[test]
    fn glob_matching() {
        assert!(url_matches(
            "*/api/data*",
            "https://example.com/api/data?foo=1"
        ));
        assert!(url_matches(
            "*/biometrics/*",
            "https://api.facetec.com/biometrics/process-request"
        ));
        assert!(!url_matches("*/api/data*", "https://example.com/other"));
        assert!(url_matches("example.com", "https://example.com/foo"));
    }

    #[test]
    fn fetch_patterns_include_rule_patterns() {
        let mut state = InterceptState::new();
        state.add_rule("*/api/*".into(), None, None, 200);

        assert_eq!(
            state.fetch_patterns_json(),
            json!([{ "urlPattern": "*/api/*", "requestStage": "Request" }])
        );
    }

    #[test]
    fn fetch_patterns_are_empty_when_no_rules_exist() {
        let state = InterceptState::new();

        assert!(state.is_empty());
        assert_eq!(state.fetch_patterns_json(), json!([]));
    }

    #[test]
    fn fetch_patterns_include_all_active_rules() {
        let mut state = InterceptState::new();
        state.add_rule("*/api/*".into(), None, None, 200);
        state.add_rule("*/graphql".into(), None, None, 200);

        assert_eq!(
            state.fetch_patterns_json(),
            json!([
                { "urlPattern": "*/api/*", "requestStage": "Request" },
                { "urlPattern": "*/graphql", "requestStage": "Request" },
            ])
        );
    }
}
