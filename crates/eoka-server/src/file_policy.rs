use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

const PATH_ARGUMENTS: &[(&str, &str, Access)] = &[
    ("download_start", "output", Access::Write),
    ("save_state", "path", Access::Write),
    ("screenshot", "output", Access::Write),
    ("recording_start", "path", Access::Write),
    ("network_export", "path", Access::Write),
    ("intercept_add", "capture", Access::Write),
    ("clone_from", "to", Access::Write),
    ("load_state", "path", Access::Read),
    ("open", "load_state", Access::Read),
    ("eval", "file", Access::Read),
    ("exec", "file", Access::Read),
    ("frame_eval", "file", Access::Read),
    ("fake_camera", "file", Access::Read),
    ("intercept_add", "respond", Access::Read),
    ("clone_from", "source", Access::Read),
    ("script_run", "base_dir", Access::Read),
];

static ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();

pub fn confine(roots: &[PathBuf]) -> std::io::Result<&'static [PathBuf]> {
    let mut canonical = Vec::with_capacity(roots.len());
    for root in roots {
        create_private_dir(root)?;
        let root = dunce::canonicalize(root)?;
        ensure_private(&root)?;
        canonical.push(root);
    }
    Ok(ROOTS.get_or_init(|| canonical))
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "geteuid has no preconditions")]
fn ensure_private(root: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let metadata = std::fs::metadata(root)?;
    let owner = unsafe { libc::geteuid() };
    if metadata.uid() != owner || metadata.mode() & 0o002 != 0 {
        return Err(std::io::Error::other(format!(
            "{} must belong to this user and not be writable by everyone: another user could swap a symlink in after a path is checked",
            root.display()
        )));
    }
    Ok(())
}

#[cfg(not(unix))]
fn ensure_private(_root: &Path) -> std::io::Result<()> {
    Ok(())
}

pub fn roots() -> Option<&'static [PathBuf]> {
    ROOTS.get().map(Vec::as_slice)
}

pub(crate) fn create_private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

pub fn ensure_request_allowed(
    cmd: &str,
    arguments: &Value,
) -> Result<(), eoka_protocol::sidecar::ServerError> {
    roots()
        .map_or(Ok(()), |roots| check_request(roots, cmd, arguments))
        .map_err(|message| {
            eoka_protocol::sidecar::ServerError::coded(
                eoka_protocol::DetailCode::InvalidInput,
                message,
            )
        })
}

pub fn ensure_path_allowed(path: &str, access: Access) -> Result<(), String> {
    roots().map_or(Ok(()), |roots| check_path(roots, path, access))
}

pub fn check_request(roots: &[PathBuf], cmd: &str, arguments: &Value) -> Result<(), String> {
    for (_, key, access) in PATH_ARGUMENTS.iter().filter(|(name, ..)| *name == cmd) {
        if let Some(path) = arguments.get(key).and_then(Value::as_str) {
            check_path(roots, path, *access)?;
        }
    }
    if cmd == "open" {
        if let Some(script) = arguments.get("inject_js").and_then(Value::as_str) {
            if Path::new(script)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("js"))
            {
                check_path(roots, script, Access::Read)?;
            }
        }
    }
    for file in uploaded_files(arguments) {
        check_path(roots, file, Access::Read)?;
    }
    Ok(())
}

fn uploaded_files(value: &Value) -> Vec<&str> {
    let mut files = Vec::new();
    collect_uploads(value, &mut files);
    files
}

fn collect_uploads<'a>(value: &'a Value, files: &mut Vec<&'a str>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("upload") {
                if let Some(Value::Array(listed)) = map.get("files") {
                    files.extend(listed.iter().filter_map(Value::as_str));
                }
            }
            map.values().for_each(|child| collect_uploads(child, files));
        }
        Value::Array(items) => items.iter().for_each(|child| collect_uploads(child, files)),
        _ => {}
    }
}

pub fn check_path(roots: &[PathBuf], path: &str, access: Access) -> Result<(), String> {
    let refused = || outside(path, roots);
    let absolute = std::path::absolute(path).map_err(|_| refused())?;
    let resolved = match access {
        Access::Read => dunce::canonicalize(&absolute)
            .or_else(|_| resolve_parent(&absolute))
            .map_err(|_| refused())?,
        Access::Write => {
            if std::fs::symlink_metadata(&absolute).is_ok_and(|meta| meta.file_type().is_symlink())
            {
                return Err(refused());
            }
            resolve_parent(&absolute).map_err(|_| refused())?
        }
    };
    if roots.iter().any(|root| resolved.starts_with(root)) {
        Ok(())
    } else {
        Err(refused())
    }
}

fn resolve_parent(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("path has no file name"))?;
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("path has no parent"))?;
    Ok(dunce::canonicalize(parent)?.join(name))
}

fn outside(path: &str, roots: &[PathBuf]) -> String {
    let listed = roots
        .iter()
        .map(|root| root.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{path} is outside the folders this server may read and write ({listed}). Use a path under them; the person running the server can widen {}.",
        eoka_protocol::env::MCP_FILE_ROOTS
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sandbox() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("root");
        let outside = base.path().join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let root = dunce::canonicalize(root).unwrap();
        let outside = dunce::canonicalize(outside).unwrap();
        (base, root, outside)
    }

    #[cfg(unix)]
    #[test]
    fn a_root_anyone_can_write_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().unwrap();
        let shared = base.path().join("shared");
        std::fs::create_dir(&shared).unwrap();
        std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777)).unwrap();
        let refused = ensure_private(&shared).unwrap_err().to_string();
        assert!(refused.contains("writable by everyone"), "{refused}");
        std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(ensure_private(&shared).is_ok());
    }

    fn text(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    #[test]
    fn writes_and_reads_stay_under_the_roots() {
        let (_base, root, outside) = sandbox();
        let roots = [root.clone()];
        std::fs::write(root.join("state.json"), b"{}").unwrap();
        std::fs::write(outside.join("secret"), b"key").unwrap();
        assert!(check_path(&roots, text(&root.join("new.bin")), Access::Write).is_ok());
        assert!(check_path(&roots, text(&root.join("state.json")), Access::Read).is_ok());
        assert!(check_path(&roots, text(&outside.join("new.bin")), Access::Write).is_err());
        assert!(check_path(&roots, text(&outside.join("secret")), Access::Read).is_err());
        let escape = root.join("..").join("outside").join("secret");
        assert!(check_path(&roots, text(&escape), Access::Read).is_err());
        assert!(check_path(&roots, text(&root.join("missing").join("x")), Access::Write).is_err());
        assert!(check_path(&roots, text(&root.join("..")), Access::Write).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_lead_out_of_the_roots() {
        let (_base, root, outside) = sandbox();
        let roots = [root.clone()];
        std::fs::write(outside.join("secret"), b"key").unwrap();
        std::os::unix::fs::symlink(outside.join("secret"), root.join("link")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("dir")).unwrap();
        std::os::unix::fs::symlink(outside.join("absent"), root.join("dangling")).unwrap();
        assert!(check_path(&roots, text(&root.join("link")), Access::Read).is_err());
        assert!(check_path(&roots, text(&root.join("link")), Access::Write).is_err());
        assert!(check_path(&roots, text(&root.join("dangling")), Access::Write).is_err());
        assert!(check_path(&roots, text(&root.join("dir").join("secret")), Access::Read).is_err());
        assert!(check_path(&roots, text(&root.join("dir").join("new")), Access::Write).is_err());
    }

    #[test]
    fn requests_are_checked_by_command_and_uploads_anywhere() {
        let (_base, root, outside) = sandbox();
        let roots = [root.clone()];
        let inside = text(&root.join("file.zip")).to_owned();
        let away = text(&outside.join("file.zip")).to_owned();
        assert!(check_request(&roots, "download_start", &json!({"output": inside})).is_ok());
        assert!(check_request(&roots, "download_start", &json!({"output": away})).is_err());
        assert!(check_request(&roots, "eval", &json!({"file": away})).is_err());
        assert!(check_request(&roots, "set_cookie", &json!({"path": "/"})).is_ok());
        assert!(check_request(
            &roots,
            "open",
            &json!({"url": "https://a.test", "inject_js": away.replace(".zip", ".js")})
        )
        .is_err());
        assert!(check_request(
            &roots,
            "open",
            &json!({"url": "https://a.test", "inject_js": "window.x = 1"})
        )
        .is_ok());
        let batch = json!({"actions": [{"operation_id": "1", "action": {"kind": "upload", "target": "css:input", "files": [inside, away]}}]});
        assert!(check_request(&roots, "action_batch", &batch).is_err());
        let inside_only = json!({"action": {"kind": "upload", "target": "css:input", "files": [text(&root.join("a"))]}});
        assert!(check_request(&roots, "action_perform", &inside_only).is_ok());
    }
}
