use futures_util::future::BoxFuture;
use std::future::IntoFuture;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eoka::{Browser, BrowserConfig};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::ServerError;
use crate::saved_state::write_private_atomic;
use eoka_protocol::DetailCode;

pub const HOST_FLAG: &str = "--chrome-host";
static HOST_PROGRAM: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
const IDLE_EXIT: Duration = Duration::from_secs(30);
const IDLE_POLL: Duration = Duration::from_secs(2);
const HOST_START: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flavor {
    pub headless: bool,
    pub stealth: bool,
    pub sandbox: bool,
    pub patch_binary: bool,
    pub chrome_path: Option<PathBuf>,
    pub extra_args: Vec<String>,
}

impl Flavor {
    fn host_config(&self) -> BrowserConfig {
        let mut config = BrowserConfig::default();
        config.launch.headless = self.headless;
        config.launch.sandbox = self.sandbox;
        config.launch.patch_binary = self.patch_binary && self.stealth;
        config.launch.chrome_path.clone_from(&self.chrome_path);
        config.launch.extra_args.clone_from(&self.extra_args);
        config
            .launch
            .extra_args
            .push("--remote-debugging-port=0".to_owned());
        if !self.stealth {
            config.mode = eoka::Mode::Plain;
        }
        config
    }

    fn key(&self) -> String {
        let digest = Sha256::digest(serde_json::to_vec(self).unwrap_or_default());
        digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
    }

    fn directory(&self) -> Result<PathBuf, ServerError> {
        let base = crate::operations::store::state_directory()
            .map_err(|error| internal(&error))?
            .join("chrome");
        let directory = base.join(self.key());
        private_directory(&base)?;
        private_directory(&directory)?;
        Ok(directory)
    }
}

fn internal(error: &dyn std::fmt::Display) -> ServerError {
    ServerError::coded(DetailCode::LaunchFailed, format!("Shared Chrome: {error}"))
}

fn private_directory(path: &Path) -> Result<(), ServerError> {
    crate::file_policy::create_private_dir(path)?;
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(internal(&format!("{} is not a directory", path.display())));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub struct HostLock(std::fs::File);

impl HostLock {
    async fn acquire(directory: &Path) -> Result<Self, ServerError> {
        let path = directory.join("lock");
        let file = tokio::task::spawn_blocking(move || {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            file.lock_exclusive()?;
            Ok::<_, std::io::Error>(file)
        })
        .await
        .map_err(|error| internal(&error))??;
        Ok(Self(file))
    }
}

impl Drop for HostLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

pub struct Connection {
    pub browser: Browser,
    pub endpoint: String,
    pub lock: HostLock,
}

pub async fn aligned_to_host_exit(endpoint: &str, cdp_timeout: Duration) -> Option<Browser> {
    let mut stealth = eoka::Stealth::default();
    stealth.timezone = eoka::Timezone::GeoAligned;
    let connect = Browser::connect(endpoint)
        .cdp_timeout(cdp_timeout)
        .stealth(stealth, eoka::Viewport::default());
    let lookup_that_closes_its_tab_when_abandoned = tokio::spawn(connect.into_future());
    let looked_up =
        tokio::time::timeout(CONNECT_TIMEOUT, lookup_that_closes_its_tab_when_abandoned);
    looked_up.await.ok()?.ok()?.ok()
}

pub async fn connect(
    flavor: &Flavor,
    stealth: Option<eoka::Stealth>,
    cdp_timeout: Duration,
) -> Result<Connection, ServerError> {
    let directory = flavor.directory()?;
    let lock = HostLock::acquire(&directory).await?;
    let endpoint_path = directory.join("endpoint");
    if let Ok(endpoint) = std::fs::read_to_string(&endpoint_path) {
        if let Ok(browser) = connect_to(endpoint.trim(), stealth.clone(), cdp_timeout).await {
            return Ok(Connection {
                browser,
                endpoint,
                lock,
            });
        }
        let _ = std::fs::remove_file(&endpoint_path);
    }
    let mut host = start_host(flavor, &directory)?;
    let deadline = Instant::now() + HOST_START;
    let endpoint = loop {
        if let Ok(endpoint) = std::fs::read_to_string(&endpoint_path) {
            break endpoint;
        }
        let exited = host.try_wait()?.is_some();
        if exited || Instant::now() > deadline {
            if !exited {
                let _ = host.kill();
            }
            let log = std::fs::read_to_string(directory.join("host.log")).unwrap_or_default();
            return Err(ServerError::coded(
                DetailCode::LaunchFailed,
                format!(
                    "Shared Chrome did not start: {}",
                    log.lines().last().unwrap_or("no output")
                ),
            ));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    std::thread::spawn(move || host.wait());
    let browser = connect_to(endpoint.trim(), stealth, cdp_timeout).await?;
    Ok(Connection {
        browser,
        endpoint,
        lock,
    })
}

async fn connect_to(
    endpoint: &str,
    stealth: Option<eoka::Stealth>,
    cdp_timeout: Duration,
) -> Result<Browser, ServerError> {
    let mut connect = Browser::connect(endpoint).cdp_timeout(cdp_timeout);
    if let Some(stealth) = stealth {
        connect = connect.stealth(stealth, eoka::Viewport::default());
    }
    match tokio::time::timeout(CONNECT_TIMEOUT, connect).await {
        Ok(result) => Ok(result?),
        Err(_) => Err(internal(&"Chrome did not answer")),
    }
}

fn start_host(flavor: &Flavor, directory: &Path) -> Result<std::process::Child, ServerError> {
    let flavor_json = serde_json::to_string(flavor).map_err(|error| internal(&error))?;
    write_private_atomic(&directory.join("flavor.json"), flavor_json.as_bytes())?;
    let log = std::fs::File::create(directory.join("host.log"))?;
    let program = HOST_PROGRAM
        .get()
        .ok_or_else(|| internal(&"no program to host it"))?;
    let mut command = std::process::Command::new(program);
    command
        .arg(HOST_FLAG)
        .arg(directory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(log);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    Ok(command.spawn()?)
}

pub fn host_from(program: PathBuf) {
    let _ = HOST_PROGRAM.set(program);
}

pub fn enabled() -> bool {
    HOST_PROGRAM.get().is_some()
}

pub fn host_directory_argument() -> Option<PathBuf> {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next()? != HOST_FLAG {
        return None;
    }
    arguments.next().map(PathBuf::from)
}

pub fn run_host(directory: &Path) -> BoxFuture<'_, anyhow::Result<()>> {
    Box::pin(async move {
        let flavor: Flavor =
            serde_json::from_str(&std::fs::read_to_string(directory.join("flavor.json"))?)?;
        let browser = Browser::launch().config(flavor.host_config()).await?;
        let endpoint = browser
            .endpoint()
            .ok_or_else(|| anyhow::anyhow!("launched Chrome has no DevTools endpoint"))?
            .to_owned();
        let endpoint_path = directory.join("endpoint");
        write_private_atomic(&endpoint_path, endpoint.as_bytes())?;
        eprintln!("[eoka] shared Chrome ready (pid {})", std::process::id());
        let mut idle_since = None;
        loop {
            tokio::time::sleep(IDLE_POLL).await;
            if !browser.is_connected() {
                withdraw_endpoint(&endpoint_path, &endpoint);
                anyhow::bail!("Chrome exited");
            }
            if is_used(&browser).await? {
                idle_since = None;
                continue;
            }
            if idle_since.get_or_insert_with(Instant::now).elapsed() < IDLE_EXIT {
                continue;
            }
            let lock = HostLock::acquire(directory).await?;
            if tokio::time::timeout(CONNECT_TIMEOUT, is_used(&browser)).await?? {
                idle_since = None;
                continue;
            }
            withdraw_endpoint(&endpoint_path, &endpoint);
            drop(lock);
            eprintln!("[eoka] shared Chrome idle, closing");
            browser.close().await?;
            return Ok(());
        }
    })
}

async fn is_used(browser: &Browser) -> eoka::Result<bool> {
    let contexts = browser.execute(&GetBrowserContexts {}).await?;
    Ok(!contexts.browser_context_ids.is_empty())
}

fn withdraw_endpoint(path: &Path, own: &str) {
    if std::fs::read_to_string(path).is_ok_and(|published| published == own) {
        let _ = std::fs::remove_file(path);
    }
}

#[derive(Serialize)]
struct GetBrowserContexts {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserContexts {
    browser_context_ids: Vec<String>,
}

impl eoka::cdp::Command for GetBrowserContexts {
    const METHOD: &'static str = "Target.getBrowserContexts";
    type Response = BrowserContexts;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flavor() -> Flavor {
        Flavor {
            headless: true,
            stealth: true,
            sandbox: true,
            patch_binary: false,
            chrome_path: None,
            extra_args: Vec::new(),
        }
    }

    #[test]
    fn a_host_withdraws_only_its_own_endpoint() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("endpoint");
        std::fs::write(&path, "ws://newer").unwrap();
        withdraw_endpoint(&path, "ws://older");
        assert!(path.exists());
        withdraw_endpoint(&path, "ws://newer");
        assert!(!path.exists());
    }

    #[test]
    fn each_flavor_has_its_own_chrome() {
        let headed = Flavor {
            headless: false,
            ..flavor()
        };
        assert_eq!(flavor().key(), flavor().key());
        assert_ne!(flavor().key(), headed.key());
    }
}
