use fs2::FileExt;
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
const UNOWNED_GRACE: Duration = Duration::from_hours(1);

pub struct ClonedProfile {
    path: PathBuf,
    owner: Option<File>,
}

impl ClonedProfile {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ClonedProfile {
    fn drop(&mut self) {
        drop(self.owner.take());
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn clone_profile_dir(src: &Path) -> io::Result<ClonedProfile> {
    clone_profile_dir_in(&std::env::temp_dir(), src)
}

fn clone_profile_dir_in(root: &Path, src: &Path) -> io::Result<ClonedProfile> {
    remove_abandoned_clones(root);
    let path = root.join(format!("{CLONE_PREFIX}{}", uuid::Uuid::new_v4()));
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
    builder.create(&path)?;
    let mut clone = ClonedProfile { path, owner: None };
    let owner = File::create(clone.path.join(OWNER_FILE))?;
    owner.try_lock_exclusive()?;
    clone.owner = Some(owner);
    copy_recursive(src, clone.path())?;
    Ok(clone)
}

fn remove_abandoned_clones(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let is_clone = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(CLONE_PREFIX));
        let is_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_clone && is_directory && is_abandoned(&entry.path()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn is_abandoned(clone: &Path) -> bool {
    match File::open(clone.join(OWNER_FILE)) {
        Ok(owner) => owner.try_lock_exclusive().is_ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::metadata(clone)
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > UNOWNED_GRACE)),
        Err(_) => false,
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

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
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
            fs::create_dir_all(&to)?;
            copy_recursive(&from, &to)?;
        } else if ft.is_file() {
            if let Err(e) = fs::copy(&from, &to) {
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

    #[test]
    fn a_new_clone_removes_clones_whose_owner_is_gone() {
        let root = temp_root("abandoned");
        let src = root.join("source");
        fs::create_dir_all(src.join("Default")).unwrap();
        let live = clone_profile_dir_in(&root, &src).unwrap();
        let abandoned = clone_profile_dir_in(&root, &src).unwrap();
        let abandoned_path = abandoned.path().to_path_buf();
        let mut forgotten = std::mem::ManuallyDrop::new(abandoned);
        drop(forgotten.owner.take());
        let unowned = root.join(format!("{CLONE_PREFIX}recent"));
        fs::create_dir_all(&unowned).unwrap();
        let unrelated = root.join("eoka-other");
        fs::create_dir_all(&unrelated).unwrap();

        let next = clone_profile_dir_in(&root, &src).unwrap();

        assert!(!abandoned_path.exists());
        assert!(live.path().exists());
        assert!(unowned.exists(), "an unowned clone may still be starting");
        assert!(unrelated.exists());
        drop((live, next));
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
