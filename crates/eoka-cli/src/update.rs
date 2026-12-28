use crate::{cli::UpdateArgs, skill};
use eoka_sdk::session;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPOSITORY: &str = "shrimp-software/eoka-tools";
const API_BASE: &str = "https://api.github.com";
const DOWNLOAD_BASE: &str = "https://github.com/shrimp-software/eoka-tools/releases/download";
const TAG_PREFIX: &str = "v";
const BINARIES_IN_INSTALL_ORDER: [&str; 2] = ["eoka-mcp", "eoka"];
const MAX_ARCHIVE_BYTES: usize = 256 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 4 * 1024 * 1024;
const WRITER_STILL_OPEN_RETRIES: u32 = 20;
const ATTEMPTS_WITHOUT_PROGRESS: u32 = 4;
const IDLE_LIMIT: Duration = Duration::from_secs(60);
const FIRST_RETRY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u64, u64, u64);

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let version = Version(
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        );
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

fn release_target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") if cfg!(target_env = "gnu") => Some("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") if cfg!(target_env = "gnu") => Some("aarch64-unknown-linux-gnu"),
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        _ => None,
    }
}

fn http_client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!("eoka-cli/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(IDLE_LIMIT))
        .timeout_recv_response(Some(IDLE_LIMIT))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

#[derive(Default)]
struct Body {
    bytes: Vec<u8>,
    resumed: bool,
}

impl Body {
    fn restart(&mut self) {
        self.bytes.clear();
        self.resumed = false;
    }

    fn receive(
        &mut self,
        client: &ureq::Agent,
        url: &str,
        limit: usize,
    ) -> Result<(), ureq::Error> {
        let mut request = client.get(url);
        if !self.bytes.is_empty() {
            request = request.header("range", format!("bytes={}-", self.bytes.len()));
        }
        let mut response = request.call()?;
        let continues = response.status() == 206
            && response
                .headers()
                .get("content-range")
                .and_then(|range| range.to_str().ok())
                .is_some_and(|range| range.starts_with(&format!("bytes {}-", self.bytes.len())));
        if continues {
            self.resumed = true;
        } else {
            self.restart();
        }
        let room = limit - self.bytes.len();
        response
            .body_mut()
            .with_config()
            .limit(room as u64)
            .reader()
            .read_to_end(&mut self.bytes)
            .map_err(ureq::Error::from)?;
        Ok(())
    }
}

fn worth_retrying(error: &ureq::Error) -> bool {
    match error {
        ureq::Error::StatusCode(status) => *status >= 500 || matches!(status, 408 | 416),
        ureq::Error::BodyExceedsLimit(_) => false,
        _ => true,
    }
}

fn receive_all(
    client: &ureq::Agent,
    url: &str,
    limit: usize,
    resume: bool,
) -> Result<Body, ureq::Error> {
    let mut body = Body::default();
    let mut furthest = 0;
    let mut stuck = 0;
    loop {
        let started = std::time::Instant::now();
        let Err(error) = body.receive(client, url, limit) else {
            return Ok(body);
        };
        if body.bytes.len() > furthest {
            furthest = body.bytes.len();
            stuck = 0;
        } else if started.elapsed() >= IDLE_LIMIT {
            return Err(error);
        }
        stuck += 1;
        if stuck == ATTEMPTS_WITHOUT_PROGRESS || !worth_retrying(&error) {
            return Err(error);
        }
        if !resume || matches!(error, ureq::Error::StatusCode(416)) {
            body.restart();
        }
        std::thread::sleep(FIRST_RETRY * 2u32.pow(stuck - 1));
    }
}

async fn get_body(
    client: &ureq::Agent,
    url: &str,
    limit: usize,
    resume: bool,
) -> Result<Body, String> {
    let client = client.clone();
    let owned_url = url.to_string();
    let outcome =
        tokio::task::spawn_blocking(move || receive_all(&client, &owned_url, limit, resume))
            .await
            .map_err(|error| format!("Request to {url} failed: {error}"))?;
    outcome.map_err(|error| match error {
        ureq::Error::StatusCode(status) => {
            let hint = if matches!(status, 403 | 429) {
                "; GitHub may be rate limiting this address, try again later"
            } else {
                ""
            };
            format!("{url} returned {status}{hint}")
        }
        ureq::Error::BodyExceedsLimit(_) => format!("{url} exceeds the {limit} byte limit"),
        error => format!("Request to {url} failed: {error}"),
    })
}

async fn latest_version(client: &ureq::Agent, api_base: &str) -> Result<Version, String> {
    let url = format!("{api_base}/repos/{REPOSITORY}/releases?per_page=100");
    let body = get_body(client, &url, MAX_METADATA_BYTES, false).await?;
    let releases: Vec<Value> = serde_json::from_slice(&body.bytes)
        .map_err(|error| format!("Could not parse the release list: {error}"))?;
    releases
        .iter()
        .filter(|release| {
            !release["draft"].as_bool().unwrap_or(false)
                && !release["prerelease"].as_bool().unwrap_or(false)
        })
        .filter_map(|release| release["tag_name"].as_str()?.strip_prefix(TAG_PREFIX))
        .filter_map(Version::parse)
        .max()
        .ok_or_else(|| "No published eoka release was found".to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn expected_checksum(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let digest = fields.next()?;
        let name = fields.next()?.trim_start_matches('*');
        (name == asset && digest.len() == 64).then(|| digest.to_ascii_lowercase())
    })
}

async fn download_verified(
    client: &ureq::Agent,
    download_base: &str,
    version: Version,
    target: &str,
) -> Result<Vec<u8>, String> {
    let asset = format!("eoka-{target}.tar.gz");
    let release = format!("{download_base}/{TAG_PREFIX}{version}");
    let sums_url = format!("{release}/SHA256SUMS");
    let sums = get_body(client, &sums_url, MAX_METADATA_BYTES, false).await?;
    let expected = expected_checksum(&String::from_utf8_lossy(&sums.bytes), &asset)
        .ok_or_else(|| format!("SHA256SUMS for {version} has no entry for {asset}"))?;
    let archive_url = format!("{release}/{asset}");
    let mut archive = get_body(client, &archive_url, MAX_ARCHIVE_BYTES, true).await?;
    let mut actual = sha256_hex(&archive.bytes);
    if actual != expected && archive.resumed {
        archive = get_body(client, &archive_url, MAX_ARCHIVE_BYTES, false).await?;
        actual = sha256_hex(&archive.bytes);
    }
    if actual != expected {
        return Err(format!(
            "Checksum mismatch for {asset}: expected {expected}, got {actual}. Nothing was installed."
        ));
    }
    Ok(archive.bytes)
}

fn extract_binaries(archive: &[u8]) -> Result<[Vec<u8>; 2], String> {
    let invalid = |error: std::io::Error| format!("Release archive is invalid: {error}");
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let mut binaries: [Option<Vec<u8>>; 2] = [None, None];
    for entry in tar.entries().map_err(invalid)? {
        let mut entry = entry.map_err(invalid)?;
        let path = entry.path().map_err(invalid)?.into_owned();
        let slot = BINARIES_IN_INSTALL_ORDER
            .iter()
            .position(|name| path == Path::new(&executable(name)))
            .filter(|&slot| entry.header().entry_type().is_file() && binaries[slot].is_none())
            .ok_or_else(|| {
                format!(
                    "Release archive has an unexpected entry: {}",
                    path.display()
                )
            })?;
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(MAX_ARCHIVE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(invalid)?;
        if bytes.len() > MAX_ARCHIVE_BYTES {
            return Err("Release binary exceeds the size limit".to_string());
        }
        binaries[slot] = Some(bytes);
    }
    let [mcp, eoka] = binaries;
    let missing = |name: &str| format!("Release archive does not contain {name}");
    Ok([
        mcp.ok_or_else(|| missing("eoka-mcp"))?,
        eoka.ok_or_else(|| missing("eoka"))?,
    ])
}

fn run_binary(path: &Path, arguments: &[&str]) -> std::io::Result<std::process::Output> {
    let mut retries = 0;
    loop {
        let outcome = std::process::Command::new(path).args(arguments).output();
        #[cfg(unix)]
        let a_concurrent_fork_still_holds_it_open_for_writing = outcome
            .as_ref()
            .is_err_and(|error| error.raw_os_error() == Some(libc::ETXTBSY));
        #[cfg(not(unix))]
        let a_concurrent_fork_still_holds_it_open_for_writing = false;
        if !a_concurrent_fork_still_holds_it_open_for_writing
            || retries == WRITER_STILL_OPEN_RETRIES
        {
            return outcome;
        }
        retries += 1;
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn probe_version(path: &Path) -> Result<String, String> {
    run_binary(path, &["--version"])
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .map_err(|error| format!("Downloaded binary did not run: {error}"))
}

fn refresh_skill_with(binary: &Path) -> Value {
    run_binary(binary, &["--json", "skill", "refresh"])
        .ok()
        .and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok())
        .and_then(|response| {
            if response["ok"].as_bool()? {
                Some(response["data"].clone()).filter(|data| data["text"].is_string())
            } else {
                Some(json!({"text": response["error"].as_str()?}))
            }
        })
        .unwrap_or_else(|| {
            json!({
                "text": format!(
                    "The installed binary could not refresh the agent skill. Refresh it with: {}",
                    skill::FIRST_INSTALL_HINT
                )
            })
        })
}

fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn stage(binary: &[u8], staged: &Path) -> Result<(), String> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o755);
    }
    let mut file = options
        .open(staged)
        .map_err(|error| format!("Cannot write {}: {error}", staged.display()))?;
    file.write_all(binary)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("Cannot write {}: {error}", staged.display()))
}

fn install(binaries: &[Vec<u8>; 2], dest: &Path, version: Version) -> Result<(), String> {
    let directory = dest
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", dest.display()))?;
    let destinations = BINARIES_IN_INSTALL_ORDER.map(|name| match name {
        "eoka" => dest.to_path_buf(),
        other => directory.join(executable(other)),
    });
    let staged = BINARIES_IN_INSTALL_ORDER.map(|name| {
        directory.join(format!(
            ".{name}-update-{}{}",
            std::process::id(),
            std::env::consts::EXE_SUFFIX
        ))
    });
    for path in &staged {
        let _ = std::fs::remove_file(path);
    }
    let result = (|| {
        for ((name, binary), path) in BINARIES_IN_INSTALL_ORDER.iter().zip(binaries).zip(&staged) {
            stage(binary, path)?;
            let reported = probe_version(path)?;
            let expected = format!("{name} {version}");
            if reported != expected {
                return Err(format!(
                    "Downloaded {name} reports '{reported}', expected '{expected}'. Nothing was installed."
                ));
            }
        }
        for (path, destination) in staged.iter().zip(&destinations) {
            replace(path, destination)
                .map_err(|error| format!("Cannot replace {}: {error}", destination.display()))?;
        }
        Ok(())
    })();
    if result.is_err() {
        for path in &staged {
            let _ = std::fs::remove_file(path);
        }
    }
    result
}

#[cfg(unix)]
fn replace(staged: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::rename(staged, destination)
}

#[cfg(windows)]
fn replace(staged: &Path, destination: &Path) -> std::io::Result<()> {
    let retired = destination.with_extension(format!("old-{}.exe", std::process::id()));
    match std::fs::rename(destination, &retired) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Err(error) = std::fs::rename(staged, destination) {
        let _ = std::fs::rename(&retired, destination);
        return Err(error);
    }
    let _ = std::fs::remove_file(&retired);
    Ok(())
}

pub fn remove_retired_binaries() {
    #[cfg(windows)]
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if BINARIES_IN_INSTALL_ORDER.iter().any(|binary| {
                name.starts_with(&format!("{binary}.old-"))
                    && Path::new(&name)
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
            }) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn path_shadow(dest: &Path, path_var: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let first = std::env::split_paths(path_var?)
        .map(|directory| directory.join(executable("eoka")))
        .find(|candidate| candidate.is_file())?;
    let same = dunce::canonicalize(&first).is_ok_and(|resolved| resolved == dest);
    (!same).then_some(first)
}

async fn stale_daemons(installed: &str, kill: bool) -> Vec<Value> {
    let mut stale = Vec::new();
    for name in session::list_sessions() {
        if !eoka_sdk::is_daemon_running(&name) {
            continue;
        }
        let version = crate::sessions::hello(&name)
            .await
            .and_then(|data| data["serverVersion"].as_str().map(str::to_string));
        if version.as_deref() == Some(installed) {
            continue;
        }
        let killed = kill && eoka_sdk::kill_daemon(&name).unwrap_or(false);
        stale.push(json!({"session": name, "daemon_version": version, "killed": killed}));
    }
    stale
}

fn summary(data: &Value) -> String {
    use std::fmt::Write;
    let current = data["current"].as_str().unwrap_or_default();
    let latest = data["latest"].as_str().unwrap_or_default();
    let path = data["path"].as_str().unwrap_or_default();
    let updated = data["updated"].as_bool().unwrap_or(false);
    let mut text = if updated && latest == current {
        format!("Reinstalled eoka {latest} ({path})")
    } else if updated {
        format!("Updated eoka {current} -> {latest} ({path})")
    } else if data["update_available"].as_bool().unwrap_or(false) {
        format!("eoka {latest} is available (installed: {current}). Run: eoka update")
    } else if latest == current {
        format!("eoka {current} is up to date")
    } else {
        format!("eoka {current} is newer than the latest release {latest}")
    };
    for daemon in data["stale_daemons"].as_array().into_iter().flatten() {
        let name = daemon["session"].as_str().unwrap_or_default();
        let version = daemon["daemon_version"].as_str().unwrap_or("unknown");
        if daemon["killed"].as_bool().unwrap_or(false) {
            let _ = write!(text, "\nStopped session '{name}' (daemon {version})");
        } else {
            let _ = write!(
                text,
                "\nSession '{name}' still runs daemon {version}; restart it with: eoka --session '{name}' kill"
            );
        }
    }
    if let Some(shadow) = data["path_shadowed_by"].as_str() {
        let _ = write!(text, "\nWarning: {shadow} comes first on PATH");
    }
    if let Some(skill) = data["skill"]["text"].as_str() {
        let _ = write!(text, "\n{skill}");
    }
    text
}

async fn update(args: &UpdateArgs) -> Result<Value, String> {
    remove_retired_binaries();
    let dest = std::env::current_exe()
        .and_then(dunce::canonicalize)
        .map_err(|error| format!("Cannot locate the running eoka binary: {error}"))?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .ok_or_else(|| "This build has an unrecognized version".to_string())?;
    let client = http_client();
    let latest = latest_version(&client, API_BASE).await?;
    let update_available = latest > current;
    let target = release_target();
    let updated = !args.check && (update_available || args.force);
    if updated {
        let target = target.ok_or_else(|| {
            format!(
                "No release binary is published for {}-{}. Run: cargo install eoka-cli --locked",
                std::env::consts::ARCH,
                std::env::consts::OS
            )
        })?;
        let archive = download_verified(&client, DOWNLOAD_BASE, latest, target).await?;
        install(&extract_binaries(&archive)?, &dest, latest)?;
    }
    let installed = if updated { latest } else { current };
    let skill = if args.keep_skill {
        Value::Null
    } else if updated {
        refresh_skill_with(&dest)
    } else {
        skill::installed_copies(&skill::Search::from_environment(), !args.check)
    };
    let stale = stale_daemons(&installed.to_string(), args.kill_daemons).await;
    let shadow = path_shadow(&dest, std::env::var_os("PATH").as_deref());
    let mut data = json!({
        "current": current.to_string(),
        "latest": latest.to_string(),
        "update_available": update_available,
        "updated": updated,
        "path": dest.to_string_lossy(),
        "target": target,
        "stale_daemons": stale,
        "path_shadowed_by": shadow.map(|path| path.to_string_lossy().to_string()),
        "skill": skill,
    });
    data["text"] = json!(summary(&data));
    Ok(data)
}

pub(crate) async fn run(args: &UpdateArgs) -> eoka_protocol::Response {
    update(args)
        .await
        .map_or_else(eoka_protocol::Response::err, eoka_protocol::Response::ok)
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const TARGET: &str = "x86_64-unknown-linux-gnu";

    async fn serve(routes: HashMap<String, Vec<u8>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let routes = Arc::new(routes);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let routes = routes.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut buffer = [0u8; 1024];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        match stream.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => request.extend_from_slice(&buffer[..read]),
                        }
                    }
                    let request = String::from_utf8_lossy(&request).to_string();
                    let path = request.split_whitespace().nth(1).unwrap_or_default();
                    let path = path.split('?').next().unwrap_or_default();
                    let (status, body) = match routes.get(path) {
                        Some(body) => ("200 OK", body.clone()),
                        None => ("404 Not Found", Vec::new()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                });
            }
        });
        format!("http://{address}")
    }

    #[derive(Clone)]
    struct Reply {
        body: Vec<u8>,
        cut_after: Option<usize>,
        ranges: bool,
    }

    impl Reply {
        fn whole(body: &[u8]) -> Self {
            Self {
                body: body.to_vec(),
                cut_after: None,
                ranges: true,
            }
        }

        fn cut(body: &[u8], cut_after: usize) -> Self {
            Self {
                cut_after: Some(cut_after),
                ..Self::whole(body)
            }
        }
    }

    async fn serve_unreliably(
        sums: String,
        mut replies: Vec<Reply>,
    ) -> (String, Arc<std::sync::Mutex<Vec<usize>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let offsets = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = offsets.clone();
        replies.reverse();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut buffer = [0u8; 1024];
                while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                    match stream.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(read) => request.extend_from_slice(&buffer[..read]),
                    }
                }
                let request = String::from_utf8_lossy(&request).to_lowercase();
                let reply = if request.contains("/sha256sums ") {
                    Reply::whole(sums.as_bytes())
                } else {
                    let asked = request
                        .split_once("range: bytes=")
                        .and_then(|(_, range)| range.split_once('-'))
                        .map_or(0, |(offset, _)| offset.parse().unwrap());
                    seen.lock().unwrap().push(asked);
                    if replies.len() > 1 {
                        replies.pop().unwrap()
                    } else {
                        replies[0].clone()
                    }
                };
                let asked = match seen.lock().unwrap().last() {
                    Some(&offset) if reply.ranges && !request.contains("/sha256sums ") => offset,
                    _ => 0,
                };
                let size = reply.body.len();
                let head = if asked >= size {
                    "HTTP/1.1 416 Range Not Satisfiable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string()
                } else if asked > 0 {
                    format!("HTTP/1.1 206 Partial Content\r\ncontent-range: bytes {asked}-{}/{size}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", size - 1, size - asked)
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n"
                    )
                };
                let rest = &reply.body[asked.min(size)..];
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream
                    .write_all(&rest[..reply.cut_after.unwrap_or(rest.len()).min(rest.len())])
                    .await;
                let _ = stream.shutdown().await;
            }
        });
        (format!("http://{address}"), offsets)
    }

    #[tokio::test]
    async fn an_interrupted_download_resumes_and_is_still_verified() {
        let archive = b"release archive ".repeat(4096);
        let other = b"another archive ".repeat(4096);
        let cut = archive.len() / 4;
        let sums = format!("{}  eoka-{TARGET}.tar.gz\n", sha256_hex(&archive));
        let whole = || Reply::whole(&archive);
        let ignores_range = Reply {
            ranges: false,
            ..whole()
        };
        for (name, replies, expected_offsets, succeeds) in [
            (
                "cut twice",
                vec![
                    Reply::cut(&archive, cut),
                    Reply::cut(&archive, cut),
                    whole(),
                ],
                vec![0, cut, 2 * cut],
                true,
            ),
            (
                "ignores Range",
                vec![Reply::cut(&archive, cut), ignores_range],
                vec![0, cut],
                true,
            ),
            (
                "changed between tries",
                vec![Reply::cut(&other, cut), whole()],
                vec![0, cut, 0],
                true,
            ),
            ("wrong bytes", vec![Reply::whole(&other)], vec![0], false),
            (
                "no progress",
                vec![Reply::cut(&archive, cut), Reply::cut(&archive, 0)],
                vec![0, cut, cut, cut],
                false,
            ),
        ] {
            let (base, offsets) = serve_unreliably(sums.clone(), replies).await;
            let fetched = download_verified(&http_client(), &base, Version(1, 2, 3), TARGET).await;
            assert_eq!(fetched.is_ok(), succeeds, "{name}: {:?}", fetched.err());
            assert_eq!(*offsets.lock().unwrap(), expected_offsets, "{name}");
        }
    }

    fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);
        for (name, bytes) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, name, *bytes).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    fn script(name: &str, version: &str) -> Vec<u8> {
        format!("#!/bin/sh\necho '{name} {version}'\n").into_bytes()
    }

    fn release(version: &str) -> [Vec<u8>; 2] {
        BINARIES_IN_INSTALL_ORDER.map(|name| script(name, version))
    }

    fn release_routes(version: &str, archive: &[u8], sums: String) -> HashMap<String, Vec<u8>> {
        let asset = format!("eoka-{TARGET}.tar.gz");
        HashMap::from([
            (format!("/v{version}/{asset}"), archive.to_vec()),
            (format!("/v{version}/SHA256SUMS"), sums.into_bytes()),
        ])
    }

    #[test]
    fn versions_parse_and_order_numerically() {
        assert_eq!(Version::parse("0.10.3"), Some(Version(0, 10, 3)));
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
        for invalid in ["0.10", "0.10.3.1", "0.10.x", "v0.10.3", "0.10.3-rc1"] {
            assert_eq!(Version::parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn this_host_has_a_published_target() {
        assert!(release_target().is_some_and(|target| target.contains(std::env::consts::ARCH)));
    }

    #[tokio::test]
    async fn latest_version_ignores_other_tags_drafts_and_prereleases() {
        let releases = json!([
            {"tag_name": "eoka-cli-v9.0.0", "draft": false, "prerelease": false},
            {"tag_name": "v0.9.1", "draft": false, "prerelease": false},
            {"tag_name": "v0.10.3", "draft": false, "prerelease": false},
            {"tag_name": "v0.11.0", "draft": true, "prerelease": false},
            {"tag_name": "v0.12.0", "draft": false, "prerelease": true},
            {"tag_name": "vnext", "draft": false, "prerelease": false},
        ]);
        let base = serve(HashMap::from([(
            format!("/repos/{REPOSITORY}/releases"),
            releases.to_string().into_bytes(),
        )]))
        .await;
        let latest = latest_version(&http_client(), &base).await;
        assert_eq!(latest, Ok(Version(0, 10, 3)));
    }

    #[tokio::test]
    async fn latest_version_reports_a_missing_release_list() {
        let base = serve(HashMap::new()).await;
        let error = latest_version(&http_client(), &base).await.unwrap_err();
        assert!(error.contains("404"), "{error}");
    }

    #[tokio::test]
    async fn download_requires_a_matching_checksum() {
        let tarball = archive(&[("eoka", &script("eoka", "1.2.3"))]);
        let asset = format!("eoka-{TARGET}.tar.gz");
        let client = http_client();
        let version = Version(1, 2, 3);

        let good = format!("{}  {asset}\n", sha256_hex(&tarball));
        let base = serve(release_routes("1.2.3", &tarball, good)).await;
        let fetched = download_verified(&client, &base, version, TARGET).await;
        assert_eq!(fetched, Ok(tarball.clone()));

        let wrong = format!("{}  {asset}\n", sha256_hex(b"something else"));
        let base = serve(release_routes("1.2.3", &tarball, wrong)).await;
        let error = download_verified(&client, &base, version, TARGET)
            .await
            .unwrap_err();
        assert!(error.contains("Checksum mismatch"), "{error}");

        let other = format!("{}  eoka-other.tar.gz\n", sha256_hex(&tarball));
        let base = serve(release_routes("1.2.3", &tarball, other)).await;
        let error = download_verified(&client, &base, version, TARGET)
            .await
            .unwrap_err();
        assert!(error.contains("no entry"), "{error}");
    }

    #[test]
    fn extract_requires_exactly_eoka_and_eoka_mcp() {
        let eoka = script("eoka", "1.2.3");
        let mcp = script("eoka-mcp", "1.2.3");
        let both = [("eoka", eoka.as_slice()), ("eoka-mcp", mcp.as_slice())];
        assert_eq!(
            extract_binaries(&archive(&both)),
            Ok([mcp.clone(), eoka.clone()])
        );
        for entries in [
            vec![("eoka-evil", eoka.as_slice())],
            vec![("eoka", eoka.as_slice()), ("eoka", eoka.as_slice())],
            vec![
                ("eoka", eoka.as_slice()),
                ("eoka-mcp", mcp.as_slice()),
                ("extra", b"x".as_slice()),
            ],
            vec![("bin/eoka", eoka.as_slice())],
        ] {
            let error = extract_binaries(&archive(&entries)).unwrap_err();
            assert!(error.contains("unexpected entry"), "{error}");
        }
        for (entries, missing) in [
            (vec![("eoka", eoka.as_slice())], "eoka-mcp"),
            (vec![("eoka-mcp", mcp.as_slice())], "eoka"),
        ] {
            let error = extract_binaries(&archive(&entries)).unwrap_err();
            assert!(error.ends_with(&format!("contain {missing}")), "{error}");
        }
        assert!(extract_binaries(&archive(&[])).is_err());
        assert!(extract_binaries(b"not a tarball").is_err());
    }

    fn directory_names(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn install_replaces_both_binaries_only_when_both_report_the_expected_version() {
        let directory = tempfile::tempdir().unwrap();
        let dest = directory.path().join("eoka");
        let mcp = directory.path().join("eoka-mcp");
        std::fs::write(&dest, "old").unwrap();
        std::fs::write(&mcp, "old").unwrap();

        for (binaries, wrong) in [
            (
                [script("eoka-mcp", "9.9.9"), script("eoka", "1.2.3")],
                "eoka-mcp 9.9.9",
            ),
            (
                [script("eoka-mcp", "1.2.3"), script("eoka", "9.9.9")],
                "eoka 9.9.9",
            ),
            (
                [script("eoka", "1.2.3"), script("eoka", "1.2.3")],
                "eoka 1.2.3",
            ),
        ] {
            let error = install(&binaries, &dest, Version(1, 2, 3)).unwrap_err();
            assert!(error.contains(&format!("reports '{wrong}'")), "{error}");
            assert_eq!(std::fs::read(&dest).unwrap(), b"old");
            assert_eq!(std::fs::read(&mcp).unwrap(), b"old");
            assert_eq!(directory_names(directory.path()), ["eoka", "eoka-mcp"]);
        }

        install(&release("1.2.3"), &dest, Version(1, 2, 3)).unwrap();
        assert_eq!(probe_version(&dest).unwrap(), "eoka 1.2.3");
        assert_eq!(probe_version(&mcp).unwrap(), "eoka-mcp 1.2.3");
        assert_eq!(
            directory_names(directory.path()),
            ["eoka", "eoka-mcp"],
            "staging files must not be left behind"
        );
    }

    #[test]
    fn install_adds_eoka_mcp_beside_an_eoka_that_had_none() {
        let directory = tempfile::tempdir().unwrap();
        let dest = directory.path().join("eoka");
        std::fs::write(&dest, "old").unwrap();
        install(&release("1.2.3"), &dest, Version(1, 2, 3)).unwrap();
        assert_eq!(
            probe_version(&directory.path().join("eoka-mcp")).unwrap(),
            "eoka-mcp 1.2.3"
        );
    }

    #[test]
    fn path_shadow_reports_an_earlier_eoka() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let dest = dunce::canonicalize(second.path()).unwrap().join("eoka");
        std::fs::write(&dest, "new").unwrap();
        let path = std::env::join_paths([first.path(), second.path()]).unwrap();
        assert_eq!(path_shadow(&dest, Some(&path)), None);
        std::fs::write(first.path().join("eoka"), "old").unwrap();
        assert_eq!(
            path_shadow(&dest, Some(&path)),
            Some(first.path().join("eoka"))
        );
        assert_eq!(path_shadow(&dest, None), None);
    }

    #[test]
    fn summary_names_the_next_step() {
        let mut data = json!({"current": "0.9.0", "latest": "0.10.3", "update_available": true, "updated": false, "stale_daemons": [], "path_shadowed_by": null});
        assert!(summary(&data).contains("Run: eoka update"));
        data["updated"] = json!(true);
        data["path"] = json!("/bin/eoka");
        data["stale_daemons"] =
            json!([{"session": "work", "daemon_version": "0.9.0", "killed": false}]);
        let text = summary(&data);
        assert!(text.contains("Updated eoka 0.9.0 -> 0.10.3"), "{text}");
        assert!(text.contains("eoka --session 'work' kill"), "{text}");
        assert!(!text.contains("skill"), "{text}");
        data["skill"] = json!({"text": "Updated the agent skill at /home/me/.agents/skills/eoka"});
        let text = summary(&data);
        assert!(
            text.ends_with("\nUpdated the agent skill at /home/me/.agents/skills/eoka"),
            "{text}"
        );
    }

    fn installed_binary(directory: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = directory.join("eoka");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn the_installed_binary_refreshes_the_skill_and_its_words_are_reported() {
        let directory = tempfile::tempdir().unwrap();
        let arguments = directory.path().join("arguments");
        let binary = installed_binary(
            directory.path(),
            &format!(
                "echo \"$@\" > '{}'\necho '{{\"ok\":true,\"data\":{{\"text\":\"Updated the agent skill at /skills/eoka\",\"copies\":[{{\"status\":\"updated\"}}]}}}}'",
                arguments.display()
            ),
        );
        let skill = refresh_skill_with(&binary);
        assert_eq!(skill["text"], "Updated the agent skill at /skills/eoka");
        assert_eq!(skill["copies"][0]["status"], "updated");
        assert_eq!(
            std::fs::read_to_string(&arguments).unwrap().trim(),
            "--json skill refresh"
        );
    }

    #[test]
    fn a_failed_or_unsupported_skill_refresh_does_not_fail_the_update() {
        let directory = tempfile::tempdir().unwrap();
        let failing = installed_binary(
            directory.path(),
            "echo '{\"ok\":false,\"error\":\"Could not update the agent skill at /skills/eoka: read-only\"}'\nexit 1",
        );
        assert_eq!(
            refresh_skill_with(&failing)["text"],
            "Could not update the agent skill at /skills/eoka: read-only"
        );

        for unsupported in [
            "echo \"error: unrecognized subcommand 'skill'\" >&2\nexit 2",
            "echo '{\"ok\":true,\"data\":{}}'",
        ] {
            let binary = installed_binary(directory.path(), unsupported);
            let text = refresh_skill_with(&binary)["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(text.contains("npx skills add"), "{text}");
        }
        let missing = refresh_skill_with(&directory.path().join("absent"));
        assert!(missing["text"].as_str().unwrap().contains("npx skills add"));
    }
}
