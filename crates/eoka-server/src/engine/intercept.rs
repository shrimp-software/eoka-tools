use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use eoka_protocol::{InterceptLogRecord, InterceptRuleSummary};
use serde_json::{json, Value};

use super::network::url_matches;
use crate::sync::lock;

#[derive(Clone)]
pub struct InterceptRule {
    pub id: usize,
    pub url_pattern: String,
    pub capture_path: Option<PathBuf>,
    pub respond_path: Option<PathBuf>,
    pub respond_status: u16,
}

const MAX_LOG_ENTRIES: usize = 1000;

#[derive(Default)]
struct InterceptLog {
    entries: VecDeque<InterceptLogRecord>,
    evicted: usize,
}

impl InterceptLog {
    fn push(&mut self, entry: InterceptLogRecord) {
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

    fn get_mut(&mut self, position: usize) -> Option<&mut InterceptLogRecord> {
        self.entries.get_mut(position.checked_sub(self.evicted)?)
    }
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
            .find(|rule| url_matches(&rule.url_pattern, url))
            .cloned()
    }

    pub(super) fn record(&self, entry: InterceptLogRecord) {
        lock(&self.log).push(entry);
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

    pub fn fetch_patterns(&self) -> Vec<Value> {
        self.shared
            .rules()
            .iter()
            .map(|r| {
                json!({
                    "urlPattern": r.url_pattern,
                    "requestStage": "Request",
                })
            })
            .collect()
    }

    pub fn clear_log(&mut self) {
        lock(&self.shared.log).clear();
    }

    pub async fn resolve_network_links<F, Fut>(&mut self, mut resolve: F)
    where
        F: FnMut(Option<&str>, Option<&str>, &str, &str) -> Fut,
        Fut: std::future::Future<Output = Option<u64>>,
    {
        let unresolved: Vec<(usize, InterceptLogRecord)> = {
            let log = lock(&self.shared.log);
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
            if let Some(entry) = lock(&self.shared.log).get_mut(position) {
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
        lock(&self.shared.log).entries.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rule_id: usize) -> InterceptLogRecord {
        InterceptLogRecord {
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
        state.shared().record(InterceptLogRecord {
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
    fn fetch_patterns_include_all_active_rules() {
        let mut state = InterceptState::new();
        state.add_rule("*/api/*".into(), None, None, 200);
        state.add_rule("*/graphql".into(), None, None, 200);

        assert_eq!(
            Value::Array(state.fetch_patterns()),
            json!([
                { "urlPattern": "*/api/*", "requestStage": "Request" },
                { "urlPattern": "*/graphql", "requestStage": "Request" },
            ])
        );
    }
}
