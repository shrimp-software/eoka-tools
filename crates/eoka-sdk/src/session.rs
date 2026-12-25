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

pub fn log_path(session: &str) -> PathBuf {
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
    file: File,
    #[cfg(unix)]
    path: PathBuf,
}

impl DaemonLock {
    pub fn release(self, session: &str) {
        let _ = std::fs::remove_file(log_path(session));
        #[cfg(unix)]
        let _ = std::fs::remove_file(&self.path);
        drop(self.file);
    }
}

pub fn acquire_daemon_lock(session: &str) -> io::Result<DaemonLock> {
    ensure_runtime_dir()?;
    lock_at(&lock_path(session)).and_then(|lock| {
        lock.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Session {session} already has a running daemon"),
            )
        })
    })
}

fn lock_at(path: &Path) -> io::Result<Option<DaemonLock>> {
    loop {
        let file = private_file_options()
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)?;
        match file.try_lock() {
            Ok(()) if still_named(&file, path)? => {
                return Ok(Some(DaemonLock {
                    file,
                    #[cfg(unix)]
                    path: path.to_path_buf(),
                }))
            }
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(error)) => return Err(error),
        }
    }
}

#[cfg(unix)]
fn still_named(file: &File, path: &Path) -> io::Result<bool> {
    let held = file.metadata()?;
    Ok(std::fs::symlink_metadata(path)
        .is_ok_and(|named| named.dev() == held.dev() && named.ino() == held.ino()))
}

#[cfg(windows)]
fn still_named(_file: &File, _path: &Path) -> io::Result<bool> {
    Ok(true)
}

const STALE_SESSION_FILES: std::time::Duration = std::time::Duration::from_hours(24);

pub fn remove_stale_sessions() {
    if ensure_runtime_dir().is_ok() {
        remove_stale_sessions_in(&runtime_dir(), STALE_SESSION_FILES);
    }
}

fn remove_stale_sessions_in(directory: &Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let locks: Vec<PathBuf> = entries
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "lock")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("eoka-"))
        })
        .collect();
    for lock in locks {
        let files = ["log", "sock", "pid"].map(|extension| lock.with_extension(extension));
        let untouched = std::iter::once(&lock).chain(&files).all(|path| {
            std::fs::symlink_metadata(path)
                .and_then(|metadata| metadata.modified())
                .map_or(true, |modified| {
                    modified.elapsed().is_ok_and(|elapsed| elapsed > age)
                })
        });
        if !untouched {
            continue;
        }
        if let Ok(Some(held)) = lock_at(&lock) {
            for path in &files {
                let _ = std::fs::remove_file(path);
            }
            #[cfg(unix)]
            let _ = std::fs::remove_file(&held.path);
            drop(held);
        }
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

    #[test]
    fn releasing_a_session_removes_its_lock_and_log() {
        let session = format!("release-test-{}", uuid::Uuid::new_v4());
        let lock = acquire_daemon_lock(&session).unwrap();
        drop(open_daemon_log(&session).unwrap());
        lock.release(&session);
        assert!(!log_path(&session).exists());
        #[cfg(unix)]
        assert!(!lock_path(&session).exists());
    }

    #[test]
    fn stale_sessions_lose_their_files_unless_a_daemon_holds_them() {
        let directory =
            std::env::temp_dir().join(format!("eoka-stale-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let held = lock_at(&directory.join("eoka-live.lock")).unwrap().unwrap();
        std::fs::write(directory.join("eoka-live.log"), "running").unwrap();
        drop(lock_at(&directory.join("eoka-gone.lock")).unwrap().unwrap());
        std::fs::write(directory.join("eoka-gone.log"), "crashed").unwrap();
        std::fs::write(directory.join("eoka-gone.pid"), "1").unwrap();
        std::fs::write(directory.join("notes.log"), "unrelated").unwrap();

        remove_stale_sessions_in(&directory, std::time::Duration::from_hours(1));
        assert!(
            directory.join("eoka-gone.log").exists(),
            "recent crash logs stay"
        );

        remove_stale_sessions_in(&directory, std::time::Duration::ZERO);
        let mut left: Vec<String> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        #[cfg(unix)]
        assert_eq!(left, ["eoka-live.lock", "eoka-live.log", "notes.log"]);
        #[cfg(windows)]
        assert_eq!(
            left,
            [
                "eoka-gone.lock",
                "eoka-live.lock",
                "eoka-live.log",
                "notes.log"
            ]
        );
        drop(held);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_lock_whose_file_was_replaced_is_not_held() {
        let directory =
            std::env::temp_dir().join(format!("eoka-replaced-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("eoka-x.lock");
        let first = lock_at(&path).unwrap().unwrap();
        #[cfg(unix)]
        {
            std::fs::remove_file(&path).unwrap();
            let second = lock_at(&path).unwrap().unwrap();
            assert!(lock_at(&path).unwrap().is_none());
            drop(second);
        }
        drop(first);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
