use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context;
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct Token(String);

impl Token {
    pub fn load_or_create(path: &Path, replace: bool) -> anyhow::Result<Self> {
        if !replace {
            if let Ok(stored) = std::fs::read_to_string(path) {
                let stored = stored.trim();
                if stored.len() == 64 && stored.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Ok(Self(stored.to_owned()));
                }
            }
        }
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret)
            .map_err(|error| anyhow::anyhow!("no random source: {error}"))?;
        let token: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        write_private(path, &token)
            .with_context(|| format!("cannot write the token to {}", path.display()))?;
        Ok(Self(token))
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }

    pub fn admits(&self, authorization: Option<&[u8]>) -> bool {
        authorization
            .and_then(|value| value.strip_prefix(b"Bearer "))
            .is_some_and(|given| bool::from(given.ct_eq(self.0.as_bytes())))
    }
}

pub fn path() -> anyhow::Result<PathBuf> {
    Ok(eoka_server::operations::state_directory()?.join("home-token"))
}

fn write_private(path: &Path, token: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(token.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_kept_across_starts_and_replaced_on_request() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state").join("home-token");
        let first = Token::load_or_create(&path, false).unwrap();
        assert_eq!(first.reveal().len(), 64);
        let again = Token::load_or_create(&path, false).unwrap();
        assert_eq!(first.reveal(), again.reveal());
        let replaced = Token::load_or_create(&path, true).unwrap();
        assert_ne!(first.reveal(), replaced.reveal());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), replaced.reveal());
    }

    #[cfg(unix)]
    #[test]
    fn the_token_file_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("home-token");
        std::fs::write(&path, "loose").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        Token::load_or_create(&path, false).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn only_the_exact_bearer_token_is_admitted() {
        let directory = tempfile::tempdir().unwrap();
        let token = Token::load_or_create(&directory.path().join("t"), false).unwrap();
        let good = format!("Bearer {}", token.reveal());
        assert!(token.admits(Some(good.as_bytes())));
        assert!(!token.admits(None));
        assert!(!token.admits(Some(token.reveal().as_bytes())));
        assert!(!token.admits(Some(b"Bearer ")));
        assert!(!token.admits(Some(format!("{good}0").as_bytes())));
    }
}
