//! Tests for `walk.rs`.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

use super::*;
use crate::compare::Unfinished;
use crate::listing::ListError;

struct Trip {
    dir: tempfile::TempDir,
}

impl Trip {
    fn new(left: &[&str], right: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for (side, files) in [("Mac", left), ("Backup", right)] {
            fs::create_dir(dir.path().join(side)).unwrap();
            for file in files {
                let path = dir.path().join(side).join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, "x").unwrap();
            }
        }
        Trip { dir }
    }

    fn root(&self, side: usize) -> PathBuf {
        self.dir.path().join(["Mac", "Backup"][side])
    }

    /// What was read of a folder, now.
    fn read(&self, side: usize, folder: &str) -> Arc<Side> {
        let path = self.root(side).join(folder);
        Arc::new(Side::read(&path, &Reading::default()))
    }

    /// The compared folders.
    fn tops(&self) -> [Arc<Side>; 2] {
        [0, 1].map(|side| self.read(side, ""))
    }

    /// These folders are known on both sides.
    fn know(&self, folders: &[&str]) -> Inside {
        let mut known = Inside::default();
        for folder in folders {
            let paths = [0, 1].map(|side| self.root(side).join(folder));
            for side in 0..2 {
                known.put_all([Found {
                    side,
                    folder: paths[side].as_path().into(),
                    other: paths[1 - side].as_path().into(),
                    read: self.read(side, folder),
                }]);
            }
        }
        known
    }

    /// What is found, in order: the side and the path below its root. `new`:
    /// also folders nobody has looked into.
    fn look(&self, known: &Inside, new: bool) -> Vec<(usize, String)> {
        let reading = [Reading::default(), Reading::default()];
        let how = Looking {
            known,
            new,
            reading: &reading,
        };
        self.names(&collect(self.tops(), how))
    }

    fn names(&self, found: &[Found]) -> Vec<(usize, String)> {
        let name = |found: &Found| {
            let below = found.folder.strip_prefix(self.root(found.side)).unwrap();
            (found.side, below.to_string_lossy().into_owned())
        };
        found.iter().map(name).collect()
    }
}

fn collect(top: [Arc<Side>; 2], how: Looking) -> Vec<Found> {
    collect_up_to(MAX_ENTRIES, top, how)
}

fn collect_up_to(limit: usize, top: [Arc<Side>; 2], how: Looking) -> Vec<Found> {
    let found = Mutex::new(Vec::new());
    look_up_to(limit, top, how, &|folder| {
        found.lock().unwrap().push(folder);
    });
    found.into_inner().unwrap()
}

fn sorted(mut found: Vec<(usize, String)>) -> Vec<(usize, String)> {
    found.sort();
    found
}

/// These folders on both sides.
fn both(folders: &[&str]) -> Vec<(usize, String)> {
    let of = |side: usize| folders.iter().map(move |name| (side, name.to_string()));
    of(0).chain(of(1)).collect()
}

const FILES: &[&str] = &["Maps/a", "Videos/b", "Videos/Raw/c", "Videos/Raw/Day 1/d"];

#[test]
fn every_folder_on_both_sides_is_read() {
    let trip = Trip::new(FILES, FILES);
    let found = trip.look(&Inside::default(), true);
    // Folders come before those inside them.
    let position = |name: &str| found.iter().position(|(_, folder)| folder == name);
    assert!(position("Videos") < position("Videos/Raw"));
    assert!(position("Videos/Raw") < position("Videos/Raw/Day 1"));
    let expected = both(&["Maps", "Videos", "Videos/Raw", "Videos/Raw/Day 1"]);
    assert_eq!(sorted(found), expected);
}

#[test]
fn what_is_on_one_side_only_is_not_read() {
    let trip = Trip::new(&["Maps/a", "Videos/Raw/c"], &["Videos/b", "Maps"]);
    let found = trip.look(&Inside::default(), true);
    assert_eq!(sorted(found), both(&["Videos"]));
}

/// They can lead in circles.
#[test]
fn links_and_system_folders_are_not_followed() {
    let files = ["Videos/b", "Videos/@eaDir/x", ".Trashes/501/y"];
    let trip = Trip::new(&files, &files);
    for side in 0..2 {
        let videos = trip.root(side).join("Videos");
        symlink(&videos, videos.join("Again")).unwrap();
        symlink(&videos, trip.root(side).join("Link")).unwrap();
    }
    let found = trip.look(&Inside::default(), true);
    assert_eq!(sorted(found), both(&["Videos"]));
}

const FOLDERS: &[&str] = &["Maps", "Videos", "Videos/Raw", "Videos/Raw/Day 1"];

#[test]
fn only_what_changed_is_read_again() {
    let trip = Trip::new(FILES, FILES);
    let mut known = trip.know(FOLDERS);
    assert_eq!(trip.look(&known, true), []);

    // Something changed on the right, also a new folder that is on both sides.
    let raw = trip.root(1).join("Videos/Raw");
    fs::create_dir(trip.root(0).join("Videos/Raw/New")).unwrap();
    fs::create_dir(raw.join("New")).unwrap();
    known.mark(1, [raw.as_path()]);
    // The new folder isn't known on the left yet.
    assert_eq!(trip.look(&known, true), [(1, "Videos/Raw".into())]);
    known.mark(0, [trip.root(0).join("Videos/Raw").as_path()]);
    let mut expected = both(&["Videos/Raw", "Videos/Raw/New"]);
    assert_eq!(sorted(trip.look(&known, true)), sorted(expected.clone()));
    // After Stop only what changed is read, and nothing new.
    expected.retain(|(_, folder)| folder == "Videos/Raw");
    assert_eq!(sorted(trip.look(&known, false)), expected);
}

/// It was stopped, or interrupted by a change: a folder is known, but not
/// those inside it.
#[test]
fn going_on_finds_what_is_missing_in_known_folders() {
    let trip = Trip::new(FILES, FILES);
    let mut known = trip.know(&["Maps", "Videos"]);
    let missing = both(&["Videos/Raw", "Videos/Raw/Day 1"]);
    assert_eq!(sorted(trip.look(&known, true)), missing);
    assert_eq!(trip.look(&known, false), []);

    // What changed comes first: the user waits for it.
    known.mark(1, [trip.root(1).join("Videos").as_path()]);
    let found = trip.look(&known, true);
    assert_eq!(found[0], (1, "Videos".to_string()));
    assert_eq!(found.len(), 1 + missing.len());
}

/// Also when it goes on: what is known counts, too.
#[test]
fn it_ends_when_there_are_too_many_items() {
    let trip = Trip::new(FILES, FILES);
    let look = |known: &Inside, limit: usize| {
        let reading = [Reading::default(), Reading::default()];
        let how = Looking {
            known,
            new: true,
            reading: &reading,
        };
        trip.names(&collect_up_to(limit, trip.tops(), how))
    };
    // The top has 2 items, and there are 6 below it.
    assert_eq!(look(&Inside::default(), 8).len(), 2 * 4);
    assert_eq!(look(&Inside::default(), 1), []);
    let mut known = trip.know(&FOLDERS[..3]);
    assert_eq!(sorted(look(&known, 8)), both(&["Videos/Raw/Day 1"]));
    assert_eq!(look(&known, 5), []);
    // A change is looked at nevertheless, or its old result would stay.
    known.mark_all(1);
    let changed = FOLDERS[..3].iter().map(|folder| (1, folder.to_string()));
    assert_eq!(sorted(look(&known, 5)), changed.collect::<Vec<_>>());
}

/// A thread that breaks off doesn't leave the others waiting.
#[test]
fn a_panic_ends_it() {
    let trip = Trip::new(FILES, FILES);
    let (tops, reading) = (trip.tops(), [Reading::default(), Reading::default()]);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let known = Inside::default();
        let how = Looking {
            known: &known,
            new: true,
            reading: &reading,
        };
        let look = || look_inside(tops, how, &|_| panic!("on purpose"));
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(look));
        let _ = tx.send(ended.is_err());
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(20)), Ok(true));
}

/// "videos" was compared with "Videos", but now there is one spelled the
/// same.
#[test]
fn a_folder_with_another_counterpart_is_read_again() {
    let trip = Trip::new(&["Maps/a"], &["Maps/a"]);
    let mut known = Inside::default();
    for side in 0..2 {
        let folder = trip.root(side).join("Maps");
        let read = Arc::new(Side::read(&folder, &Reading::default()));
        let other = trip.root(1 - side).join("maps");
        known.put_all([Found {
            side,
            folder: folder.into(),
            other: other.into(),
            read,
        }]);
    }
    let found = trip.look(&known, true);
    assert_eq!(sorted(found), both(&["Maps"]));
}

#[test]
fn a_folder_that_cannot_be_read_says_so() {
    let trip = Trip::new(&["Private/a", "Videos/b"], &["Private/a", "Videos/b"]);
    let private = trip.root(1).join("Private");
    fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
    let reading = [Reading::default(), Reading::default()];
    let how = Looking {
        known: &Inside::default(),
        new: true,
        reading: &reading,
    };
    let found = collect(trip.tops(), how);
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(sorted(trip.names(&found)), both(&["Private", "Videos"]));
    let failed = Some(Unfinished::Failed(ListError::PermissionDenied));
    for found in found {
        let expected = (*found.folder == *private).then(|| failed.clone());
        assert_eq!(found.read.unfinished, expected.flatten());
    }
}

/// What was found until then counts, and nothing that may lack something.
#[test]
fn stopping_ends_it_at_once() {
    let trip = Trip::new(FILES, FILES);
    let reading = [Reading::default(), Reading::default()];
    let how = Looking {
        known: &Inside::default(),
        new: true,
        reading: &reading,
    };
    let found = Mutex::new(Vec::new());
    look_inside(trip.tops(), how, &|folder| {
        reading[0].stop();
        found.lock().unwrap().push(folder);
    });
    let found = found.into_inner().unwrap();
    assert!(!found.is_empty());
    for found in &found {
        assert_eq!(found.read.unfinished, None);
    }
    assert!(!trip.names(&found).contains(&(0, "Videos/Raw/Day 1".into())));
    // Stopped before it began.
    assert!(collect(trip.tops(), how).is_empty());
}

#[test]
fn nothing_to_look_into() {
    let trip = Trip::new(&["a"], &["a"]);
    assert_eq!(trip.look(&Inside::default(), true), []);
}
