use super::*;
use crate::ops::journal::copy_label;
use crate::ops::transfer::{self, Item, Mode, Request};
use crate::ops::trash::FolderTrash;
use std::fs;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    trash: FolderTrash,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir(root.join("Trash")).unwrap();
    let trash = FolderTrash(root.join("Trash"));
    Fixture {
        _dir: dir,
        root,
        trash,
    }
}

fn undo(f: &Fixture, record: &Record) -> Reversal {
    reverse(
        record,
        &f.trash,
        &Progress::default(),
        &CancelToken::default(),
    )
}

fn transfer(
    f: &Fixture,
    sources: &[PathBuf],
    dest: &Path,
    mode: Mode,
    policy: NamePolicy,
) -> Record {
    let req = Request {
        items: sources
            .iter()
            .map(|s| Item {
                source: s.clone(),
                policy,
            })
            .collect(),
        dest: dest.to_path_buf(),
        mode,
    };
    let out = transfer::run(
        &req,
        &f.trash,
        &Progress::default(),
        &CancelToken::default(),
    );
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    Record::from_outcome(copy_label(sources.len()), &out)
}

fn dirs(f: &Fixture) -> (PathBuf, PathBuf) {
    let (src, dst) = (f.root.join("src"), f.root.join("dst"));
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dst).unwrap();
    (src, dst)
}

#[test]
fn undo_of_a_copy_trashes_it_and_redo_brings_it_back() {
    let f = fixture();
    let (src, dst) = dirs(&f);
    fs::write(src.join("a.txt"), "a").unwrap();
    let record = transfer(&f, &[src.join("a.txt")], &dst, Mode::Copy, NamePolicy::Own);
    let undone = undo(&f, &record);
    assert_eq!(undone.done, 1);
    assert!(!dst.join("a.txt").exists());
    assert!(f.root.join("Trash/a.txt").exists());
    assert_eq!(
        message(Direction::Undo, &record.label, &undone).0,
        "Undid Copy of 1 item"
    );
    let redone = undo(&f, &undone.inverse);
    assert_eq!(redone.done, 1);
    assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "a");
    // And undo again (the redo's inverse).
    assert_eq!(undo(&f, &redone.inverse).done, 1);
    assert!(!dst.join("a.txt").exists());
}

#[test]
fn edited_copies_are_left_in_place() {
    let f = fixture();
    let (src, dst) = dirs(&f);
    fs::write(src.join("a.txt"), "a").unwrap();
    let record = transfer(&f, &[src.join("a.txt")], &dst, Mode::Copy, NamePolicy::Own);
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(dst.join("a.txt"), "edited").unwrap();
    let r = undo(&f, &record);
    assert_eq!((r.done, r.changed), (0, 1));
    assert!(dst.join("a.txt").exists());
    let (text, is_error) = message(Direction::Undo, &record.label, &r);
    assert_eq!(
        text,
        "Couldn't undo Copy of 1 item — changed since, so left in place"
    );
    assert!(is_error);
}

#[test]
fn moves_go_back_unless_the_spot_is_taken() {
    let f = fixture();
    let (src, dst) = dirs(&f);
    fs::write(src.join("a"), "a").unwrap();
    fs::write(src.join("b"), "b").unwrap();
    let record = transfer(
        &f,
        &[src.join("a"), src.join("b")],
        &dst,
        Mode::Move,
        NamePolicy::Own,
    );
    assert!(!src.join("a").exists());
    fs::write(src.join("b"), "new b").unwrap();
    let r = undo(&f, &record);
    assert_eq!((r.done, r.moved), (1, 1));
    assert_eq!(fs::read_to_string(src.join("a")).unwrap(), "a");
    assert_eq!(fs::read_to_string(src.join("b")).unwrap(), "new b");
    assert!(dst.join("b").exists());
    // Redo moves "a" again.
    assert_eq!(undo(&f, &r.inverse).done, 1);
    assert!(dst.join("a").exists());
}

#[test]
fn undo_of_replace_restores_the_old_item() {
    let f = fixture();
    let (src, dst) = dirs(&f);
    fs::write(src.join("c.txt"), "new").unwrap();
    fs::write(dst.join("c.txt"), "old").unwrap();
    let record = transfer(
        &f,
        &[src.join("c.txt")],
        &dst,
        Mode::Copy,
        NamePolicy::Replace,
    );
    assert_eq!(fs::read_to_string(dst.join("c.txt")).unwrap(), "new");
    let r = undo(&f, &record);
    assert_eq!(r.done, 2);
    assert_eq!(fs::read_to_string(dst.join("c.txt")).unwrap(), "old");
    // Redo: the old one goes to the Trash again, the new one comes back.
    let again = undo(&f, &r.inverse);
    assert_eq!(again.done, 2, "{:?}", again.failures);
    assert_eq!(fs::read_to_string(dst.join("c.txt")).unwrap(), "new");
}

#[test]
fn rename_swaps_revert_cleanly() {
    let f = fixture();
    let (dir, _) = dirs(&f);
    fs::write(dir.join("a"), "was a").unwrap();
    fs::write(dir.join("b"), "was b").unwrap();
    // A swap a↔b as batch rename would record it.
    let t = dir.join("t");
    fs::rename(dir.join("a"), &t).unwrap();
    fs::rename(dir.join("b"), dir.join("a")).unwrap();
    fs::rename(&t, dir.join("b")).unwrap();
    let mut record = Record::new("Rename of 2 items");
    record.steps.push(Step::Renamed {
        from: dir.join("a"),
        to: dir.join("b"),
    });
    record.steps.push(Step::Renamed {
        from: dir.join("b"),
        to: dir.join("a"),
    });
    let r = undo(&f, &record);
    assert_eq!(r.done, 2);
    assert_eq!(fs::read_to_string(dir.join("a")).unwrap(), "was a");
    assert_eq!(fs::read_to_string(dir.join("b")).unwrap(), "was b");
    assert_eq!(undo(&f, &r.inverse).done, 2);
    assert_eq!(fs::read_to_string(dir.join("a")).unwrap(), "was b");
}

#[test]
fn trashed_items_come_back_and_redo_respects_edits() {
    let f = fixture();
    let (dir, _) = dirs(&f);
    let item = dir.join("doc.txt");
    fs::write(&item, "doc").unwrap();
    let in_trash = f.trash.trash(&item).unwrap();
    let mut record = Record::new("Move to Trash of 1 item");
    record.steps.push(Step::Trashed {
        original: item.clone(),
        in_trash,
    });
    let r = undo(&f, &record);
    assert_eq!(r.done, 1);
    assert_eq!(fs::read_to_string(&item).unwrap(), "doc");
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&item, "edited").unwrap();
    let redo = undo(&f, &r.inverse);
    assert_eq!((redo.done, redo.changed), (0, 1));
    assert!(item.exists());
}

#[test]
fn unknown_trash_locations_are_reported() {
    let f = fixture();
    let mut record = Record::new("Move to Trash of 1 item");
    record.steps.push(Step::Trashed {
        original: f.root.join("x"),
        in_trash: None,
    });
    let r = undo(&f, &record);
    assert_eq!(r.done, 0);
    assert_eq!(r.failures.len(), 1);
}

#[test]
fn partial_moves_restore_removed_sources_first() {
    let f = fixture();
    let (src, dst) = dirs(&f);
    let source = src.join("tree");
    fs::create_dir_all(source.join("sub")).unwrap();
    fs::write(source.join("kept"), "kept").unwrap();
    let dest = dst.join("tree");
    fs::create_dir_all(dest.join("sub")).unwrap();
    fs::write(dest.join("kept"), "kept").unwrap();
    fs::write(dest.join("sub/gone"), "gone").unwrap();
    let mut record = Record::new("Partial move");
    record.steps.push(Step::PartlyMoved {
        source: source.clone(),
        dest: dest.clone(),
        fingerprint: fingerprint(&dest),
        removed: vec![PathBuf::from("sub/gone")],
    });
    let r = undo(&f, &record);
    assert_eq!(r.done, 1, "{:?}", r.failures);
    assert_eq!(fs::read_to_string(source.join("sub/gone")).unwrap(), "gone");
    assert!(!dest.exists());
}

#[test]
fn messages_name_what_happened() {
    let r = Reversal {
        inverse: Record::new("x"),
        done: 2,
        changed: 1,
        moved: 0,
        failures: vec![],
        cancelled: false,
    };
    assert_eq!(
        message(Direction::Undo, "Copy of 3 items", &r).0,
        "Undid Copy of 3 items; left 1 item changed since in place"
    );
    let moved = Reversal {
        done: 0,
        changed: 0,
        moved: 2,
        ..r
    };
    assert_eq!(
        message(Direction::Redo, "Move of 2 items", &moved).0,
        "Couldn't redo Move of 2 items — the items have moved since"
    );
    assert_eq!(with_more("first".into(), 3), "first (+2 more)");
}
