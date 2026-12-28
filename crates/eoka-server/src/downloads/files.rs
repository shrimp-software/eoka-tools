use super::{failure, seats::Seat};
use eoka_protocol::ErrorDetail;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Destination {
    pub output: PathBuf,
    pub staging: PathBuf,
    named: Option<std::sync::OnceLock<PathBuf>>,
}

impl Destination {
    pub fn at(place: Place, staging: PathBuf) -> Self {
        Self {
            output: place.output,
            staging,
            named: place.named_by_browser.then(std::sync::OnceLock::new),
        }
    }

    pub fn output(&self) -> &Path {
        self.named
            .as_ref()
            .and_then(std::sync::OnceLock::get)
            .unwrap_or(&self.output)
    }

    pub fn name_in_directory(&self, suggested: &str, seat: &mut Seat) -> Option<PathBuf> {
        let named = self.named.as_ref()?;
        Some(
            named
                .get_or_init(|| seat.name_file(&self.output, suggested))
                .clone(),
        )
    }

    #[cfg(all(test, unix))]
    pub fn publish(
        &self,
        guid: &str,
        received: u64,
        total: Option<u64>,
        expected: Option<u64>,
        gate: &Mutex<Publication>,
    ) -> Result<(), ErrorDetail> {
        self.publish_durable(guid, received, total, expected, gate, None)
    }

    pub(super) fn publish_durable(
        &self,
        guid: &str,
        received: u64,
        total: Option<u64>,
        expected: Option<u64>,
        gate: &Mutex<Publication>,
        journal: Option<&super::durable::Journal>,
    ) -> Result<(), ErrorDetail> {
        if !safe_guid(guid) {
            return Err(failure(
                "download_invalid_event",
                "Invalid native download identifier",
            ));
        }
        let path = self.staging.join(guid);
        let (hash, device, inode) = verify(&path, received, total, expected)?;
        if let Some(journal) = journal {
            journal.intent(hash, device, inode).map_err(|_| {
                failure(
                    "download_store_failed",
                    "Could not persist publication intent",
                )
            })?;
        }
        let mut state = crate::sync::lock(gate);
        if *state == Publication::Canceled {
            return Err(failure(
                "download_canceled",
                "Download canceled before publication",
            ));
        }
        crate::file_publication::publish_no_replace(&path, self.output()).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                failure(
                    "download_destination_exists",
                    "Output appeared during transfer; staged file retained",
                )
            } else {
                io_failure(error)
            }
        })?;
        *state = Publication::Publishing;
        drop(state);
        let parent = self
            .output()
            .parent()
            .ok_or_else(|| failure("download_io_error", "Output has no parent directory"))?;
        sync_directory(parent).map_err(io_failure)?;
        let (published_device, published_inode) =
            verify_file(self.output(), received, total, expected, None)?;
        if (device, inode) != (published_device, published_inode) {
            return Err(failure(
                "download_invalid_file",
                "Published file identity changed",
            ));
        }
        if let Some(journal) = journal {
            journal.complete().map_err(|_| {
                failure(
                    "download_store_failed",
                    "Could not persist completed publication",
                )
            })?;
        }
        *crate::sync::lock(gate) = Publication::Published;
        std::fs::remove_file(path).map_err(io_failure)?;
        Ok(())
    }

    pub fn retained_path(&self, guid: Option<&str>) -> Option<String> {
        let guid = guid?;
        std::fs::read_dir(&self.staging)
            .ok()?
            .flatten()
            .any(|file| file.file_name().to_string_lossy().starts_with(guid))
            .then(|| self.staging.to_string_lossy().into_owned())
    }
}

pub(super) fn placement(output: &Path) -> (PathBuf, Option<PathBuf>) {
    let canonical = |path: &Path| dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if names_a_directory(output) {
        return (canonical(output), None);
    }
    let directory = canonical(match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    });
    let file = output.file_name().map(|name| directory.join(name));
    (directory, file)
}

fn names_a_directory(output: &Path) -> bool {
    output.to_string_lossy().ends_with(std::path::is_separator) || output.is_dir()
}

pub(super) struct Place {
    pub output: PathBuf,
    pub directory: PathBuf,
    named_by_browser: bool,
}

impl Place {
    pub fn check(output: &str, expected: Option<u64>) -> Result<Self, ErrorDetail> {
        let path = Path::new(output);
        if names_a_directory(path) {
            let directory = existing_directory(path)?;
            if !directory.is_dir() {
                return Err(failure(
                    "invalid_input",
                    "Output directory is not a directory",
                ));
            }
            ensure_space(&directory, expected.unwrap_or(0))?;
            return Ok(Self {
                output: directory.clone(),
                directory,
                named_by_browser: true,
            });
        }
        let parent = path
            .parent()
            .ok_or_else(|| failure("invalid_input", "Output needs a parent directory"))?;
        let name = path
            .file_name()
            .ok_or_else(|| failure("invalid_input", "Output needs a filename"))?;
        let directory = existing_directory(if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        })?;
        let output = directory.join(name);
        match std::fs::symlink_metadata(&output) {
            Ok(_) => {
                return Err(failure(
                    "download_destination_exists",
                    "Output already exists",
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_failure(error)),
        }
        ensure_space(&directory, expected.unwrap_or(0))?;
        Ok(Self {
            output,
            directory,
            named_by_browser: false,
        })
    }
}

pub(super) fn create_staging(parent: &Path, id: &str) -> Result<PathBuf, ErrorDetail> {
    let staging = parent.join(format!(".eoka-download-{id}"));
    #[cfg_attr(
        not(unix),
        expect(unused_mut, reason = "only Unix sets a directory mode")
    )]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&staging).map_err(io_failure)?;
    Ok(staging)
}

pub(super) fn free_name(
    directory: &Path,
    suggested: &str,
    claimed: impl Fn(&Path) -> bool,
) -> PathBuf {
    let cleaned: String = suggested
        .chars()
        .map(|c| {
            if std::path::is_separator(c) || c.is_control() || c == ':' {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.');
    let name = Path::new(if cleaned.is_empty() {
        "download"
    } else {
        cleaned
    });
    let stem = name
        .file_stem()
        .unwrap_or(name.as_os_str())
        .to_string_lossy()
        .into_owned();
    let extension = name
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()));
    let extension = extension.unwrap_or_default();
    (1..=10_000)
        .map(|n| match n {
            1 => directory.join(format!("{stem}{extension}")),
            n => directory.join(format!("{stem} ({n}){extension}")),
        })
        .find(|candidate| candidate.symlink_metadata().is_err() && !claimed(candidate))
        .unwrap_or_else(|| directory.join(format!("{stem}{extension}")))
}

pub(super) fn verify(
    path: &Path,
    received: u64,
    total: Option<u64>,
    expected: Option<u64>,
) -> Result<(String, u64, u64), ErrorDetail> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let (device, inode) = verify_file(path, received, total, expected, Some(&mut hash))?;
    let digest = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((digest, device, inode))
}

fn verify_file(
    path: &Path,
    received: u64,
    total: Option<u64>,
    expected: Option<u64>,
    mut hash: Option<&mut sha2::Sha256>,
) -> Result<(u64, u64), ErrorDetail> {
    use sha2::Digest;
    use std::io::Read;
    let mut file = open_without_following(path).map_err(io_failure)?;
    let metadata = file.metadata().map_err(io_failure)?;
    if !metadata.is_file()
        || metadata.len() != received
        || total.is_some_and(|n| n != received)
        || expected.is_some_and(|n| n != received)
    {
        return Err(failure(
            "download_size_mismatch",
            "Artifact is not a regular file with the recorded size",
        ));
    }
    let mut buffer = [0u8; 65536];
    let mut read = 0u64;
    loop {
        let n = file.read(&mut buffer).map_err(io_failure)?;
        if n == 0 {
            break;
        }
        if let Some(hash) = hash.as_deref_mut() {
            hash.update(&buffer[..n]);
        }
        read += n as u64;
    }
    if read != received {
        return Err(failure(
            "download_size_mismatch",
            "Artifact changed during verification",
        ));
    }
    sync_read_only(&file).map_err(io_failure)?;
    file_identity(&file).map_err(io_failure)
}

fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(path)
}

pub(super) fn identity(path: &Path) -> std::io::Result<(u64, u64)> {
    file_identity(&open_without_following(path)?)
}

#[cfg(unix)]
fn file_identity(file: &std::fs::File) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn file_identity(file: &std::fs::File) -> std::io::Result<(u64, u64)> {
    let (volume, id) = crate::file_publication::identity(file)?;
    Ok((volume, (id as u64) ^ ((id >> 64) as u64)))
}

#[cfg(unix)]
pub(super) fn sync_directory(directory: &Path) -> std::io::Result<()> {
    std::fs::File::open(directory)?.sync_all()
}

#[cfg(not(unix))]
pub(super) fn sync_directory(directory: &Path) -> std::io::Result<()> {
    std::fs::metadata(directory).map(drop)
}

#[cfg(unix)]
fn sync_read_only(file: &std::fs::File) -> std::io::Result<()> {
    file.sync_all()
}

#[cfg(not(unix))]
fn sync_read_only(_file: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Publication {
    Open,
    Canceled,
    Publishing,
    Published,
}

pub fn safe_guid(guid: &str) -> bool {
    !guid.is_empty()
        && guid.len() <= 128
        && guid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn existing_directory(path: &Path) -> Result<PathBuf, ErrorDetail> {
    dunce::canonicalize(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            failure(
                "invalid_input",
                format!(
                    "Output directory {} does not exist; create it or choose an existing directory",
                    path.display()
                ),
            )
            .hint("Nothing was downloaded. Create the directory, or choose an existing one, then start the download again.")
        } else {
            io_failure(error)
        }
    })
}

pub fn io_failure(error: std::io::Error) -> ErrorDetail {
    failure(
        if matches!(
            error.kind(),
            std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded
        ) {
            "download_no_space"
        } else {
            "download_io_error"
        },
        error.to_string(),
    )
}

#[expect(
    unsafe_code,
    reason = "statvfs fills the buffer it is given before assume_init"
)]
#[cfg(unix)]
pub fn ensure_space(path: &Path, needed: u64) -> Result<(), ErrorDetail> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| failure("invalid_input", "Invalid output path"))?;
    let mut result = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), result.as_mut_ptr()) } != 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    let result = unsafe { result.assume_init() };
    let available = u128::from(result.f_bavail) * u128::from(result.f_frsize);
    if available < u128::from(needed.max(1024 * 1024)) {
        return Err(failure(
            "download_no_space",
            "Insufficient free space on destination filesystem",
        ));
    }
    Ok(())
}

#[expect(
    unsafe_code,
    reason = "GetDiskFreeSpaceExW writes one u64 through the pointer it is given"
)]
#[cfg(windows)]
pub fn ensure_space(path: &Path, needed: u64) -> Result<(), ErrorDetail> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available_to_caller: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    if wide[..wide.len() - 1].contains(&0) {
        return Err(failure("invalid_input", "Invalid output path"));
    }
    let mut available = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &raw mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io_failure(std::io::Error::last_os_error()));
    }
    if available < needed.max(1024 * 1024) {
        return Err(failure(
            "download_no_space",
            "Insufficient free space on destination filesystem",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    impl Destination {
        fn prepare(output: &str, id: &str, expected: Option<u64>) -> Result<Self, ErrorDetail> {
            let place = Place::check(output, expected)?;
            let staging = create_staging(&place.directory, id)?;
            Ok(Self::at(place, staging))
        }
    }

    #[cfg(unix)]
    fn seat(directory: &Path) -> Seat {
        crate::downloads::seats::Seats::default()
            .take(directory.to_str().unwrap(), false)
            .unwrap()
    }

    #[test]
    fn capacity_errors_without_os_errno_keep_the_no_space_code() {
        use std::io::{Error, ErrorKind};

        for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
            assert_eq!(io_failure(Error::from(kind)).code, "download_no_space");
        }
        assert_eq!(
            io_failure(Error::from(ErrorKind::PermissionDenied)).code,
            "download_io_error"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_output_takes_the_suggested_name_without_replacing_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("report.csv"), b"old").unwrap();
        let destination =
            Destination::prepare(&format!("{}/", root.path().display()), "test", None).unwrap();
        let named = destination
            .name_in_directory("../report.csv", &mut seat(root.path()))
            .unwrap();
        assert_eq!(
            named,
            dunce::canonicalize(root.path())
                .unwrap()
                .join("_report.csv")
        );
        let destination = Destination::prepare(root.path().to_str().unwrap(), "two", None).unwrap();
        let mut held = seat(root.path());
        let named = destination
            .name_in_directory("report.csv", &mut held)
            .unwrap();
        assert!(named.ends_with("report (2).csv"), "{}", named.display());
        assert_eq!(
            destination
                .name_in_directory("other.csv", &mut held)
                .unwrap(),
            named
        );
        let gate = Mutex::new(Publication::Open);
        std::fs::write(destination.staging.join("guid"), b"content").unwrap();
        destination
            .publish("guid", 7, None, Some(7), &gate)
            .unwrap();
        assert_eq!(std::fs::read(&named).unwrap(), b"content");
        assert_eq!(
            std::fs::read(root.path().join("report.csv")).unwrap(),
            b"old"
        );
        let missing = format!("{}/new/", root.path().display());
        for output in [missing.clone(), format!("{missing}file.csv")] {
            let Err(refused) = Destination::prepare(&output, "three", None) else {
                panic!("{output} was accepted");
            };
            assert_eq!(refused.code, "invalid_input");
            assert!(refused.message.contains("new"), "{}", refused.message);
            assert!(
                refused.message.contains("does not exist"),
                "{}",
                refused.message
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn publication_verifies_size_and_never_replaces_existing_files() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("result.bin");
        let destination = Destination::prepare(path.to_str().unwrap(), "test", None).unwrap();
        let gate = Mutex::new(Publication::Open);
        std::fs::write(destination.staging.join("guid"), b"content").unwrap();
        assert_eq!(
            destination
                .publish("guid", 7, None, Some(8), &gate)
                .unwrap_err()
                .code,
            "download_size_mismatch"
        );
        assert!(!path.exists());
        std::fs::write(&path, b"existing").unwrap();
        assert_eq!(
            destination
                .publish("guid", 7, None, Some(7), &gate)
                .unwrap_err()
                .code,
            "download_destination_exists"
        );
        assert_eq!(std::fs::read(path).unwrap(), b"existing");
        assert!(destination.retained_path(Some("guid")).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn canceled_publication_retains_verified_bytes() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("result.bin");
        let destination = Destination::prepare(path.to_str().unwrap(), "cancel", None).unwrap();
        std::fs::write(destination.staging.join("guid"), b"content").unwrap();
        let gate = Mutex::new(Publication::Canceled);
        assert_eq!(
            destination
                .publish("guid", 7, None, None, &gate)
                .unwrap_err()
                .code,
            "download_canceled"
        );
        assert!(!path.exists());
        assert_eq!(
            std::fs::read(destination.staging.join("guid")).unwrap(),
            b"content"
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_and_nonregular_artifacts_are_rejected() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("result.bin");
        symlink(root.path().join("missing"), &path).unwrap();
        assert!(Destination::prepare(path.to_str().unwrap(), "occupied", None).is_err());
        std::fs::remove_file(&path).unwrap();
        let destination = Destination::prepare(path.to_str().unwrap(), "safe", None).unwrap();
        let gate = Mutex::new(Publication::Open);
        std::fs::write(root.path().join("source"), b"content").unwrap();
        symlink(root.path().join("source"), destination.staging.join("guid")).unwrap();
        assert!(destination.publish("guid", 7, None, None, &gate).is_err());
        std::fs::remove_file(destination.staging.join("guid")).unwrap();
        std::fs::create_dir(destination.staging.join("guid")).unwrap();
        assert!(destination.publish("guid", 0, None, None, &gate).is_err());
        assert!(destination
            .publish("../source", 7, None, None, &gate)
            .is_err());
        assert!(!path.exists());
    }
}
