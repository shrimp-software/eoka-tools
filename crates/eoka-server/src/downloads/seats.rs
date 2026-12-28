use super::{failure, files};
use eoka_protocol::ErrorDetail;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) const AT_ONCE: usize = 16;

#[derive(Default)]
struct Taken {
    count: usize,
    alone: bool,
    directory: PathBuf,
    outputs: HashSet<PathBuf>,
}

#[derive(Clone, Default)]
pub(super) struct Seats(Arc<Mutex<Taken>>);

impl Seats {
    pub fn any_taken(&self) -> bool {
        crate::sync::lock(&self.0).count > 0
    }

    pub fn take(&self, output: &str, alone: bool) -> Result<Seat, ErrorDetail> {
        let (directory, file) = files::placement(Path::new(output));
        let mut taken = crate::sync::lock(&self.0);
        if taken.count > 0 {
            if alone || taken.alone {
                return Err(busy(
                    "Another download is active, and a download started by a click runs alone",
                ));
            }
            if taken.directory != directory {
                return Err(busy(
                    "The active downloads save into another directory; downloads at the same time share one",
                ));
            }
            if taken.count >= AT_ONCE {
                return Err(busy(&format!("{AT_ONCE} downloads are already active")));
            }
        }
        if let Some(file) = &file {
            if !taken.outputs.insert(file.clone()) {
                return Err(failure(
                    "download_destination_exists",
                    "Another active download saves to this file",
                ));
            }
        }
        taken.count += 1;
        taken.alone = alone;
        taken.directory = directory;
        Ok(Seat {
            taken: self.0.clone(),
            output: file,
        })
    }
}

fn busy(message: &str) -> ErrorDetail {
    failure("download_busy", message)
}

pub(crate) struct Seat {
    taken: Arc<Mutex<Taken>>,
    output: Option<PathBuf>,
}

impl Seat {
    pub(super) fn name_file(&mut self, directory: &Path, suggested: &str) -> PathBuf {
        if let Some(output) = &self.output {
            return output.clone();
        }
        let mut taken = crate::sync::lock(&self.taken);
        let output = files::free_name(directory, suggested, |candidate| {
            taken
                .outputs
                .iter()
                .any(|output| folded(output) == folded(candidate))
        });
        taken.outputs.insert(output.clone());
        self.output = Some(output.clone());
        output
    }
}

fn folded(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut taken = crate::sync::lock(&self.taken);
        taken.count -= 1;
        if let Some(output) = &self.output {
            taken.outputs.remove(output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(seats: &Seats, output: &Path, alone: bool) -> String {
        match seats.take(output.to_str().unwrap(), alone) {
            Ok(_) => "taken".into(),
            Err(error) => error.code,
        }
    }

    #[test]
    fn downloads_share_one_directory_and_clicks_run_alone() {
        let root = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let file = |name: &str| root.path().join(name);
        let seats = Seats::default();
        let first = seats.take(file("a").to_str().unwrap(), false).unwrap();
        assert_eq!(refusal(&seats, &file("b"), false), "taken");
        assert_eq!(refusal(&seats, root.path(), false), "taken");
        assert_eq!(
            refusal(&seats, &file("a"), false),
            "download_destination_exists"
        );
        assert_eq!(refusal(&seats, &file("b"), true), "download_busy");
        assert_eq!(
            refusal(&seats, &other.path().join("b"), false),
            "download_busy"
        );
        drop(first);
        assert!(!seats.any_taken());
        let click = seats
            .take(other.path().join("b").to_str().unwrap(), true)
            .unwrap();
        assert_eq!(
            refusal(&seats, &other.path().join("c"), false),
            "download_busy"
        );
        drop(click);
        assert_eq!(refusal(&seats, &file("a"), false), "taken");
    }

    #[test]
    fn a_full_session_refuses_until_a_seat_is_free() {
        let root = tempfile::tempdir().unwrap();
        let seats = Seats::default();
        let mut held: Vec<Seat> = (0..AT_ONCE)
            .map(|n| {
                seats
                    .take(root.path().join(n.to_string()).to_str().unwrap(), false)
                    .unwrap()
            })
            .collect();
        assert_eq!(
            refusal(&seats, &root.path().join("late"), false),
            "download_busy"
        );
        held.pop();
        assert_eq!(refusal(&seats, &root.path().join("late"), false), "taken");
    }

    #[test]
    fn files_with_one_suggested_name_get_different_names_before_either_exists() {
        let root = tempfile::tempdir().unwrap();
        let seats = Seats::default();
        let mut names = Vec::new();
        let mut held = Vec::new();
        for suggested in ["report.csv", "report.csv", "REPORT.csv"] {
            let mut seat = seats.take(root.path().to_str().unwrap(), false).unwrap();
            let named = seat.name_file(root.path(), suggested);
            assert_eq!(seat.name_file(root.path(), "other.csv"), named);
            names.push(named.file_name().unwrap().to_string_lossy().into_owned());
            held.push(seat);
        }
        assert_eq!(names, ["report.csv", "report (2).csv", "REPORT (3).csv"]);
    }
}
