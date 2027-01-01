//! Tests for `contents.rs`, with real files: what a file is known by comes
//! from the disk.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::time::Duration;

use super::*;
use crate::compare::{look_inside, LeftOut, Looking, Options, Reading};

const HOUR: i64 = 3600;

struct Trip {
    dir: tempfile::TempDir,
    contents: Contents,
}

impl Trip {
    /// Files with what is in them and how many seconds they were changed
    /// after some moment.
    fn new(left: &[(&str, &str, i64)], right: &[(&str, &str, i64)]) -> Self {
        let trip = Trip {
            dir: tempfile::tempdir().unwrap(),
            contents: Contents::default(),
        };
        for (side, files) in [(0, left), (1, right)] {
            fs::create_dir(trip.root(side)).unwrap();
            for (name, text, date) in files {
                trip.write(side, name, text, *date);
            }
        }
        trip
    }

    fn root(&self, side: usize) -> PathBuf {
        self.dir.path().join(["Mac", "Backup"][side])
    }

    fn write(&self, side: usize, name: &str, text: &str, date: i64) {
        let path = self.root(side).join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        let date = SystemTime::UNIX_EPOCH + Duration::from_secs((1_790_000_000 + date) as u64);
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(date).unwrap();
    }

    fn read(&self) -> ([Arc<Side>; 2], Inside) {
        let read = |side| Arc::new(Side::read(&self.root(side), &Reading::default()));
        let sides = [read(0), read(1)];
        let found = std::sync::Mutex::new(Vec::new());
        let how = Looking {
            known: &Inside::default(),
            new: true,
            reading: &Default::default(),
        };
        look_inside(sides.clone(), how, &|folder| {
            found.lock().unwrap().push(folder)
        });
        let mut inside = Inside::default();
        inside.put_all(found.into_inner().unwrap());
        (sides, inside)
    }

    /// Read what is in the files, after `change`. Returns how many bytes
    /// there were to read.
    fn check(&self, change: &TreeChange) -> u64 {
        self.contents.forget_changed(change);
        let (sides, inside) = self.read();
        let checking = Checking::default();
        let sides = [&*sides[0], &*sides[1]];
        check_contents(sides, &inside, &self.contents, &checking);
        let [left, right] = [0, 1].map(|side| checking.progress(side));
        assert_eq!((left.0, right.0), (left.1, right.1), "the progress adds up");
        left.1 + right.1
    }

    /// The results with the names on both sides, by name.
    fn results(&self, subfolders: bool) -> Vec<(String, Status)> {
        let layout = self.lay_out(subfolders);
        let [left, right] = &layout.sides;
        let mut results: Vec<(String, Status)> = layout
            .comparison
            .pairs
            .iter()
            .map(|pair| {
                let l = pair.left.map(|ix| left.entries[ix].name.as_str());
                let r = pair.right.map(|ix| right.entries[ix].name.as_str());
                let name = match (l, r) {
                    (Some(l), Some(r)) if l != r => format!("{l} → {r}"),
                    _ => l.or(r).unwrap().to_string(),
                };
                (name, pair.status)
            })
            .collect();
        results.sort_by(|(a, _), (b, _)| a.cmp(b));
        results
    }

    fn lay_out(&self, subfolders: bool) -> crate::compare::Layout {
        let (sides, inside) = self.read();
        let files = self.contents.files();
        let options = Options {
            by: CompareBy::Contents(&files),
            ..Default::default()
        };
        crate::compare::lay_out(&sides[0], &sides[1], &inside, subfolders, &options)
    }

    fn assert_results(&self, expected: &[(&str, Status)]) {
        let results = self.results(true);
        let results: Vec<(&str, Status)> = results.iter().map(|(n, s)| (&**n, *s)).collect();
        assert_eq!(results, expected);
    }
}

fn changed_in(folder: PathBuf) -> TreeChange {
    TreeChange {
        folders: [folder].into(),
        ..Default::default()
    }
}

#[test]
fn contents_decide_and_dates_only_tell_which_one_is_newer() {
    let trip = Trip::new(
        &[
            ("bitrot.jpg", "pixels", 0),
            ("empty", "", 0),
            ("new-date.jpg", "pixels", 0),
            ("newer.txt", "one", 0),
            ("older.txt", "two", HOUR),
            ("size.txt", "a longer text", 0),
        ],
        &[
            ("bitrot.jpg", "pixelz", 0),
            ("empty", "", HOUR),
            ("new-date.jpg", "pixels", HOUR),
            ("newer.txt", "two", HOUR),
            ("older.txt", "one", 0),
            ("size.txt", "a text", HOUR),
        ],
    );
    // Nobody has looked yet, and nothing claims to be the same.
    trip.assert_results(&[
        ("bitrot.jpg", Status::NotChecked),
        ("empty", Status::Same),
        ("new-date.jpg", Status::NotChecked),
        ("newer.txt", Status::NotChecked),
        ("older.txt", Status::NotChecked),
        ("size.txt", Status::RightNewer),
    ]);
    // Only files of the same size are read, and each of them once.
    assert_eq!(trip.check(&Default::default()), 2 * (6 + 6 + 3 + 3));
    trip.assert_results(&[
        ("bitrot.jpg", Status::ContentsDiffer),
        ("empty", Status::Same),
        ("new-date.jpg", Status::Same),
        ("newer.txt", Status::RightNewer),
        ("older.txt", Status::LeftNewer),
        ("size.txt", Status::RightNewer),
    ]);
    assert_eq!(trip.check(&Default::default()), 0);
}

/// What the button selects must not replace a newer file, or copy a renamed
/// one a second time.
#[test]
fn what_to_copy_by_contents() {
    let trip = Trip::new(
        &[
            ("bitrot.jpg", "pixels", 0),
            ("beach.jpg", "sand", 0),
            ("missing.txt", "1", 0),
            ("newer.txt", "one", 0),
        ],
        &[
            ("bitrot.jpg", "pixelz", 0),
            ("IMG_1.jpg", "sand", 0),
            ("newer.txt", "two", HOUR),
        ],
    );
    trip.check(&Default::default());
    let layout = trip.lay_out(true);
    let [master, _] = &layout.sides;
    let picked = layout.comparison.to_copy(master, |_| true);
    let mut names: Vec<&str> = (picked.items.iter())
        .map(|&ix| master.entries[ix].name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["bitrot.jpg", "missing.txt"]);
    assert_eq!(
        picked.left_out,
        [(LeftOut::NewerInCopy, 1), (LeftOut::Renamed, 1)]
    );
}

/// The photos of issue #52: renamed on one side, they were missing and extra.
#[test]
fn renamed_files_get_one_row() {
    let trip = Trip::new(
        &[
            ("Photos/IMG_1.jpg", "sand", 0),
            ("Photos/IMG_2.jpg", "snow", 0),
            ("Photos/IMG_3.jpg", "gone", 0),
            ("Photos/same.jpg", "sand", 0),
            ("empty-1", "", 0),
        ],
        &[
            ("Photos/beach.jpg", "sand", HOUR),
            ("Photos/alps.jpg", "snow", HOUR),
            ("Photos/alps copy.jpg", "snow", HOUR),
            ("Photos/other.jpg", "1234567", 0),
            ("Photos/same.jpg", "sand", 0),
            ("empty-2", "", 0),
        ],
    );
    // Nobody knows yet whether they are missing or only renamed: copying
    // them now could store them twice.
    let unread = trip.results(true);
    let status = |name: &str| unread.iter().find(|(n, _)| n == name).unwrap().1;
    assert_eq!(status("Photos/IMG_1.jpg"), Status::NotChecked);
    assert_eq!(status("Photos/beach.jpg"), Status::NotChecked);
    assert_eq!(status("Photos/other.jpg"), Status::OnlyRight);
    let layout = trip.lay_out(true);
    let picked = layout.comparison.to_copy(&layout.sides[0], |_| true);
    assert_eq!(picked.items.len(), 1, "only the empty file");
    // other.jpg has a size of its own: nobody has to read it.
    assert_eq!(trip.check(&Default::default()), 4 * 4 + 4 * 4);
    trip.assert_results(&[
        ("Photos/IMG_1.jpg → Photos/beach.jpg", Status::Renamed),
        ("Photos/IMG_2.jpg → Photos/alps copy.jpg", Status::Renamed),
        ("Photos/IMG_3.jpg", Status::OnlyLeft),
        ("Photos/alps.jpg", Status::OnlyRight),
        ("Photos/other.jpg", Status::OnlyRight),
        ("Photos/same.jpg", Status::Same),
        // Empty files are all the same: that says nothing.
        ("empty-1", Status::OnlyLeft),
        ("empty-2", Status::OnlyRight),
    ]);
    // The folder isn't the same with other names in it.
    let layout = trip.lay_out(false);
    let photos = (layout.comparison.pairs.iter())
        .find(|pair| pair.left.is_some() && pair.right.is_some())
        .unwrap();
    assert_eq!((photos.status, photos.inside), (Status::ContentsDiffer, 5));
    assert_eq!(layout.comparison.summary().renamed, 0);
    assert_eq!(trip.lay_out(true).comparison.summary().renamed, 2);
}

/// A file that only moved to another folder isn't called renamed, and a
/// folder without a counterpart isn't read at all.
#[test]
fn renamed_means_in_the_same_folder() {
    let trip = Trip::new(
        &[
            ("a.jpg", "sand", 0),
            ("New/b.jpg", "snow", 0),
            ("x", "1", 0),
        ],
        &[
            ("Sorted/a.jpg", "sand", 0),
            ("c.jpg", "snow", 0),
            ("x", "1", 0),
        ],
    );
    // a.jpg and c.jpg have the same size.
    assert_eq!(trip.check(&Default::default()), 2 * 4 + 2);
    trip.assert_results(&[
        ("New", Status::OnlyLeft),
        ("Sorted", Status::OnlyRight),
        ("a.jpg", Status::OnlyLeft),
        ("c.jpg", Status::OnlyRight),
        ("x", Status::Same),
    ]);
}

#[test]
fn what_cannot_be_read_is_unknown_until_someone_tries_again() {
    let files = [("a", "text", 0), ("b", "text", 0)];
    let trip = Trip::new(&files, &files);
    let locked = trip.root(1).join("a");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    trip.check(&Default::default());
    trip.assert_results(&[("a", Status::Unknown), ("b", Status::Same)]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(trip.check(&Default::default()), 0);
    trip.contents.forget_unreadable();
    assert_eq!(trip.check(&Default::default()), 4);
    trip.assert_results(&[("a", Status::Same), ("b", Status::Same)]);

    // What can't be read isn't known to be renamed: it stays missing.
    fs::rename(trip.root(1).join("a"), trip.root(1).join("c")).unwrap();
    let locked = trip.root(1).join("c");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    trip.check(&Default::default());
    trip.assert_results(&[
        ("a", Status::OnlyLeft),
        ("b", Status::Same),
        ("c", Status::OnlyRight),
    ]);
}

/// Nothing is called identical unless it was compared: a file with other
/// contents but its old size and date has to be read again, too.
#[test]
fn a_change_is_noticed_even_with_the_old_date() {
    let files = [("Maps/city", "north", 0), ("Maps/lake", "south", 0)];
    let trip = Trip::new(&files, &files);
    trip.check(&Default::default());
    trip.write(1, "Maps/city", "norte", 0);
    let change = changed_in(trip.root(1).join("Maps"));
    // Only the file that changed is read again.
    assert_eq!(trip.check(&change), 5);
    let different = ("Maps/city", Status::ContentsDiffer);
    trip.assert_results(&[different, ("Maps/lake", Status::Same)]);
    assert_eq!(trip.check(&change), 0);

    // The folder was replaced as a whole.
    trip.write(1, "Maps/city", "north", 0);
    let replaced = TreeChange {
        replaced: [trip.root(1).join("Maps")].into(),
        ..Default::default()
    };
    assert_eq!(trip.check(&replaced), 5);
    let same = ("Maps/city", Status::Same);
    trip.assert_results(&[same, ("Maps/lake", Status::Same)]);

    // A new size or date is enough without a report.
    trip.write(1, "Maps/city", "north", HOUR);
    trip.assert_results(&[
        ("Maps/city", Status::NotChecked),
        ("Maps/lake", Status::Same),
    ]);
}

/// What was read before Stop stays, and nothing is read afterwards.
#[test]
fn stop_keeps_what_was_read() {
    let files = [("a", "text", 0), ("b", "text", 0)];
    let trip = Trip::new(&files, &files);
    let (sides, inside) = trip.read();
    let checking = Checking::default();
    checking.stop();
    let both = [&*sides[0], &*sides[1]];
    check_contents(both, &inside, &trip.contents, &checking);
    assert!(trip.contents.is_empty());
    trip.check(&Default::default());
    check_contents(both, &inside, &trip.contents, &checking);
    trip.assert_results(&[("a", Status::Same), ("b", Status::Same)]);
}

/// A link counts as what it leads to. A pipe would wait forever.
#[test]
fn links_are_followed_and_pipes_are_not_read() {
    let trip = Trip::new(&[("a", "text", 0)], &[("a", "text", 0)]);
    trip.write(0, "b", "text", 0);
    symlink(trip.root(1).join("a"), trip.root(1).join("b")).unwrap();
    trip.check(&Default::default());
    trip.assert_results(&[("a", Status::Same), ("b", Status::Same)]);

    let pipe = trip.root(0).join("pipe");
    let name = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
    // SAFETY: a valid path.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o644) }, 0);
    let file = ToRead {
        path: Arc::from(pipe.as_path()),
        facts: Facts {
            size: 0,
            modified: None,
        },
    };
    let read = read_file(&file, &Checking::default(), &Amount::default());
    assert_eq!(read.unwrap().read, None);
}

/// The same file that someone writes into while it is read.
#[test]
fn a_file_the_listing_does_not_show_is_not_noted() {
    let trip = Trip::new(&[("a", "text", 0)], &[("a", "text", 0)]);
    let (sides, _) = trip.read();
    let entry = &sides[0].entries[0];
    let file = ToRead {
        path: Arc::from(entry.path.as_path()),
        facts: Facts::of(entry).unwrap(),
    };
    let read = || read_file(&file, &Checking::default(), &Amount::default());
    assert!(read().unwrap().read.is_some());
    trip.write(0, "a", "a longer text", 0);
    assert_eq!(read(), None);
    trip.write(0, "a", "text", HOUR);
    assert_eq!(read(), None);
}
