use eoka_protocol::{DomainArgs, ModeArgs, ScriptMode, ScriptPolicy};

use super::Engine;
use super::ServerError;
use eoka_protocol::{Answer, Reply};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScriptPolicyMode {
    AllowAll,
    BlockAll,
}

pub struct ScriptPolicyState {
    mode: ScriptPolicyMode,
    allow: Vec<String>,
    block: Vec<String>,
    ever_disabled: bool,
}

impl ScriptPolicyState {
    pub fn new(mode: ScriptPolicyMode, allow: Vec<String>, block: Vec<String>) -> Self {
        Self {
            mode,
            allow,
            block,
            ever_disabled: false,
        }
    }

    pub fn resolve(&self, host: &str) -> bool {
        let closest = |list: &[String]| {
            list.iter()
                .filter(|entry| host_matches(entry, host))
                .map(String::len)
                .max()
        };
        match (closest(&self.allow), closest(&self.block)) {
            (Some(allow), Some(block)) => allow >= block,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => self.mode == ScriptPolicyMode::AllowAll,
        }
    }

    pub fn is_active(&self) -> bool {
        self.mode == ScriptPolicyMode::BlockAll
            || !self.allow.is_empty()
            || !self.block.is_empty()
            || self.ever_disabled
    }

    pub fn note_applied(&mut self, enabled: bool) {
        if !enabled {
            self.ever_disabled = true;
        }
    }

    pub fn set_mode(&mut self, mode: ScriptPolicyMode) {
        self.mode = mode;
    }

    pub fn add_allow(&mut self, domain: String) {
        self.block.retain(|d| !d.eq_ignore_ascii_case(&domain));
        if !self.allow.iter().any(|d| d.eq_ignore_ascii_case(&domain)) {
            self.allow.push(domain);
        }
    }

    pub fn add_block(&mut self, domain: String) {
        self.allow.retain(|d| !d.eq_ignore_ascii_case(&domain));
        if !self.block.iter().any(|d| d.eq_ignore_ascii_case(&domain)) {
            self.block.push(domain);
        }
    }

    pub fn remove(&mut self, domain: &str) -> bool {
        let before = self.allow.len() + self.block.len();
        self.allow.retain(|d| !d.eq_ignore_ascii_case(domain));
        self.block.retain(|d| !d.eq_ignore_ascii_case(domain));
        self.allow.len() + self.block.len() < before
    }

    pub fn status(&self) -> ScriptPolicy {
        ScriptPolicy {
            mode: match self.mode {
                ScriptPolicyMode::AllowAll => ScriptMode::AllowAll,
                ScriptPolicyMode::BlockAll => ScriptMode::BlockAll,
            },
            allow: self.allow.clone(),
            block: self.block.clone(),
        }
    }
}

impl Default for ScriptPolicyState {
    fn default() -> Self {
        Self::new(ScriptPolicyMode::AllowAll, Vec::new(), Vec::new())
    }
}

fn host_matches(entry: &str, host: &str) -> bool {
    let entry = entry.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    host == entry || host.ends_with(&format!(".{entry}"))
}

fn domain_rule(raw: &str) -> Result<String, ServerError> {
    let raw = raw.trim();
    let host = url::Url::parse(raw)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| raw.to_owned());
    let domain = host
        .trim_start_matches("*.")
        .trim_start_matches('.')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if domain.is_empty() || domain.contains(|c: char| c.is_whitespace() || "/:*?#@".contains(c)) {
        return Err(ServerError::coded(
            eoka_protocol::DetailCode::InvalidInput,
            format!(
                "{raw:?} is not a domain; give a host such as example.com, which also covers its subdomains"
            ),
        ));
    }
    Ok(domain)
}

pub fn domain_rules(raw: &[String]) -> Vec<String> {
    raw.iter()
        .map(|entry| domain_rule(entry).unwrap_or_else(|_| entry.clone()))
        .collect()
}

pub fn parse_mode(raw: &str) -> Result<ScriptPolicyMode, String> {
    match raw {
        "block-all" => Ok(ScriptPolicyMode::BlockAll),
        "allow-all" => Ok(ScriptPolicyMode::AllowAll),
        other => Err(format!(
            "Unknown js mode '{other}'. Use block-all or allow-all."
        )),
    }
}

impl Engine {
    pub(super) async fn cmd_js_mode(&mut self, args: &ModeArgs) -> Answer {
        let mode = parse_mode(args.mode.as_str()).map_err(|message| {
            ServerError::coded(eoka_protocol::DetailCode::InvalidInput, message)
        })?;
        self.script_policy.set_mode(mode);
        Reply::json(self.script_policy.status())
    }

    pub(super) async fn cmd_js_allow(&mut self, args: &DomainArgs) -> Answer {
        let domain = domain_rule(&args.domain)?;
        self.script_policy.add_allow(domain);
        Reply::json(self.script_policy.status())
    }

    pub(super) async fn cmd_js_block(&mut self, args: &DomainArgs) -> Answer {
        let domain = domain_rule(&args.domain)?;
        self.script_policy.add_block(domain);
        Reply::json(self.script_policy.status())
    }

    pub(super) async fn cmd_js_remove(&mut self, args: &DomainArgs) -> Answer {
        let domain = args.domain.as_str();
        let rule = domain_rule(domain).unwrap_or_else(|_| domain.to_owned());
        if self.script_policy.remove(&rule) {
            Reply::json(self.script_policy.status())
        } else {
            Err(ServerError::coded(
                eoka_protocol::DetailCode::InvalidInput,
                format!("'{domain}' not found in either list"),
            ))
        }
    }

    pub(super) async fn cmd_js_list(&mut self) -> Answer {
        Reply::json(self.script_policy.status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_all_denies_by_default_and_allows_exceptions() {
        let policy = ScriptPolicyState::new(
            ScriptPolicyMode::BlockAll,
            vec!["example.com".into()],
            vec![],
        );
        assert!(!policy.resolve("evil.example"));
        assert!(policy.resolve("example.com"));
        assert!(policy.resolve("sub.example.com"));
    }

    #[test]
    fn allow_all_permits_by_default_and_blocks_exceptions() {
        let policy = ScriptPolicyState::new(
            ScriptPolicyMode::AllowAll,
            vec![],
            vec!["evil.example".into()],
        );
        assert!(policy.resolve("example.com"));
        assert!(!policy.resolve("evil.example"));
        assert!(!policy.resolve("sub.evil.example"));
    }

    #[test]
    fn the_latest_rule_for_a_domain_and_the_closest_domain_win() {
        let mut policy = ScriptPolicyState::default();
        policy.add_block("example.com".into());
        policy.add_allow("example.com".into());
        assert!(policy.resolve("example.com"));
        assert_eq!(policy.status().block, Vec::<String>::new());
        policy.add_block("example.com".into());
        assert!(!policy.resolve("example.com"));
        policy.add_allow("docs.example.com".into());
        assert!(policy.resolve("docs.example.com"));
        assert!(!policy.resolve("shop.example.com"));
    }

    #[test]
    fn host_match_is_anchored_not_substring() {
        assert!(!host_matches(
            "example.com",
            "evil-example.com.attacker.net"
        ));
        assert!(host_matches("example.com", "example.com"));
        assert!(host_matches("example.com", "www.example.com"));
        assert!(!host_matches("example.com", "notexample.com"));
    }

    #[test]
    fn default_policy_is_inactive() {
        assert!(!ScriptPolicyState::default().is_active());
    }

    #[test]
    fn ever_disabled_keeps_policy_active_after_reverting_to_default() {
        let mut policy = ScriptPolicyState::default();
        assert!(!policy.is_active());
        policy.note_applied(false);
        assert!(policy.is_active());
        policy.note_applied(true);
        assert!(
            policy.is_active(),
            "note_applied(true) must not clear the sticky flag — only future is_active() checks matter"
        );
    }

    #[test]
    fn empty_host_falls_through_to_mode_default_not_silently_allowed() {
        let block_all = ScriptPolicyState::new(ScriptPolicyMode::BlockAll, vec![], vec![]);
        assert!(!block_all.resolve(""));

        let allow_all = ScriptPolicyState::new(ScriptPolicyMode::AllowAll, vec![], vec![]);
        assert!(allow_all.resolve(""));
    }

    #[test]
    fn remove_clears_from_either_list() {
        let mut policy = ScriptPolicyState::default();
        policy.add_block("evil.example".into());
        assert!(policy.remove("evil.example"));
        assert!(policy.resolve("evil.example"));
        assert!(!policy.remove("evil.example"));
    }

    #[test]
    fn a_rule_is_a_domain_and_what_is_not_one_is_refused() {
        for (raw, domain) in [
            ("Example.com", "example.com"),
            ("*.example.com", "example.com"),
            (".example.com", "example.com"),
            ("https://shop.example.com/cart", "shop.example.com"),
        ] {
            assert_eq!(domain_rule(raw).unwrap(), domain, "{raw}");
        }
        for raw in ["", "  ", "*", "example.com/path", "a b"] {
            assert!(domain_rule(raw).is_err(), "{raw:?}");
        }
    }
}
