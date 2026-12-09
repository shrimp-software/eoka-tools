use std::fs::{File, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[cfg(unix)]
#[expect(unsafe_code, reason = "geteuid has no preconditions")]
fn effective_uid() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn runtime_dir() -> PathBuf {
    if let Some(base) = std::env::var_os("XDG_RUNTIME_DIR").filter(|base| !base.is_empty()) {
        return PathBuf::from(base).join("eoka");
    }
    let base = std::env::var_os("TMPDIR")
        .filter(|base| !base.is_empty())
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    base.join(format!("eoka-{}", effective_uid()))
}

#[cfg(windows)]
fn runtime_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .filter(|base| !base.is_empty())
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("eoka")
        .join("run")
}

pub const MAX_NAME_BYTES: usize = 100;

pub fn check_name(session: &str) -> Result<(), String> {
    let refused = |why: &str| {
        Err(format!(
            "Session name {session:?} {why}. Use up to {MAX_NAME_BYTES} letters, digits, spaces, `.`, `_` or `-`."
        ))
    };
    if session.trim().is_empty() {
        return refused("is empty");
    }
    if session.len() > MAX_NAME_BYTES {
        return refused("is too long");
    }
    if session.starts_with('.') {
        return refused("starts with `.`");
    }
    if session
        .chars()
        .any(|c| !(c.is_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-')))
    {
        return refused("has a character other than a letter, digit, space, `.`, `_` or `-`");
    }
    Ok(())
}

#[cfg(unix)]
pub fn socket_path(session: &str) -> PathBuf {
    runtime_dir().join(format!("eoka-{session}.sock"))
}

#[cfg(windows)]
pub fn socket_path(session: &str) -> PathBuf {
    let owner = runtime_dir()
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    PathBuf::from(format!(r"\\.\pipe\eoka-{owner:016x}-{session}"))
}

pub fn pid_path(session: &str) -> PathBuf {
    runtime_dir().join(format!("eoka-{session}.pid"))
}

fn lock_path(session: &str) -> PathBuf {
    runtime_dir().join(format!("eoka-{session}.lock"))
}

fn log_path(session: &str) -> PathBuf {
    runtime_dir().join(format!("eoka-{session}.log"))
}

pub fn trusted_socket_path(session: &str) -> io::Result<PathBuf> {
    ensure_runtime_dir()?;
    Ok(socket_path(session))
}

pub use eoka_protocol::launch_spec::profile_dir;

pub fn ensure_runtime_dir() -> io::Result<()> {
    secure_private_dir(&runtime_dir())
}

#[cfg(unix)]
fn secure_private_dir(path: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Runtime path {} is not a real directory", path.display()),
        ));
    }
    if metadata.uid() != effective_uid() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "Runtime directory {} belongs to another user",
                path.display()
            ),
        ));
    }
    if metadata.mode() & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(windows)]
fn secure_private_dir(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)?;
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Runtime path {} is not a real directory", path.display()),
        ));
    }
    Ok(())
}

fn private_file_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.create(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    options
}

pub fn write_pid_file(session: &str) -> io::Result<()> {
    ensure_runtime_dir()?;
    let mut file = private_file_options()
        .write(true)
        .truncate(true)
        .open(pid_path(session))?;
    file.write_all(std::process::id().to_string().as_bytes())
}

pub fn open_daemon_log(session: &str) -> io::Result<(File, PathBuf)> {
    ensure_runtime_dir()?;
    let path = log_path(session);
    let file = private_file_options().append(true).open(&path)?;
    Ok((file, path))
}

pub struct DaemonLock {
    _file: File,
}

pub fn acquire_daemon_lock(session: &str) -> io::Result<DaemonLock> {
    ensure_runtime_dir()?;
    let file = private_file_options()
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path(session))?;
    match file.try_lock() {
        Ok(()) => Ok(DaemonLock { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Session {session} already has a running daemon"),
        )),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

#[cfg(unix)]
const SESSION_MARKER: &str = ".sock";
#[cfg(windows)]
const SESSION_MARKER: &str = ".pid";

pub fn list_sessions() -> Vec<String> {
    if ensure_runtime_dir().is_err() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(runtime_dir()) else {
        return Vec::new();
    };
    let mut sessions: Vec<String> = entries
        .filter_map(std::result::Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| {
            name.strip_prefix("eoka-")
                .and_then(|rest| rest.strip_suffix(SESSION_MARKER))
                .map(str::to_owned)
        })
        .collect();
    sessions.sort();
    sessions
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temp_root(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("eoka-session-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn session_names_stay_inside_the_runtime_directory() {
        for good in ["default", "work 2", "a.b_c-d", "Ünïcode"] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        let long = "x".repeat(MAX_NAME_BYTES + 1);
        for bad in [
            "",
            " ",
            "..",
            ".hidden",
            "../evil",
            "a/b",
            r"a\b",
            "a:b",
            "tab\there",
            long.as_str(),
        ] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        let longest = "x".repeat(MAX_NAME_BYTES);
        assert!(check_name(&longest).is_ok());
    }

    #[test]
    fn private_dir_is_created_owner_only_and_tightened() {
        let root = temp_root("mode");
        let dir = root.join("created");
        secure_private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        secure_private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_dir_rejects_a_symlink() {
        let root = temp_root("link");
        let real = root.join("real");
        std::fs::create_dir(&real).unwrap();
        let link = root.join("link");
        symlink(&real, &link).unwrap();
        assert!(secure_private_dir(&link).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_dir_rejects_a_directory_owned_by_another_user() {
        if effective_uid() == 0 {
            return;
        }
        let error = secure_private_dir(Path::new("/usr")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("another user"));
    }

    #[test]
    fn private_files_do_not_follow_symlinks() {
        let root = temp_root("nofollow");
        let victim = root.join("victim");
        std::fs::write(&victim, "IMPORTANT").unwrap();
        let link = root.join("planted");
        symlink(&victim, &link).unwrap();
        assert!(private_file_options()
            .write(true)
            .truncate(true)
            .open(&link)
            .is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "IMPORTANT");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    #[test]
    fn a_session_lock_cannot_be_acquired_twice() {
        let session = format!("lock-test-{}", uuid::Uuid::new_v4());
        let first = acquire_daemon_lock(&session).unwrap();
        let second = acquire_daemon_lock(&session).err().unwrap();
        assert_eq!(second.kind(), std::io::ErrorKind::AlreadyExists);
        drop(first);
        drop(acquire_daemon_lock(&session).unwrap());
        std::fs::remove_file(lock_path(&session)).unwrap();
    }
}
