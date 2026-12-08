use crate::{Error, Result};
use eoka_protocol::ActionPerformArgs;
use eoka_server::file_policy::{self, Access};

pub(super) fn ensure_perform_allowed(request: &ActionPerformArgs) -> Result<()> {
    let arguments =
        serde_json::to_value(request).map_err(|error| Error::Config(error.to_string()))?;
    eoka_server::url_policy::ensure_args_allowed(&arguments)
        .map_err(|error| Error::Config(error.to_owned()))?;
    file_policy::ensure_request_allowed("action_perform", &arguments)
        .map_err(|error| Error::Config(error.message))
}

pub(super) fn ensure_url_allowed(url: &str) -> Result<()> {
    eoka_server::url_policy::ensure_url_allowed(url)
        .map_err(|error| Error::Config(error.to_owned()))
}

pub(super) fn ensure_writable(path: &str) -> Result<()> {
    file_policy::ensure_path_allowed(path, Access::Write).map_err(Error::Config)
}

pub(super) fn ensure_readable(path: &str) -> Result<()> {
    file_policy::ensure_path_allowed(path, Access::Read).map_err(Error::Config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_to_local_files_is_refused() {
        let request: ActionPerformArgs = serde_json::from_value(serde_json::json!({
            "operation_id": "1",
            "action": {"kind": "navigate", "url": "file:///etc/passwd"}
        }))
        .unwrap();
        if std::env::var(eoka_protocol::env::ALLOW_FILE_URLS).is_err() {
            assert!(ensure_perform_allowed(&request).is_err());
            assert!(ensure_url_allowed("FILE:///etc/passwd").is_err());
        }
        assert!(ensure_url_allowed("https://example.com").is_ok());
    }
}
