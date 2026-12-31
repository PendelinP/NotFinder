//! Tests for `inside.rs`.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use super::*;
use crate::compare::LeftOut;
use crate::listing::ListError;
use crate::sort::{SortKey, SortSpec};

const ROOTS: [&str; 2] = ["/Mac", "/Backup"];

/// Keep what was read of one folder.
fn put(inside: &mut Inside, side: usize, folder: &Path, other: &Path, read: &Side) {
    inside.put_all([Found {
        side,
        folder: folder.into(),
        other: other.into(),
        read: Arc::new(read.clone()),
    }]);
}

/// Two compared folders with everything in them.
struct Trees {
    tops: [Side; 2],
    inside: Inside,
}

/// Files as (path, size, day), folders as (path with "/" at the end, 0, 0).
/// The folders above them come by themselves.
fn trees(left: &[(&str, u64, u64)], right: &[(&str, u64, u64)]) -> Trees {
    let folders = [left, right].map(|items| {
        let mut folders: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        folders.entry(String::new()).or_default();
        for (path, size, day) in items {
            let is_folder = path.ends_with('/');
            let names: Vec<&str> = path.trim_end_matches('/').split('/').collect();
            for depth in 0..names.len() {
                let parent = names[..depth].join("/");
                let siblings = folders.entry(parent).or_default();
                if siblings.iter().any(|e| e.name == names[depth]) {
                    continue;
                }
                let is_dir = is_folder || depth + 1 < names.len();
                let mut entry = Entry::synthetic(names[depth], is_dir);
                if !is_dir {
                    entry.size = Some(*size);
                    let changed = Duration::from_secs(day * 86_400);
                    entry.modified = Some(SystemTime::UNIX_EPOCH + changed);
                }
                entry.is_package = is_dir && names[depth].ends_with(".app");
                siblings.push(entry);
                if is_dir {
                    folders.entry(names[..=depth].join("/")).or_default();
                }
            }
        }
        folders
    });
    let mut inside = Inside::default();
    let tops = [0, 1].map(|side| {
        let mut top = Side::complete(Vec::new());
        for (path, entries) in &folders[side] {
            let folder = PathBuf::from(ROOTS[side]).join(path);
            let mut entries = entries.clone();
            for entry in &mut entries {
                entry.path = folder.join(&entry.name);
            }
            let read = Side::complete(entries);
            if path.is_empty() {
                top = read;
                continue;
            }
            let other = PathBuf::from(ROOTS[1 - side]).join(path);
            put(&mut inside, side, &folder, &other, &read);
        }
        top
    });
    Trees { tops, inside }
}

fn trip() -> Trees {
    trees(
        &[
            ("budget.csv", 24, 21),
            ("Videos/arrival.mov", 900, 1),
            ("Videos/beach.mov", 800, 2),
            ("Videos/Raw/clip.mov", 700, 3),
            ("Maps/city.pdf", 30, 1),
            ("Diary/day1.txt", 1, 1),
        ],
        &[
            ("budget.csv", 21, 14),
            ("Videos/arrival.mov", 900, 1),
            ("Videos/Raw/clip.mov", 650, 9),
            ("Videos/Raw/old.mov", 5, 1),
            ("Maps/city.pdf", 30, 1),
        ],
    )
}

impl Trees {
    fn lay_out(&self, subfolders: bool) -> Layout {
        let [left, right] = &self.tops;
        let mut layout = lay_out(left, right, &self.inside, subfolders, &Default::default());
        let [left, right] = &layout.sides;
        let by_name = SortSpec {
            key: SortKey::Name,
            ..Default::default()
        };
        layout.comparison.sort(left, right, &by_name, false);
        layout
    }

    fn side_mut(&mut self, side: usize, folder: &str) -> &mut Side {
        let path = PathBuf::from(ROOTS[side]).join(folder);
        let folder = self.inside.sides[side]
            .folders
            .get_mut(path.as_path())
            .unwrap();
        Arc::make_mut(&mut folder.read)
    }

    fn forget(&mut self, side: usize, folder: &str) {
        let path = PathBuf::from(ROOTS[side]).join(folder);
        self.inside.forget(side, [path.as_path()]);
    }
}

/// The rows: the name on the left, or on the right where it is missing.
fn rows(layout: &Layout) -> Vec<(&str, Status)> {
    let name = |pair: &Pair| match (pair.left, pair.right) {
        (Some(ix), _) => layout.sides[0].entries[ix].name.as_str(),
        (None, Some(ix)) => layout.sides[1].entries[ix].name.as_str(),
        _ => unreachable!(),
    };
    let pairs = layout.comparison.pairs.iter();
    pairs.map(|pair| (name(pair), pair.status)).collect()
}

#[test]
fn a_folder_says_what_is_in_it() {
    let layout = trip().lay_out(false);
    assert_eq!(
        rows(&layout),
        [
            ("budget.csv", Status::LeftNewer),
            ("Diary", Status::OnlyLeft),
            ("Maps", Status::Same),
            ("Videos", Status::ContentsDiffer),
        ]
    );
    // beach.mov, clip.mov and old.mov.
    let inside: Vec<usize> = layout.comparison.pairs.iter().map(|p| p.inside).collect();
    assert_eq!(inside, [0, 0, 0, 3]);
    assert_eq!(layout.comparison.summary().not_checked, 0);
}

#[test]
fn a_folder_is_not_called_the_same_before_everything_in_it_was_compared() {
    // Nobody has looked into "Maps" on one side.
    for side in 0..2 {
        let mut trees = trip();
        trees.forget(side, "Maps");
        assert!(rows(&trees.lay_out(false)).contains(&("Maps", Status::NotChecked)));
    }
    // The only difference is deep inside.
    let mut trees = trees(
        &[("A/B/C/x", 1, 1), ("A/y", 1, 1)],
        &[("A/B/C/x", 1, 1), ("A/y", 1, 1)],
    );
    assert_eq!(rows(&trees.lay_out(false)), [("A", Status::Same)]);
    let date = trees.side_mut(0, "A/B/C");
    Arc::make_mut(&mut date.entries)[0].modified = Some(SystemTime::UNIX_EPOCH);
    assert_eq!(rows(&trees.lay_out(false)), [("A", Status::DateDiffers)]);
    trees.forget(1, "A/B/C");
    assert_eq!(rows(&trees.lay_out(false)), [("A", Status::NotChecked)]);
    *trees.side_mut(1, "A/B") = Side::failed(ListError::PermissionDenied);
    assert_eq!(rows(&trees.lay_out(false)), [("A", Status::Unknown)]);
    // One difference is enough, whatever else is unknown.
    Arc::make_mut(&mut trees.side_mut(0, "A").entries).pop();
    assert_eq!(rows(&trees.lay_out(false)), [("A", Status::ContentsDiffer)]);
}

#[test]
fn subfolders_show_the_items_inside() {
    let trees = trip();
    let layout = trees.lay_out(true);
    assert_eq!(
        rows(&layout),
        [
            ("budget.csv", Status::LeftNewer),
            ("Diary", Status::OnlyLeft),
            ("Maps/city.pdf", Status::Same),
            ("Videos/arrival.mov", Status::Same),
            ("Videos/beach.mov", Status::OnlyLeft),
            ("Videos/Raw/clip.mov", Status::RightNewer),
            ("Videos/Raw/old.mov", Status::OnlyRight),
        ]
    );
    let [left, right] = &layout.sides;
    let path = |side: &Side, name: &str| {
        let entry = side.entries.iter().find(|e| e.name == name);
        entry.unwrap().path.clone()
    };
    assert_eq!(
        path(left, "Videos/Raw/clip.mov"),
        PathBuf::from("/Mac/Videos/Raw/clip.mov")
    );
    assert_eq!(
        path(right, "Videos/Raw/clip.mov"),
        PathBuf::from("/Backup/Videos/Raw/clip.mov")
    );
    // The files inside can be copied; nothing is left out as a folder.
    let to_copy = layout.comparison.to_copy(left, |_| true);
    let names = to_copy
        .items
        .iter()
        .map(|&ix| left.entries[ix].name.as_str());
    let names: Vec<&str> = names.collect();
    assert_eq!(names, ["budget.csv", "Diary", "Videos/beach.mov"]);
    assert_eq!(to_copy.left_out, [(LeftOut::NewerInCopy, 1)]);
}

/// The totals and the folders' results must tell the same story.
#[test]
fn both_ways_count_the_same_differences() {
    let trees = trip();
    let folders = trees.lay_out(false).comparison;
    let counted: usize = folders
        .pairs
        .iter()
        .map(|p| p.inside.max(usize::from(p.status.is_difference())))
        .sum();
    let all = trees.lay_out(true).comparison.summary();
    assert_eq!(counted, all.not_same());
}

#[test]
fn some_folders_keep_their_row() {
    let mut trees = trees(
        &[
            ("Tool.app/Contents/Info.plist", 5, 1),
            ("Same.app/Contents/Info.plist", 5, 1),
            ("Private/a", 1, 1),
            ("Later/b", 1, 1),
            ("Empty/", 0, 0),
        ],
        &[
            ("Tool.app/Contents/Info.plist", 6, 9),
            ("Same.app/Contents/Info.plist", 5, 1),
            ("Private/a", 1, 1),
            ("Later/b", 1, 1),
            ("Empty/", 0, 0),
        ],
    );
    *trees.side_mut(1, "Private") = Side::failed(ListError::PermissionDenied);
    trees.forget(0, "Later");
    let layout = trees.lay_out(true);
    assert_eq!(
        rows(&layout),
        [
            ("Later", Status::NotChecked),
            ("Private", Status::Unknown),
            ("Same.app", Status::Same),
            ("Tool.app", Status::ContentsDiffer),
        ]
    );
    // An empty folder on both sides has nothing to show, but is the same.
    assert!(rows(&trees.lay_out(false)).contains(&("Empty", Status::Same)));
}

/// It broke off: what is only on the other side may be there.
#[test]
fn a_subfolder_that_was_read_halfway() {
    let mut trees = trip();
    trees.side_mut(1, "Videos").unfinished =
        Some(crate::compare::Unfinished::Failed(ListError::NotFound));
    let layout = trees.lay_out(true);
    assert!(rows(&layout).contains(&("Videos/beach.mov", Status::Unknown)));
    assert!(layout.comparison.incomplete);
    assert!(!trip().lay_out(true).comparison.incomplete);
}

#[test]
fn what_is_in_a_hidden_folder_is_hidden() {
    let items = [(".git/config", 1, 1), ("a", 1, 1)];
    let layout = trees(&items, &items[1..]).lay_out(true);
    let hidden = |layout: &Layout| -> Vec<(String, bool)> {
        let entries = layout.sides[0].entries.iter();
        entries.map(|e| (e.name.clone(), e.is_hidden)).collect()
    };
    let expected = [(".git".to_string(), true), ("a".to_string(), false)];
    assert_eq!(hidden(&layout), expected);
    let layout = trees(&items, &items).lay_out(true);
    let expected = [(".git/config".to_string(), true), ("a".to_string(), false)];
    assert_eq!(hidden(&layout), expected);
}

/// "Library" is hidden on the Mac, but the backup drive doesn't keep that.
/// The folder is in the list then, and so is what the copy lacks of it.
#[test]
fn a_folder_that_is_hidden_on_one_side_only_hides_nothing() {
    let mut trees = trees(
        &[("Library/a", 1, 1), ("Library/new", 1, 1)],
        &[("Library/a", 1, 1)],
    );
    let library = &mut Arc::make_mut(&mut trees.tops[0].entries)[0];
    library.is_hidden = true;
    let layout = trees.lay_out(true);
    assert_eq!(layout.sides[0].entries.len(), 2);
    assert!(layout.sides[0].entries.iter().all(|e| !e.is_hidden));
    let library = &mut Arc::make_mut(&mut trees.tops[1].entries)[0];
    library.is_hidden = true;
    let layout = trees.lay_out(true);
    assert!(layout.sides[0].entries.iter().all(|e| e.is_hidden));
}

#[test]
fn system_files_have_no_row_and_do_not_make_a_folder_different() {
    let trees = trees(
        &[("A/x", 1, 1), ("A/.DS_Store", 6, 1), ("B/y", 1, 1)],
        &[("A/x", 1, 1), ("A/@eaDir/x", 1, 1), ("B/y", 1, 1)],
    );
    let same = [("A", Status::Same), ("B", Status::Same)];
    assert_eq!(rows(&trees.lay_out(false)), same);
    let layout = trees.lay_out(true);
    assert_eq!(
        rows(&layout),
        [("A/x", Status::Same), ("B/y", Status::Same)]
    );
    assert_eq!(layout.sides[1].entries.len(), 2);
}

/// "videos" on the Mac is "Videos" on the drive: each side keeps its own
/// spelling, for the list and for what is copied.
#[test]
fn folders_whose_names_are_spelled_differently() {
    let mut trees = trees(&[("videos/a.mov", 1, 1)], &[("Videos/b.mov", 1, 1)]);
    for side in 0..2 {
        let [folder, other] = [["videos", "Videos"][side], ["videos", "Videos"][1 - side]];
        let [folder, other] = [
            PathBuf::from(ROOTS[side]).join(folder),
            PathBuf::from(ROOTS[1 - side]).join(other),
        ];
        let read = trees.inside.get(side, &folder).unwrap().clone();
        put(&mut trees.inside, side, &folder, &other, &read);
    }
    assert_eq!(
        rows(&trees.lay_out(true)),
        [
            ("videos/a.mov", Status::OnlyLeft),
            ("Videos/b.mov", Status::OnlyRight)
        ]
    );
    let other = trees.inside.counterpart(0, Path::new("/Mac/videos"));
    assert_eq!(other.unwrap().as_ref(), Path::new("/Backup/Videos"));
}

/// A folder that was deleted and comes back can have other contents.
#[test]
fn what_is_gone_is_forgotten() {
    let mut trees = trip();
    let raw = Path::new("/Mac/Videos/Raw");
    assert!(trees.inside.get(0, raw).is_some());
    let mut videos = Side::clone(trees.side_mut(0, "Videos"));
    let put = |inside: &mut Inside, read: &Side| {
        let (folder, other) = (Path::new("/Mac/Videos"), Path::new("/Backup/Videos"));
        put(inside, 0, folder, other, read);
    };
    put(&mut trees.inside, &videos);
    assert!(trees.inside.get(0, raw).is_some(), "nothing changed");
    Arc::make_mut(&mut videos.entries).retain(|entry| !entry.is_dir);
    put(&mut trees.inside, &videos);
    assert!(trees.inside.get(0, raw).is_none());
    assert!(trees
        .inside
        .get(1, Path::new("/Backup/Videos/Raw"))
        .is_some());

    // Forgetting a folder takes those below it along, and no others.
    let mut trees = trip();
    trees.forget(0, "Videos");
    assert!(trees.inside.get(0, raw).is_none());
    assert!(trees.inside.get(0, Path::new("/Mac/Maps")).is_some());
}

#[test]
fn swapped_sides() {
    let mut trees = trip();
    trees.tops.swap(0, 1);
    trees.inside.swap();
    assert_eq!(
        rows(&trees.lay_out(false)),
        [
            ("budget.csv", Status::RightNewer),
            ("Diary", Status::OnlyRight),
            ("Maps", Status::Same),
            ("Videos", Status::ContentsDiffer),
        ]
    );
}

/// The folders of `side` that have to be read again.
fn stale(inside: &Inside, side: usize) -> Vec<&Path> {
    let folders = inside.sides[side].folders.keys();
    let stale = |path: &&Arc<Path>| inside.fresh(side, path).is_none();
    let mut stale: Vec<&Path> = folders.filter(stale).map(|path| path.as_ref()).collect();
    stale.sort();
    stale
}

#[test]
fn folders_with_something_unread() {
    let mut trees = trip();
    trees.inside.mark_unread();
    assert!(!trees.inside.has_stale());
    *trees.side_mut(0, "Maps") = Side::failed(ListError::PermissionDenied);
    let file = &mut Arc::make_mut(&mut trees.side_mut(0, "Videos/Raw").entries)[0];
    (file.size, file.modified, file.mode) = (None, None, 0);
    trees.inside.mark_unread();
    assert_eq!(
        stale(&trees.inside, 0),
        [Path::new("/Mac/Maps"), Path::new("/Mac/Videos/Raw")]
    );
}

/// The old result is shown until the folder was read again. When nobody does
/// that, it isn't called the same any more.
#[test]
fn a_changed_folder_is_stale_until_it_is_read_again() {
    let mut trees = trip();
    let maps = |trees: &Trees| {
        let layout = trees.lay_out(false);
        let status = rows(&layout)[2];
        assert_eq!(status.0, "Maps");
        (status.1, layout.unread)
    };
    let path = Path::new("/Backup/Maps");
    trees.inside.mark(1, [path, Path::new("/Backup/Other")]);
    assert_eq!(stale(&trees.inside, 1), [path]);
    assert!(stale(&trees.inside, 0).is_empty());
    assert!(trees.inside.get(1, path).is_some() && trees.inside.fresh(1, path).is_none());
    assert_eq!(maps(&trees), (Status::Same, false));

    let mut read_again = trees.inside.clone();
    let read = read_again.get(1, path).unwrap().clone();
    put(&mut read_again, 1, path, Path::new("/Mac/Maps"), &read);
    assert!(read_again.fresh(1, path).is_some());
    assert!(!read_again.forget_stale());

    assert!(trees.inside.forget_stale());
    assert_eq!(maps(&trees), (Status::NotChecked, true));
    trees.inside.mark_all(0);
    assert_eq!(stale(&trees.inside, 0).len(), 4);
}

/// FAT and exFAT: macOS reports a change in "Grün" with a composed "ü", and
/// in "videos" for "Videos".
#[test]
fn a_change_is_found_however_the_folder_is_spelled() {
    let stored = "/Backup/Gru\u{308}n/Videos";
    let reported = "/Backup/Gr\u{fc}n/videos";
    let mut inside = Inside::default();
    for folder in [Path::new(stored), Path::new(stored).parent().unwrap()] {
        put(&mut inside, 1, folder, folder, &Side::complete(Vec::new()));
    }
    assert!(inside.knows(1, Path::new(reported)));
    assert!(!inside.knows(0, Path::new(reported)));
    inside.mark(1, [Path::new(reported)]);
    assert_eq!(stale(&inside, 1), [Path::new(stored)]);
    let above = Path::new(reported).parent().unwrap();
    inside.forget(1, [above]);
    assert!(inside.is_empty() && !inside.knows(1, Path::new(stored)));

    // Two folders on a drive that tells them apart.
    for folder in ["/Backup/a", "/Backup/A"] {
        let folder = Path::new(folder);
        put(&mut inside, 1, folder, folder, &Side::complete(Vec::new()));
    }
    inside.mark(1, [Path::new("/Backup/a")]);
    assert_eq!(stale(&inside, 1), [Path::new("/Backup/a")]);
}

/// "Raw" was deleted on a server after "Videos" was read: only the folder it
/// was in can tell.
#[test]
fn a_folder_that_could_not_be_opened_is_looked_for_again() {
    let mut trees = trip();
    *trees.side_mut(0, "Videos/Raw") = Side::failed(ListError::NotFound);
    trees.inside.mark_unread();
    let expected = ["/Mac/Videos", "/Mac/Videos/Raw"].map(Path::new);
    assert_eq!(stale(&trees.inside, 0), expected);
}

/// A drive with many folders goes away, or many folders lose one: that
/// happens on the main thread, and took seconds one by one.
#[test]
fn many_folders_are_forgotten_at_once() {
    let folder = |path: &Path, inside: &[&str]| {
        let entries = inside.iter().map(|name| Entry {
            path: path.join(name),
            ..Entry::synthetic(name, true)
        });
        Side::complete(entries.collect())
    };
    let days: Vec<String> = (0..2_000).map(|n| format!("Day {n}")).collect();
    let days: Vec<&str> = days.iter().map(String::as_str).collect();
    let (root, sub) = (Path::new("/Mac"), ["a", "b", "c", "d"]);
    let top = folder(root, &days);
    let read = |path: &Path, names: &[&str]| Found {
        side: 0,
        folder: path.into(),
        other: path.into(),
        read: Arc::new(folder(path, names)),
    };
    let mut inside = Inside::default();
    for day in top.entries.iter() {
        inside.put_all([read(&day.path, &sub)]);
        inside.put_all(sub.map(|name| read(&day.path.join(name), &[])));
    }
    let started = std::time::Instant::now();
    inside.put_all(top.entries.iter().map(|day| read(&day.path, &sub[1..])));
    assert_eq!(inside.sides[0].folders.len(), 2_000 * 4);
    assert_eq!(inside.sides[0].spelled.len(), 2_000 * 4);
    assert!(inside.follow(0, &top, &Side::complete(Vec::new())));
    assert!(inside.is_empty() && inside.sides[0].spelled.is_empty());
    assert!(started.elapsed() < Duration::from_millis(1_500));
}
