use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize)]
pub enum LaunchSpec {
    Reuse,
    Launch {
        headless: bool,
        from_profile: Option<PathBuf>,
        clone_state_from: Option<String>,
        no_stealth: bool,
        proxy: Option<String>,
        #[serde(skip)]
        proxy_pool: Vec<String>,
        no_js: bool,
        js_allow: Vec<String>,
        js_block: Vec<String>,
        persist: bool,
        geo_align: bool,
        auto_solve_cloudflare: bool,
        sandbox: bool,
    },
    Connect {
        ws_url: String,
    },
}

pub fn resolve_proxy_spec(
    proxy: Option<&str>,
    proxy_file: Option<&Path>,
) -> Result<Option<String>, String> {
    let pool = resolve_proxy_pool(proxy, proxy_file)?;
    if pool.is_empty() {
        return Ok(None);
    }
    use std::time::{SystemTime, UNIX_EPOCH};
    let idx = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as usize % pool.len());
    Ok(pool.into_iter().nth(idx))
}

pub fn resolve_proxy_pool(
    proxy: Option<&str>,
    proxy_file: Option<&Path>,
) -> Result<Vec<String>, String> {
    if let Some(proxy) = proxy {
        return Ok(vec![proxy.to_owned()]);
    }
    let Some(path) = proxy_file else {
        return Ok(Vec::new());
    };
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read --proxy-file '{}': {}", path.display(), e))?;
    let lines: Vec<String> = contents
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    if lines.is_empty() {
        return Err(format!(
            "--proxy-file '{}' does not contain a proxy",
            path.display()
        ));
    }
    Ok(lines)
}

fn digest(value: &impl serde::Serialize) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    Sha256::digest(serde_json::to_vec(value).unwrap_or_default())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

struct Setting {
    name: &'static str,
    value: serde_json::Value,
    named: bool,
}

impl LaunchSpec {
    pub fn launch(headless: bool) -> Self {
        Self::Launch {
            headless,
            from_profile: None,
            clone_state_from: None,
            no_stealth: false,
            proxy: None,
            proxy_pool: Vec::new(),
            no_js: false,
            js_allow: Vec::new(),
            js_block: Vec::new(),
            persist: false,
            geo_align: false,
            auto_solve_cloudflare: false,
            sandbox: true,
        }
    }

    pub fn configuration_fingerprint(&self) -> String {
        digest(self)
    }

    fn settings(&self) -> Vec<Setting> {
        use serde_json::json;
        let setting = |name, value, named| Setting { name, value, named };
        match self {
            Self::Reuse => Vec::new(),
            Self::Connect { ws_url } => vec![setting("cdp", json!(ws_url), true)],
            Self::Launch {
                headless: _,
                from_profile,
                clone_state_from,
                no_stealth,
                proxy,
                proxy_pool: _,
                no_js,
                js_allow,
                js_block,
                persist,
                geo_align,
                auto_solve_cloudflare,
                sandbox,
            } => vec![
                setting("from_profile", json!(from_profile), from_profile.is_some()),
                setting(
                    "clone_state_from",
                    json!(clone_state_from),
                    clone_state_from.is_some(),
                ),
                setting("no_stealth", json!(no_stealth), *no_stealth),
                setting("proxy", json!(proxy), proxy.is_some()),
                setting("no_js", json!(no_js), *no_js),
                setting("js_allow", json!(js_allow), !js_allow.is_empty()),
                setting("js_block", json!(js_block), !js_block.is_empty()),
                setting("persist", json!(persist), *persist),
                setting("geo_align", json!(geo_align), *geo_align),
                setting(
                    "auto_solve_cloudflare",
                    json!(auto_solve_cloudflare),
                    *auto_solve_cloudflare,
                ),
                setting("sandbox", json!(sandbox), !sandbox),
            ],
        }
    }

    pub fn setting_fingerprints(&self) -> BTreeMap<String, String> {
        self.settings()
            .into_iter()
            .map(|setting| (setting.name.to_owned(), digest(&setting.value)))
            .collect()
    }

    pub fn conflicting_setting(&self, running: &BTreeMap<String, String>) -> Option<&'static str> {
        let pool = match self {
            Self::Launch { proxy_pool, .. } => proxy_pool.as_slice(),
            _ => &[],
        };
        self.settings()
            .into_iter()
            .filter(|setting| setting.named)
            .find(|setting| {
                let theirs = running.get(setting.name);
                let accepted = if setting.name == "proxy" && !pool.is_empty() {
                    pool.iter()
                        .any(|line| theirs == Some(&digest(&serde_json::json!(line))))
                } else {
                    theirs == Some(&digest(&setting.value))
                };
                !accepted
            })
            .map(|setting| setting.name)
    }

    pub fn has_creation_settings(&self) -> bool {
        self.settings().iter().any(|setting| setting.named)
    }

    pub fn is_live(&self) -> bool {
        matches!(self, LaunchSpec::Connect { .. })
    }
}

pub const AUTO_CONNECT_PORTS: std::ops::RangeInclusive<u16> = 9222..=9229;

fn is_auto(spec: &str) -> bool {
    spec.trim().eq_ignore_ascii_case("auto")
}

pub fn finds_chrome_itself(cdp: Option<&str>, auto_connect: bool) -> bool {
    cdp.map_or(auto_connect, is_auto)
}

pub fn resolve_cdp_spec(spec: &str) -> Result<String, String> {
    let trimmed = spec.trim();
    if is_auto(trimmed) {
        return auto_connect().map(|(_, url)| url);
    }
    if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        return Ok(trimmed.to_string());
    }
    let port: u16 = trimmed
        .parse()
        .map_err(|_| format!("Invalid --cdp spec '{spec}': expected port, ws:// URL, or 'auto'"))?;
    eoka::cdp::discover_browser_ws("127.0.0.1", port)
        .map_err(|e| format!("Failed to discover Chrome on 127.0.0.1:{port}: {e}"))
}

pub fn auto_connect() -> Result<(u16, String), String> {
    eoka::cdp::auto_connect(*AUTO_CONNECT_PORTS.start(), *AUTO_CONNECT_PORTS.end())
        .ok_or_else(|| "No running Chrome found on ports 9222-9229".to_string())
}

pub fn profile_dir(session: &str) -> PathBuf {
    if let Ok(base) = std::env::var(crate::env::PROFILE_DIR) {
        return PathBuf::from(base).join(session);
    }
    let nonempty = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let base = nonempty("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            cfg!(windows)
                .then(|| nonempty("LOCALAPPDATA"))
                .flatten()
                .map(PathBuf::from)
        })
        .or_else(|| nonempty("HOME").map(|home| PathBuf::from(home).join(".local").join("state")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("eoka").join("profiles").join(session)
}
