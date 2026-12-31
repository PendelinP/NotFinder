//! Whether the files on the Drop Stack are still where they were. The path
//! is what counts: many apps save by writing a new file under the old name,
//! so the file there may be another one than when it was added.

use std::path::{Path, PathBuf};

use crate::ops::sys;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Presence {
    Here,
    /// Renamed, moved or deleted.
    Missing,
    /// On a drive that isn't there now, by the drive's name.
    NotConnected(String),
}

impl Presence {
    /// Look for `path` (blocks).
    pub fn of(path: &Path) -> Presence {
        if sys::exists(path) {
            return Presence::Here;
        }
        match drive(path) {
            Some((drive, name)) if !sys::exists(&drive) => Presence::NotConnected(name),
            _ => Presence::Missing,
        }
    }
}

/// The drive or network share `path` is on, when it is one below /Volumes,
/// and its name.
fn drive(path: &Path) -> Option<(PathBuf, String)> {
    let volumes = Path::new("/Volumes");
    let name = path.strip_prefix(volumes).ok()?.components().next()?;
    let name = name.as_os_str();
    Some((volumes.join(name), name.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_here_missing_or_on_a_drive_that_is_away() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "").unwrap();
        assert_eq!(Presence::of(&file), Presence::Here);
        assert_eq!(Presence::of(&dir.path().join("b.txt")), Presence::Missing);
        let away = Path::new("/Volumes/nf no such drive/Photos/a.jpg");
        let name = "nf no such drive".to_string();
        assert_eq!(Presence::of(away), Presence::NotConnected(name));
        // A broken link is still there to deliver.
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("/nowhere/at/all", &link).unwrap();
        assert_eq!(Presence::of(&link), Presence::Here);
    }
}
