use fs2::FileExt;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn default_profile_dir() -> Option<PathBuf> {
    let root_var = if cfg!(target_os = "windows") {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    let root = PathBuf::from(std::env::var_os(root_var)?);
    default_profile_dir_in(&root, std::env::consts::OS)
}

fn default_profile_dir_in(root: &Path, platform: &str) -> Option<PathBuf> {
    let candidates: &[&str] = match platform {
        "linux" => &[
            ".config/google-chrome",
            ".config/chromium",
            ".config/microsoft-edge",
            ".var/app/com.google.Chrome/config/google-chrome",
        ],
        "macos" => &[
            "Library/Application Support/Google/Chrome",
            "Library/Application Support/Chromium",
            "Library/Application Support/Microsoft Edge",
        ],
        "windows" => return Some(root.join("Google").join("Chrome").join("User Data")),
        _ => return None,
    };
    candidates
        .iter()
        .map(|candidate| root.join(candidate))
        .find(|path| path.exists())
}

const CLONE_PREFIX: &str = "eoka-profile-clone-";
const OWNER_FILE: &str = ".eoka-owner";
const OWNER_FILE_BEFORE_LOCK: &str = ".eoka-owner.new";
const REMOVING_SUFFIX: &str = ".removing";
const UNOWNED_GRACE: Duration = Duration::from_hours(1);
const SPARE_ROOM_FOR_LAUNCH: u64 = 1 << 30;
const MOST_CLONES_REMOVED_LATER: usize = 4;

pub struct ClonedProfile {
    path: PathBuf,
    owner: Option<File>,
    abandoned: Vec<PathBuf>,
}

impl ClonedProfile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn remove_abandoned_clones_in_background(&mut self) {
        remove_clones_in_background(std::mem::take(&mut self.abandoned));
    }
}

impl Drop for ClonedProfile {
    fn drop(&mut self) {
        drop(self.owner.take());
        let _ = remove_clone(&self.path);
    }
}

pub fn clone_profile_dir(src: &Path) -> io::Result<ClonedProfile> {
    clone_profile_dir_in(&std::env::temp_dir(), src, SPARE_ROOM_FOR_LAUNCH)
}

fn clone_profile_dir_in(root: &Path, src: &Path, spare_room: u64) -> io::Result<ClonedProfile> {
    let mut room = Room::new(root);
    let mut clone = copy_profile(&mut room, src)?;
    let has_spare_room = fs2::available_space(root).is_ok_and(|free| free >= spare_room);
    let mut overdue = abandoned_clones(root);
    clone.abandoned = overdue.split_off(if has_spare_room {
        overdue.len().saturating_sub(MOST_CLONES_REMOVED_LATER)
    } else {
        overdue.len()
    });
    remove_clones(&overdue);
    Ok(clone)
}

fn copy_profile(room: &mut Room, src: &Path) -> io::Result<ClonedProfile> {
    let path = room
        .root
        .join(format!("{CLONE_PREFIX}{}", uuid::Uuid::new_v4()));
    #[cfg_attr(
        not(unix),
        expect(unused_mut, reason = "only Unix sets a directory mode")
    )]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    room.retry_when_full(|| builder.create(&path))?;
    let mut clone = ClonedProfile {
        path,
        owner: None,
        abandoned: Vec::new(),
    };
    clone.owner = Some(room.retry_when_full(|| lock_owner_file(clone.path()))?);
    copy_recursive(room, src, clone.path())?;
    Ok(clone)
}

fn lock_owner_file(clone: &Path) -> io::Result<File> {
    let unlocked = clone.join(OWNER_FILE_BEFORE_LOCK);
    let owner = File::create(&unlocked)?;
    FileExt::try_lock_exclusive(&owner)?;
    fs::rename(&unlocked, clone.join(OWNER_FILE))?;
    Ok(owner)
}

struct Room<'a> {
    root: &'a Path,
    reclaimed: bool,
}

impl<'a> Room<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            reclaimed: false,
        }
    }

    fn retry_when_full<T>(
        &mut self,
        mut operation: impl FnMut() -> io::Result<T>,
    ) -> io::Result<T> {
        match operation() {
            Err(error)
                if !self.reclaimed
                    && matches!(
                        error.kind(),
                        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
                    ) =>
            {
                self.reclaimed = true;
                remove_clones(&abandoned_clones(self.root));
                operation()
            }
            result => result,
        }
    }
}

fn abandoned_clones(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut clones: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            let is_clone = entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(CLONE_PREFIX));
            let is_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
            is_clone && is_directory && is_abandoned(&entry.path())
        })
        .map(|entry| entry.path())
        .collect();
    clones.sort_by_key(|clone| !removal_started(clone));
    clones
}

fn remove_clones(clones: &[PathBuf]) {
    for clone in clones {
        let _ = remove_clone(clone);
    }
}

fn remove_clones_in_background(clones: Vec<PathBuf>) {
    if clones.is_empty() {
        return;
    }
    let clones = std::sync::Arc::new(clones);
    let owned_by_thread = clones.clone();
    let spawned = std::thread::Builder::new()
        .name("eoka-clone-sweep".into())
        .spawn(move || remove_clones(&owned_by_thread));
    if spawned.is_err() {
        remove_clones(&clones);
    }
}

fn is_abandoned(clone: &Path) -> bool {
    if removal_started(clone) {
        return true;
    }
    match File::open(clone.join(OWNER_FILE)) {
        Ok(owner) => FileExt::try_lock_shared(&owner).is_ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::metadata(clone)
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > UNOWNED_GRACE)),
        Err(_) => false,
    }
}

fn removal_started(clone: &Path) -> bool {
    clone
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.ends_with(REMOVING_SUFFIX))
}

fn remove_clone(clone: &Path) -> io::Result<()> {
    if removal_started(clone) {
        return fs::remove_dir_all(clone);
    }
    let mut removing = clone.as_os_str().to_owned();
    removing.push(REMOVING_SUFFIX);
    match fs::rename(clone, &removing) {
        Ok(()) => fs::remove_dir_all(removing),
        Err(_) => fs::remove_dir_all(clone),
    }
}

fn should_skip(name: &str) -> bool {
    matches!(
        name,
        "SingletonSocket"
            | "SingletonCookie"
            | "SingletonLock"
            | "Crashpad"
            | "Crash Reports"
            | "GrShaderCache"
            | "ShaderCache"
            | "GraphiteDawnCache"
            | "component_crx_cache"
            | "Service Worker"
            | "Code Cache"
            | "CacheStorage"
            | "Cache"
            | "Extension Rules"
            | "Extension State"
            | OWNER_FILE
    )
}

fn copy_recursive(room: &mut Room, src: &Path, dst: &Path) -> io::Result<()> {
    if !src.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if should_skip(&name_str) {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        let ft = entry.file_type()?;
        if ft.is_dir() {
            room.retry_when_full(|| fs::create_dir_all(&to))?;
            copy_recursive(room, &from, &to)?;
        } else if ft.is_file() {
            if let Err(e) = room.retry_when_full(|| fs::copy(&from, &to)) {
                eprintln!("[eoka] skipping {}: {}", from.display(), e);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn temp_root(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("eoka-profile-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    #[cfg(unix)]
    fn clone_is_owner_only() {
        let src = temp_root("src");
        let profile = src.join("google-chrome");
        fs::create_dir_all(profile.join("Default")).unwrap();
        fs::write(profile.join("Default").join("Cookies"), "cookie-bytes").unwrap();

        let clone = clone_profile_dir(&profile).unwrap();
        let dst = clone.path().to_path_buf();
        let mode = fs::metadata(&dst).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode, 0o700,
            "clone dir holds the cookie store: must be 0700"
        );
        assert!(dst.join("Default").join("Cookies").exists());
        drop(clone);
        assert!(!dst.exists(), "clone must be removed when it is dropped");
        fs::remove_dir_all(&src).unwrap();
    }

    fn source_in(root: &Path) -> PathBuf {
        let src = root.join("source");
        fs::create_dir_all(src.join("Default")).unwrap();
        fs::write(src.join("Default").join("Cookies"), "cookie-bytes").unwrap();
        src
    }

    fn abandoned_clone(root: &Path, src: &Path) -> PathBuf {
        let clone = copy_profile(&mut Room::new(root), src).unwrap();
        let mut killed = std::mem::ManuallyDrop::new(clone);
        drop(killed.owner.take());
        killed.path().to_path_buf()
    }

    fn wait_until_none_are_abandoned(root: &Path) {
        let deadline = std::time::Instant::now() + Duration::from_mins(1);
        while !abandoned_clones(root).is_empty() {
            assert!(
                std::time::Instant::now() < deadline,
                "abandoned clones were never removed"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_new_clone_removes_clones_whose_owner_is_gone() {
        let root = temp_root("abandoned");
        let src = source_in(&root);
        let live = clone_profile_dir_in(&root, &src, 0).unwrap();
        let abandoned = abandoned_clone(&root, &src);
        let mut next = clone_profile_dir_in(&root, &src, 0).unwrap();
        assert!(
            abandoned.join("Default").join("Cookies").exists(),
            "the launch must not wait for a removal"
        );
        next.remove_abandoned_clones_in_background();
        wait_until_none_are_abandoned(&root);
        assert!(!abandoned.exists());
        assert!(live.path().join("Default").join("Cookies").exists());
        assert!(next.path().join("Default").join("Cookies").exists());
        drop((live, next));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn only_abandoned_clones_are_removed() {
        let root = temp_root("sweep");
        let src = source_in(&root);
        let live = copy_profile(&mut Room::new(&root), &src).unwrap();
        let abandoned = abandoned_clone(&root, &src);
        let starting = root.join(format!("{CLONE_PREFIX}starting"));
        fs::create_dir_all(&starting).unwrap();
        File::create(starting.join(OWNER_FILE_BEFORE_LOCK)).unwrap();
        let unrelated = root.join("eoka-other.removing");
        fs::create_dir_all(&unrelated).unwrap();

        remove_clones(&abandoned_clones(&root));

        assert!(!abandoned.exists());
        assert!(live.path().join("Default").join("Cookies").exists());
        assert!(starting.exists(), "a clone without a lock may be starting");
        assert!(unrelated.exists());
        drop(live);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_nearly_full_disk_is_cleaned_before_the_launch() {
        let root = temp_root("nearly-full");
        let src = source_in(&root);
        let abandoned = abandoned_clone(&root, &src);
        let clone = clone_profile_dir_in(&root, &src, u64::MAX).unwrap();
        assert!(!abandoned.exists());
        drop(clone);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_full_disk_reclaims_abandoned_clones_once_and_retries() {
        let root = temp_root("full");
        let src = source_in(&root);
        let abandoned = abandoned_clone(&root, &src);
        let mut room = Room::new(&root);
        let mut attempts = 0;
        room.retry_when_full(|| {
            attempts += 1;
            if abandoned.exists() {
                Err(io::Error::from(io::ErrorKind::StorageFull))
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(attempts, 2);

        attempts = 0;
        let still_full = room.retry_when_full(|| {
            attempts += 1;
            Err::<(), _>(io::Error::from(io::ErrorKind::StorageFull))
        });
        assert_eq!(still_full.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(attempts, 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_removal_that_was_cut_short_is_finished_by_the_next_one() {
        let root = temp_root("cut-short");
        let half_removed = root.join(format!("{CLONE_PREFIX}dead{REMOVING_SUFFIX}"));
        fs::create_dir_all(half_removed.join("Default")).unwrap();
        fs::write(half_removed.join("Default").join("Cookies"), "left").unwrap();
        remove_clones(&abandoned_clones(&root));
        assert!(!half_removed.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn repeated_crashes_leave_a_bounded_number_of_clones() {
        let root = temp_root("bounded");
        let src = source_in(&root);
        for _ in 0..MOST_CLONES_REMOVED_LATER * 2 {
            abandoned_clone(&root, &src);
        }
        let interrupted = root.join(format!("{CLONE_PREFIX}dead{REMOVING_SUFFIX}"));
        fs::create_dir_all(&interrupted).unwrap();
        let clone = clone_profile_dir_in(&root, &src, 0).unwrap();
        assert_eq!(abandoned_clones(&root).len(), MOST_CLONES_REMOVED_LATER);
        assert!(!interrupted.exists(), "a started removal is finished first");
        drop(clone);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_sweep_never_takes_a_clone_that_is_being_created() {
        let root = temp_root("race");
        let src = source_in(&root);
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    remove_clones(&abandoned_clones(&root));
                }
            });
            let intact = (0..500).all(|_| {
                copy_profile(&mut Room::new(&root), &src)
                    .is_ok_and(|clone| clone.path().join("Default").join("Cookies").exists())
            });
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            assert!(intact, "a sweep removed a live clone");
        });
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_profile_dir_finds_flatpak_chrome() {
        let root = temp_root("flatpak");
        let flatpak = root.join(".var/app/com.google.Chrome/config/google-chrome");
        fs::create_dir_all(&flatpak).unwrap();
        assert_eq!(default_profile_dir_in(&root, "linux"), Some(flatpak));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_profile_dir_finds_plain_chrome_before_flatpak() {
        let root = temp_root("both");
        let plain = root.join(".config/google-chrome");
        let flatpak = root.join(".var/app/com.google.Chrome/config/google-chrome");
        fs::create_dir_all(&plain).unwrap();
        fs::create_dir_all(&flatpak).unwrap();
        assert_eq!(default_profile_dir_in(&root, "linux"), Some(plain));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_profile_dir_preserves_macos_precedence() {
        let root = temp_root("macos");
        for candidate in [
            "Library/Application Support/Microsoft Edge",
            "Library/Application Support/Chromium",
            "Library/Application Support/Google/Chrome",
        ] {
            let profile = root.join(candidate);
            fs::create_dir_all(&profile).unwrap();
            assert_eq!(default_profile_dir_in(&root, "macos"), Some(profile));
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_profile_dir_uses_windows_local_app_data() {
        let root = Path::new("local-app-data");
        assert_eq!(
            default_profile_dir_in(root, "windows"),
            Some(root.join("Google").join("Chrome").join("User Data"))
        );
    }

    #[test]
    fn default_profile_dir_none_without_profiles() {
        let root = temp_root("empty");
        for platform in ["linux", "macos", "unsupported"] {
            assert_eq!(default_profile_dir_in(&root, platform), None);
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
