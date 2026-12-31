use std::collections::HashMap;
use std::io::{self, BufWriter, IntoInnerError, Write};
use std::path::Path;

use eoka::Page;

const WRITE_BUFFER: usize = 256 * 1024;

pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    stream_private_atomic(path, |file| file.write_all(bytes))
}

pub fn stream_private_atomic(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<std::fs::File>) -> io::Result<()>,
) -> io::Result<()> {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "output needs a filename",
        ));
    }
    let temp = parent.join(format!(".eoka-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = BufWriter::with_capacity(WRITE_BUFFER, options.open(&temp)?);
    let written = write(&mut file)
        .and_then(|()| file.into_inner().map_err(IntoInnerError::into_error))
        .and_then(|file| file.sync_all())
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

fn is_saved_state(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|value| {
        ["url", "cookies", "local_storage", "session_storage"]
            .iter()
            .all(|key| value.get(key).is_some())
    })
}

fn refuse(path: &Path, reason: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("Refusing to write state to {}: {reason}", path.display()),
    )
}

fn ensure_state_target(path: &Path) -> io::Result<()> {
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    if !is_json {
        return Err(refuse(path, "state files must end in .json"));
    }
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() {
        return Err(refuse(path, "it is not a regular file"));
    }
    if metadata.len() > 0 && !is_saved_state(&std::fs::read(path)?) {
        return Err(refuse(path, "it exists and is not an eoka state file"));
    }
    Ok(())
}

pub fn write_state_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    ensure_state_target(path)
        .and_then(|()| write_private_atomic(path, bytes))
        .map_err(|error| {
            let named = path.display().to_string();
            if error.to_string().contains(&named) {
                return error;
            }
            io::Error::new(error.kind(), format!("{named}: {error}"))
        })
}

pub(crate) fn web_origin(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    matches!(parsed.scheme(), "http" | "https").then(|| parsed.origin().ascii_serialization())
}

pub(crate) fn storage_entries_js(storage: &str) -> String {
    format!(
        "Object.fromEntries(Array.from({storage}, (_, i) => {storage}.key(i)).map(key => [key, {storage}.getItem(key)]))"
    )
}

fn storage_restore_script(
    storage: &str,
    origin: &str,
    data: &HashMap<String, String>,
) -> serde_json::Result<String> {
    let origin = serde_json::to_string(origin)?;
    let payload = serde_json::to_string(&serde_json::to_string(data)?)?;
    Ok(format!(
        "(() => {{ if (location.origin !== {origin}) return 'origin_mismatch'; const entries = Object.entries(JSON.parse({payload})); {storage}.clear(); for (const [key, value] of entries) {storage}.setItem(key, value); return 'restored'; }})()"
    ))
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StorageRestoreReport {
    pub local_restored: usize,
    pub session_restored: usize,
    pub skipped: usize,
}

impl StorageRestoreReport {
    pub fn notice(&self, saved_url: &str) -> String {
        if self.skipped == 0 {
            return String::new();
        }
        format!(
            " WARNING: skipped {} storage keys because the page is not on the saved origin of {saved_url}; navigate there and load again.",
            self.skipped
        )
    }
}

async fn restore_one(
    page: &Page,
    storage: &str,
    origin: Option<&str>,
    data: &HashMap<String, String>,
) -> eoka::Result<bool> {
    let Some(origin) = origin else {
        return Ok(false);
    };
    let script = storage_restore_script(storage, origin, data)?;
    let outcome: String = page.eval(&script).no_await().await?;
    Ok(outcome == "restored")
}

#[derive(Debug, serde::Deserialize)]
struct JarCookies {
    cookies: Vec<JarCookie>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct JarCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    #[serde(default)]
    secure: bool,
    #[serde(default)]
    http_only: bool,
    #[serde(default)]
    partition_key: Option<serde_json::Value>,
}

impl JarCookie {
    fn partition(&self) -> Option<eoka::CookiePartitionKey> {
        let key = self.partition_key.as_ref()?;
        let mut partition = eoka::CookiePartitionKey::new(key["topLevelSite"].as_str()?);
        partition.has_cross_site_ancestor = key["hasCrossSiteAncestor"].as_bool()?;
        Some(partition)
    }

    fn expired(&self) -> eoka::SessionCookie {
        let mut cookie = eoka::SessionCookie::new(&self.name, "expired", &self.domain);
        cookie.path = self.path.clone();
        cookie.secure = self.secure;
        cookie.http_only = self.http_only;
        cookie.partition_key = self.partition();
        cookie.expires = Some(1.0);
        cookie
    }

    fn is_saved(&self, saved: &HashMap<&str, Vec<&eoka::SessionCookie>>) -> bool {
        saved.get(self.name.as_str()).is_some_and(|cookies| {
            cookies.iter().any(|cookie| {
                cookie.value == self.value
                    && cookie.domain.eq_ignore_ascii_case(&self.domain)
                    && (cookie.path == self.path || cookie.path.is_empty() && self.path == "/")
                    && cookie.partition_key == self.partition()
            })
        })
    }

    async fn delete(&self, page: &Page) -> eoka::Result<()> {
        let mut params = serde_json::json!({
            "name": self.name,
            "domain": self.domain,
            "path": self.path,
        });
        if let Some(partition_key) = &self.partition_key {
            params["partitionKey"] = partition_key.clone();
        }
        page.session()
            .send::<_, serde_json::Value>("Network.deleteCookies", &params)
            .await?;
        Ok(())
    }
}

pub async fn replace_covered_cookies(
    page: &Page,
    url: &str,
    saved: Vec<eoka::SessionCookie>,
) -> eoka::Result<()> {
    let session = page.session();
    let transport = session.transport();
    let info: serde_json::Value = transport
        .send(
            "Target.getTargetInfo",
            &serde_json::json!({"targetId": page.target_id()}),
        )
        .await?;
    let context = serde_json::json!({"browserContextId": info["targetInfo"]["browserContextId"]});
    let read_jar = || transport.send::<_, JarCookies>("Storage.getCookies", &context);
    let host = url::Url::parse(url)
        .ok()
        .filter(|parsed| matches!(parsed.scheme(), "http" | "https"))
        .and_then(|parsed| parsed.host_str().map(str::to_owned));
    let covered: Vec<String> = saved
        .iter()
        .map(|cookie| cookie.domain.clone())
        .chain(host)
        .collect();

    let stale = cookies_to_clear(read_jar().await?.cookies, &covered);
    if stale.is_empty() {
        return set_cookies(page, saved).await;
    }
    let expired = stale.iter().map(JarCookie::expired);
    let replaced = page
        .set_cookies(expired.chain(saved.iter().cloned()))
        .await
        .inspect_err(|error| tracing::debug!(%error, "cookies were not replaced together"))
        .is_ok();
    let mut leftover = cookies_to_clear(read_jar().await?.cookies, &covered);
    if replaced {
        let mut by_name: HashMap<&str, Vec<&eoka::SessionCookie>> = HashMap::new();
        for cookie in &saved {
            by_name.entry(&cookie.name).or_default().push(cookie);
        }
        leftover.retain(|cookie| !cookie.is_saved(&by_name));
        if leftover.is_empty() {
            return Ok(());
        }
    }
    for cookie in leftover {
        cookie.delete(page).await?;
    }
    set_cookies(page, saved).await
}

async fn set_cookies(page: &Page, cookies: Vec<eoka::SessionCookie>) -> eoka::Result<()> {
    if cookies.is_empty() {
        return Ok(());
    }
    page.set_cookies(cookies).await
}

fn cookies_to_clear(
    jar: Vec<JarCookie>,
    covered: impl IntoIterator<Item = impl AsRef<str>>,
) -> Vec<JarCookie> {
    fn site(domain: &str) -> String {
        domain.trim_start_matches('.').to_ascii_lowercase()
    }
    fn within(domain: &str, parent: &str) -> bool {
        domain
            .strip_suffix(parent)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    }
    let covered: std::collections::HashSet<String> =
        covered.into_iter().map(|d| site(d.as_ref())).collect();
    jar.into_iter()
        .filter(|c| {
            let domain = site(&c.domain);
            covered
                .iter()
                .any(|site| within(&domain, site) || within(site, &domain))
        })
        .collect()
}

pub async fn restore_storage(
    page: &Page,
    saved_url: &str,
    local: &HashMap<String, String>,
    session: &HashMap<String, String>,
) -> eoka::Result<StorageRestoreReport> {
    let origin = web_origin(saved_url);
    let mut report = StorageRestoreReport::default();
    if !local.is_empty() {
        if restore_one(page, "localStorage", origin.as_deref(), local).await? {
            report.local_restored = local.len();
        } else {
            report.skipped += local.len();
        }
    }
    if !session.is_empty() {
        if restore_one(page, "sessionStorage", origin.as_deref(), session).await? {
            report.session_restored = session.len();
        } else {
            report.skipped += session.len();
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jar(name: &str, domain: &str) -> JarCookie {
        JarCookie {
            name: name.into(),
            value: String::new(),
            domain: domain.into(),
            path: "/".into(),
            secure: false,
            http_only: false,
            partition_key: None,
        }
    }

    fn cleared(jar: Vec<JarCookie>, covered: &[&str]) -> Vec<String> {
        let mut names: Vec<_> = cookies_to_clear(jar, covered.iter().copied())
            .into_iter()
            .map(|c| c.name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn related_domains_are_cleared_and_unrelated_sites_stay() {
        let names = cleared(
            vec![
                jar("exact", "app.test"),
                jar("dotted", ".APP.test"),
                jar("subdomain", "auth.app.test"),
                jar("deeper", ".deep.app.test"),
                jar("sso", "sso.test"),
                jar("lookalike", "notapp.test"),
            ],
            &["app.test"],
        );
        assert_eq!(names, ["deeper", "dotted", "exact", "subdomain"]);
    }

    #[test]
    fn a_parent_domain_of_the_covered_host_is_cleared() {
        let names = cleared(
            vec![
                jar("parent", ".app.test"),
                jar("sibling", "mail.app.test"),
                jar("other", "other.test"),
            ],
            &["www.app.test"],
        );
        assert_eq!(names, ["parent"]);
    }

    #[test]
    fn covered_partitioned_cookies_keep_their_partition_for_deletion() {
        let jar: JarCookies = serde_json::from_value(serde_json::json!({"cookies": [
            {"name": "chips", "value": "", "domain": "app.test", "path": "/",
             "partitionKey": {"topLevelSite": "https://top.test", "hasCrossSiteAncestor": false}},
            {"name": "plain", "value": "", "domain": "app.test", "path": "/"}
        ]}))
        .unwrap();
        let mut cleared = cookies_to_clear(jar.cookies, ["app.test"]);
        cleared.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            cleared[0].partition_key,
            Some(
                serde_json::json!({"topLevelSite": "https://top.test", "hasCrossSiteAncestor": false})
            )
        );
        assert!(cleared[1].partition_key.is_none());
    }

    #[test]
    fn nothing_covered_clears_nothing() {
        assert!(cleared(vec![jar("sso", "sso.test")], &[]).is_empty());
    }

    #[test]
    fn private_write_is_owner_only_and_replaces_lax_files() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("state.json");
        std::fs::write(&path, b"old").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        write_private_atomic(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_streamed_write_keeps_the_old_file_and_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("state.json");
        std::fs::write(&path, b"old").unwrap();
        let error = stream_private_atomic(&path, |file| {
            file.write_all(&[b'x'; 100_000])?;
            Err(io::Error::other("stopped"))
        })
        .unwrap_err();
        assert_eq!(error.to_string(), "stopped");
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn private_write_replaces_a_symlink_instead_of_following_it() {
        let root = tempfile::tempdir().unwrap();
        let victim = root.path().join("victim");
        std::fs::write(&victim, b"IMPORTANT").unwrap();
        let link = root.path().join("state.json");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        write_private_atomic(&link, b"new").unwrap();
        assert_eq!(std::fs::read(&victim).unwrap(), b"IMPORTANT");
        assert_eq!(std::fs::read(&link).unwrap(), b"new");
    }

    const STATE: &[u8] = br#"{"url":"","cookies":[],"local_storage":{},"session_storage":{}}"#;

    #[test]
    fn state_files_must_use_a_json_name() {
        let root = tempfile::tempdir().unwrap();
        for name in [
            "authorized_keys",
            ".bashrc",
            "evil.desktop",
            "state.json.sh",
        ] {
            let path = root.path().join(name);
            let error = write_state_file(&path, STATE).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{name}");
            assert!(!path.exists(), "{name}");
        }
        write_state_file(&root.path().join("NEW.JSON"), STATE).unwrap();
    }

    #[test]
    fn state_writes_only_replace_state_files_or_empty_files() {
        let root = tempfile::tempdir().unwrap();
        let settings = root.path().join("settings.json");
        std::fs::write(&settings, b"{\"theme\":\"dark\"}").unwrap();
        assert!(write_state_file(&settings, STATE).is_err());
        assert_eq!(std::fs::read(&settings).unwrap(), b"{\"theme\":\"dark\"}");

        let previous = root.path().join("previous.json");
        std::fs::write(&previous, STATE).unwrap();
        write_state_file(&previous, b"{}").unwrap();
        assert_eq!(std::fs::read(&previous).unwrap(), b"{}");

        let empty = root.path().join("empty.json");
        std::fs::write(&empty, b"").unwrap();
        write_state_file(&empty, STATE).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn state_writes_refuse_symlinks_and_directories() {
        let root = tempfile::tempdir().unwrap();
        let victim = root.path().join("victim");
        std::fs::write(&victim, STATE).unwrap();
        let link = root.path().join("link.json");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        assert!(write_state_file(&link, b"{}").is_err());
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        let directory = root.path().join("directory.json");
        std::fs::create_dir(&directory).unwrap();
        assert!(write_state_file(&directory, b"{}").is_err());
    }

    #[test]
    fn only_web_urls_have_a_restorable_origin() {
        assert_eq!(
            web_origin("HTTPS://Example.com:443/a?b").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            web_origin("http://127.0.0.1:8080/x").as_deref(),
            Some("http://127.0.0.1:8080")
        );
        for url in ["about:blank", "data:text/html,x", "file:///etc/hosts", ""] {
            assert_eq!(web_origin(url), None, "{url}");
        }
    }

    #[test]
    fn restore_script_checks_origin_before_touching_storage() {
        let data = HashMap::from([("__proto__".to_owned(), "x\"');".to_owned())]);
        let script = storage_restore_script("localStorage", "https://a.test", &data).unwrap();
        let guard = script
            .find("location.origin !== \"https://a.test\"")
            .unwrap();
        assert!(guard < script.find("localStorage.clear").unwrap());
        assert!(script.contains("JSON.parse("));
    }

    #[test]
    fn notice_only_appears_when_keys_were_skipped() {
        assert_eq!(StorageRestoreReport::default().notice("https://a.test"), "");
        let skipped = StorageRestoreReport {
            skipped: 2,
            ..Default::default()
        };
        assert!(skipped.notice("https://a.test").contains("skipped 2"));
    }
    #[test]
    fn a_state_file_in_a_missing_directory_is_named() {
        let path = std::env::temp_dir().join("eoka-missing-dir-for-test/state.json");
        let error = write_state_file(&path, b"{}").unwrap_err();
        assert!(
            error.to_string().starts_with(&path.display().to_string()),
            "{error}"
        );
    }
}
