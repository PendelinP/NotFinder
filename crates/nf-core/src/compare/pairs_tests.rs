//! Tests for `pairs.rs`.

use std::time::SystemTime;

use super::*;
use crate::compare::{LeftOut, Reading, Unfinished};
use crate::listing::ListError;
use crate::sort::{SortDirection, SortKey};

/// A file of `size` bytes, changed on day `day`.
fn file(name: &str, size: u64, day: u64) -> Entry {
    let mut entry = Entry::synthetic(name, false);
    entry.size = Some(size);
    entry.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(day * 86_400));
    entry
}

fn folder(name: &str) -> Entry {
    Entry::synthetic(name, true)
}

/// The folders of the mockups in issue #52.
fn trip() -> (Side, Side) {
    let master = vec![
        file("route.pdf", 1200, 30),
        file("packing-list.txt", 1800, 32),
        folder("Videos"),
        file("budget.csv", 2400, 90),
        file("hotel-booking.pdf", 348, 28),
        file("IMG_3281.jpg", 4100, 42),
        file("IMG_3282.jpg", 3800, 42),
        file("IMG_3283.jpg", 4400, 43),
    ];
    let copy = vec![
        file("boarding-pass.pdf", 212, 31),
        file("budget.csv", 2100, 83),
        file("hotel-booking.pdf", 348, 28),
        file("IMG_3281.jpg", 4100, 42),
        file("IMG_3282.jpg", 3800, 77),
        file("packing-list.txt", 2000, 39),
        file("route.pdf", 940, 30),
        folder("Videos"),
    ];
    (Side::complete(master), Side::complete(copy))
}

/// The rows as they appear: left name, right name, status.
fn rows<'a>(left: &'a Side, right: &'a Side, options: &Options) -> Vec<(&'a str, &'a str, Status)> {
    let name = |side: &'a Side, ix: Option<usize>| ix.map_or("", |ix| &side.entries[ix].name);
    compare(left, right, options)
        .pairs
        .iter()
        .map(|p| (name(left, p.left), name(right, p.right), p.status))
        .collect()
}

#[test]
fn rows_line_up_with_gaps() {
    let (left, right) = trip();
    assert_eq!(
        rows(&left, &right, &Options::default()),
        [
            ("Videos", "Videos", Status::NotChecked),
            ("", "boarding-pass.pdf", Status::OnlyRight),
            ("budget.csv", "budget.csv", Status::LeftNewer),
            ("hotel-booking.pdf", "hotel-booking.pdf", Status::Same),
            ("IMG_3281.jpg", "IMG_3281.jpg", Status::Same),
            ("IMG_3282.jpg", "IMG_3282.jpg", Status::DateDiffers),
            ("IMG_3283.jpg", "", Status::OnlyLeft),
            ("packing-list.txt", "packing-list.txt", Status::RightNewer),
            ("route.pdf", "route.pdf", Status::SizeDiffers),
        ]
    );
}

#[test]
fn a_pair_stays_one_row_in_every_order() {
    let (left, right) = trip();
    for key in SortKey::ALL {
        for direction in [SortDirection::Ascending, SortDirection::Descending] {
            for folders_first in [true, false] {
                let options = Options {
                    sort: SortSpec { key, direction },
                    folders_first,
                    ..Default::default()
                };
                let pairs = compare(&left, &right, &options).pairs;
                assert_eq!(pairs.len(), 9, "{key:?}");
                let mut lefts: Vec<_> = pairs.iter().filter_map(|p| p.left).collect();
                let mut rights: Vec<_> = pairs.iter().filter_map(|p| p.right).collect();
                lefts.sort();
                rights.sort();
                assert_eq!(lefts, (0..8).collect::<Vec<_>>(), "{key:?}");
                assert_eq!(rights, (0..8).collect::<Vec<_>>(), "{key:?}");
            }
        }
    }
    let by_size = Options {
        sort: SortSpec {
            key: SortKey::Size,
            direction: SortDirection::Descending,
        },
        ..Default::default()
    };
    // route.pdf goes by the 1,200 bytes on the left, not the 940 on the right.
    let rows = rows(&left, &right, &by_size);
    let position = |name| rows.iter().position(|r| r.0 == name || r.1 == name);
    assert!(position("route.pdf") < position("hotel-booking.pdf"));
    assert_eq!(rows[0].0, "IMG_3283.jpg");
}

#[test]
fn swapping_the_sides_mirrors_the_result() {
    let (left, right) = trip();
    let mirrored = |status| match status {
        Status::OnlyLeft => Status::OnlyRight,
        Status::OnlyRight => Status::OnlyLeft,
        Status::LeftNewer => Status::RightNewer,
        Status::RightNewer => Status::LeftNewer,
        other => other,
    };
    let there = rows(&left, &right, &Options::default());
    let back: Vec<_> = rows(&right, &left, &Options::default())
        .into_iter()
        .map(|(l, r, status)| (r, l, mirrored(status)))
        .collect();
    assert_eq!(there, back);
}

#[test]
fn a_read_error_never_looks_like_missing_files() {
    let (left, right) = trip();
    let lost = ListError::Other("the server didn't answer".into());

    // Nothing could be read on the right.
    let gone = Side::failed(lost.clone());
    let comparison = compare(&left, &gone, &Options::default());
    assert_eq!(comparison.pairs.len(), left.entries.len());
    assert!(comparison.pairs.iter().all(|p| p.status == Status::Unknown));
    let picked = comparison.to_copy(&left, |_| true);
    assert!(picked.items.is_empty());
    assert_eq!(picked.left_out, [(LeftOut::NotCompared, 8)]);

    // The connection dropped halfway: what arrived is compared, the rest is
    // unknown. What is only on the right really isn't on the left.
    let partial = Side {
        unfinished: Some(Unfinished::Failed(lost)),
        ..Side::complete(right.entries[..3].to_vec())
    };
    let rows = rows(&left, &partial, &Options::default());
    assert!(rows.iter().all(|r| r.2 != Status::OnlyLeft));
    assert!(rows.contains(&("budget.csv", "budget.csv", Status::LeftNewer)));
    assert!(rows.contains(&("", "boarding-pass.pdf", Status::OnlyRight)));
    assert!(rows.contains(&("IMG_3281.jpg", "", Status::Unknown)));
    assert_eq!(rows.iter().filter(|r| r.2 == Status::Unknown).count(), 6);
}

#[test]
fn an_unreadable_item_is_unknown_and_the_others_are_not() {
    let (left, mut right) = trip();
    let unreadable = &mut std::sync::Arc::make_mut(&mut right.entries)[2];
    (unreadable.size, unreadable.modified) = (None, None);
    let summary = compare(&left, &right, &Options::default()).summary();
    assert_eq!((summary.unknown, summary.only_left), (1, 1));
}

#[test]
fn case_counts_only_if_both_sides_tell_it_apart() {
    let side = |name, case_sensitive| Side {
        case_sensitive,
        ..Side::complete(vec![file(name, 1, 1)])
    };
    for (left, right, count) in [(true, true, 2), (true, false, 1), (false, false, 1)] {
        let (left, right) = (side("A.txt", left), side("a.txt", right));
        let pairs = compare(&left, &right, &Options::default()).pairs;
        assert_eq!(pairs.len(), count);
    }
}

#[test]
fn system_files_do_not_count() {
    let left = Side::complete(vec![
        file("a.jpg", 1, 1),
        file(".DS_Store", 6148, 1),
        file("._b.jpg", 9, 1),
    ]);
    let right = Side::complete(vec![
        file("a.jpg", 1, 1),
        file("._a.jpg", 4096, 1),
        folder("@eaDir"),
    ]);
    let comparison = compare(&left, &right, &Options::default());
    let summary = comparison.summary();
    let expected = Summary {
        same: 1,
        only_left: 1, // Without its b.jpg it is an ordinary file.
        ..Default::default()
    };
    assert_eq!(summary, expected);
    assert_eq!(comparison.pairs.len(), 5, "they are still there");
}

fn picked<'a>(
    left: &'a Side,
    right: &Side,
    is_shown: impl Fn(&str) -> bool,
) -> (Vec<&'a str>, Vec<(LeftOut, usize)>) {
    let comparison = compare(left, right, &Options::default());
    let name = |pair: &Pair| entry_of(pair, left, right).name.clone();
    let to_copy = comparison.to_copy(left, |pair| is_shown(&name(pair)));
    let names = to_copy
        .items
        .iter()
        .map(|&ix| left.entries[ix].name.as_str());
    (names.collect(), to_copy.left_out)
}

/// The button's promise in issue #52.
#[test]
fn what_the_button_selects_and_what_it_leaves_out() {
    let (left, right) = trip();
    let (names, left_out) = picked(&left, &right, |_| true);
    assert_eq!(names, ["budget.csv", "IMG_3283.jpg", "route.pdf"]);
    assert_eq!(
        left_out,
        [
            (LeftOut::NewerInCopy, 1),       // packing-list.txt
            (LeftOut::OnlyDateDiffers, 1),   // IMG_3282.jpg
            (LeftOut::FolderOnBothSides, 1), // Videos
        ]
    );
    assert_eq!(picked(&left, &left, |_| true).0, [""; 0]);
}

#[test]
fn a_missing_folder_is_selected_as_a_whole() {
    let left = Side::complete(vec![folder("Maps"), folder("Videos"), folder("notes")]);
    let right = Side::complete(vec![folder("Videos"), file("notes", 1, 1)]);
    let (names, left_out) = picked(&left, &right, |_| true);
    assert_eq!(names, ["Maps"]);
    assert_eq!(
        left_out,
        [(LeftOut::FolderOnBothSides, 1), (LeftOut::FolderAndFile, 1)]
    );
}

#[test]
fn only_rows_in_the_list_are_selected() {
    let (left, right) = trip();
    let (names, left_out) = picked(&left, &right, |name| name.starts_with("IMG"));
    assert_eq!(names, ["IMG_3283.jpg"]);
    // The other reasons count the rows that are shown, too.
    assert_eq!(
        left_out,
        [(LeftOut::OnlyDateDiffers, 1), (LeftOut::NotShown, 2)]
    );
}

#[test]
fn hidden_items_are_listed_only_on_request() {
    let hidden = |name| {
        let mut entry = file(name, 1, 1);
        entry.is_hidden = true;
        entry
    };
    let left = Side::complete(vec![hidden(".zshrc"), hidden("marked"), file("a", 1, 1)]);
    // FAT has no mark for hidden files.
    let right = Side::complete(vec![file("marked", 1, 1), hidden(".DS_Store")]);
    let listed = |show_hidden| -> Vec<String> {
        let pairs = compare(&left, &right, &Options::default()).pairs;
        let listed = pairs
            .iter()
            .filter(|p| p.is_listed(&left, &right, show_hidden));
        listed
            .map(|p| entry_of(p, &left, &right).name.clone())
            .collect()
    };
    assert_eq!(listed(false), ["a", "marked"]);
    assert_eq!(listed(true), [".zshrc", "a", "marked"]);
}

#[test]
fn totals() {
    let (left, right) = trip();
    let mut comparison = compare(&left, &right, &Options::default());
    let expected = Summary {
        same: 2,
        only_left: 1,
        only_right: 1,
        different: 3,
        other_date: 1,
        renamed: 0,
        not_checked: 1,
        unknown: 0,
        incomplete: false,
    };
    assert_eq!(comparison.summary(), expected);
    assert_eq!(expected.not_same(), 7);
    let without_folders = comparison.summary_of(|p| p.status != Status::NotChecked);
    assert_eq!((without_folders.not_checked, without_folders.same), (0, 2));

    // Someone looked into Videos.
    comparison.pairs[0].status = Summary {
        same: 7,
        only_left: 1,
        ..Default::default()
    }
    .folder_status();
    let summary = comparison.summary();
    assert_eq!((summary.different, summary.not_checked), (4, 0));
}

#[test]
fn what_a_folder_is_marked_with() {
    let same = Summary {
        same: 3,
        ..Default::default()
    };
    let with = |change: fn(&mut Summary)| {
        let mut summary = same;
        change(&mut summary);
        summary.folder_status()
    };
    assert_eq!(Summary::default().folder_status(), Status::Same);
    assert_eq!(same.folder_status(), Status::Same);
    assert_eq!(with(|s| s.other_date = 1), Status::DateDiffers);
    assert_eq!(with(|s| s.different = 1), Status::ContentsDiffer);
    assert_eq!(with(|s| s.only_right = 1), Status::ContentsDiffer);
    // Not everything was looked at, so it can't be "same" …
    assert_eq!(with(|s| s.not_checked = 1), Status::NotChecked);
    assert_eq!(with(|s| s.unknown = 1), Status::Unknown);
    assert_eq!(with(|s| s.incomplete = true), Status::Unknown);
    // … but one difference settles it.
    let lost_later = |s: &mut Summary| (s.unknown, s.only_left, s.incomplete) = (5, 1, true);
    assert_eq!(with(lost_later), Status::ContentsDiffer);
}

#[test]
fn two_unreadable_folders_are_not_the_same() {
    let gone = Side::failed(ListError::PermissionDenied);
    let summary = compare(&gone, &gone, &Options::default()).summary();
    assert_eq!(summary.folder_status(), Status::Unknown);
}

#[test]
fn compares_real_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = (dir.path().join("Mac"), dir.path().join("Backup"));
    for side in [&left, &right] {
        std::fs::create_dir_all(side.join("Videos")).unwrap();
        std::fs::write(side.join("same.txt"), "hello").unwrap();
    }
    std::fs::write(left.join("new.txt"), "x").unwrap();
    // "Grün.txt", composed on one side and decomposed on the other.
    std::fs::write(left.join("Gr\u{fc}n.txt"), "x").unwrap();
    std::fs::write(right.join("Gru\u{308}n.txt"), "xyz").unwrap();
    // Copied a second later than it was changed.
    let changed = std::fs::metadata(left.join("same.txt")).unwrap();
    let later = changed.modified().unwrap() + Duration::from_secs(1);
    let copy = std::fs::File::options()
        .write(true)
        .open(right.join("same.txt"))
        .unwrap();
    copy.set_modified(later).unwrap();

    let read = |dir: &std::path::Path| Side::read(dir, &Reading::default());
    let (left, right) = (read(&left), read(&right));
    let comparison = compare(&left, &right, &Options::default());
    let statuses: Vec<_> = comparison.pairs.iter().map(|p| p.status).collect();
    assert_eq!(
        statuses,
        [
            Status::NotChecked,  // Videos
            Status::SizeDiffers, // Grün.txt
            Status::OnlyLeft,    // new.txt
            Status::Same,        // same.txt
        ]
    );
}
