use anyhow::{anyhow, Context, Result};
use fs2::FileExt;
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

const BLOCK: u64 = 64;
const FILE: &str = "view-refs";

pub(super) struct Refs {
    directory: Option<PathBuf>,
    range: Mutex<Range<u64>>,
}

impl Default for Refs {
    fn default() -> Self {
        Self {
            directory: None,
            range: Mutex::new(1..1),
        }
    }
}

impl Refs {
    pub(super) fn in_directory(directory: PathBuf) -> Self {
        Self {
            directory: Some(directory),
            ..Self::default()
        }
    }

    pub(super) fn issue(&self) -> u64 {
        let mut range = self.range.lock().unwrap_or_else(PoisonError::into_inner);
        if range.is_empty() {
            *range = self.reserve().unwrap_or_else(|error| {
                tracing::warn!("View references restart without a reservation: {error:#}");
                range.end.max(1)..u64::MAX
            });
        }
        let number = range.start;
        range.start += 1;
        number
    }

    fn reserve(&self) -> Result<Range<u64>> {
        let directory = match &self.directory {
            Some(directory) => directory.clone(),
            None => crate::operations::store::state_directory()?,
        };
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&directory)?;
        let mut file = crate::operations::store::private_file(&directory.join(FILE))?;
        file.lock_exclusive()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let start = match text.trim() {
            "" => 1,
            stored => stored
                .parse::<u64>()
                .with_context(|| format!("{FILE} holds {stored:?}"))?,
        };
        let end = start
            .checked_add(BLOCK)
            .ok_or_else(|| anyhow!("{FILE} is exhausted"))?;
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        write!(file, "{end}")?;
        file.sync_all()?;
        Ok(start..end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restarted_session_never_reissues_a_reference() {
        let directory = tempfile::tempdir().unwrap();
        let first = Refs::in_directory(directory.path().into());
        let issued: Vec<u64> = (0..3).map(|_| first.issue()).collect();
        assert_eq!(issued, [1, 2, 3]);
        drop(first);
        let restarted = Refs::in_directory(directory.path().into());
        let next = restarted.issue();
        assert!(next > 3, "a restart reissued @e{next}");
        let concurrent = Refs::in_directory(directory.path().into());
        assert!(concurrent.issue() >= next + BLOCK);
    }

    #[test]
    fn a_block_is_used_up_before_the_next_reservation() {
        let directory = tempfile::tempdir().unwrap();
        let refs = Refs::in_directory(directory.path().into());
        let issued: Vec<u64> = (0..=BLOCK).map(|_| refs.issue()).collect();
        assert_eq!(issued, (1..=BLOCK + 1).collect::<Vec<_>>());
        let stored = std::fs::read_to_string(directory.path().join(FILE)).unwrap();
        assert_eq!(stored, (2 * BLOCK + 1).to_string());
    }
}
