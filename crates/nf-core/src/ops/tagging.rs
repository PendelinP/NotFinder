//! Adding and removing Finder tags on files, undoable (spec 40 F38).

use std::io;
use std::path::{Path, PathBuf};

use nf_i18n::tf;

use super::journal::{tag_label, Record, Step};
use super::progress::CancelToken;
use super::sys;
use crate::tags::{self, ColorNames, Stored, TagChange};

#[derive(Debug)]
pub struct Tagging {
    /// The items whose tags changed; those that had it that way already
    /// aren't in it.
    pub record: Record,
    pub failures: Vec<String>,
}

/// Apply `change` to the tags each of `paths` has now. Blocks.
pub fn change_tags(
    paths: &[PathBuf],
    change: &TagChange,
    names: &ColorNames,
    cancel: &CancelToken,
) -> Tagging {
    let mut steps = Vec::new();
    let mut failures = Vec::new();
    for path in paths {
        if cancel.is_cancelled() {
            break;
        }
        match change_one(path, change, names) {
            Ok(step) => steps.extend(step),
            Err(e) => failures.push(failure(path, &e)),
        }
    }
    let mut record = Record::new(tag_label(steps.len()));
    record.steps = steps;
    Tagging { record, failures }
}

fn change_one(path: &Path, change: &TagChange, names: &ColorNames) -> io::Result<Option<Step>> {
    let before = tags::load(path)?;
    let old = before.tags(names);
    let new = change.apply(&old);
    if new == old {
        return Ok(None);
    }
    let after = Stored::from_tags(&new);
    tags::save(path, &after)?;
    Ok(Some(Step::Tagged {
        path: path.to_path_buf(),
        before,
        after,
    }))
}

pub(super) fn failure(path: &Path, err: &io::Error) -> String {
    tf!(
        "Couldn't change the tags of “{}”: {}",
        crate::entry::display_name(path),
        sys::reason_at(err, path)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::trash::FolderTrash;
    use crate::ops::undo::{reverse, Reversal};
    use crate::ops::Progress;
    use crate::tags::Tag;
    use std::fs;

    struct Files {
        dir: tempfile::TempDir,
        paths: Vec<PathBuf>,
    }

    fn files(names: &[&str]) -> Files {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = names.iter().map(|n| dir.path().join(n)).collect();
        for path in &paths {
            fs::write(path, "x").unwrap();
        }
        Files { dir, paths }
    }

    fn run(paths: &[PathBuf], change: TagChange) -> Tagging {
        change_tags(
            paths,
            &change,
            &ColorNames::default(),
            &CancelToken::default(),
        )
    }

    fn undo(f: &Files, record: &Record) -> Reversal {
        reverse(
            record,
            &FolderTrash(f.dir.path().join("Trash")),
            &Progress::default(),
            &CancelToken::default(),
        )
    }

    fn names(path: &Path) -> Vec<String> {
        let tags = tags::load(path).unwrap().tags(&ColorNames::default());
        tags.into_iter().map(|t| t.name).collect()
    }

    fn red() -> TagChange {
        TagChange::Add(Tag::new("Red", 6))
    }

    #[test]
    fn undo_and_redo_give_every_item_its_own_tags_back() {
        let f = files(&["a", "b"]);
        run(&f.paths[..1], TagChange::Add(Tag::new("Invoice", 0)));
        let done = run(&f.paths, red());
        assert!(done.failures.is_empty());
        assert_eq!(done.record.label, "Tag Change of 2 items");
        let cleared = run(&f.paths, TagChange::RemoveAll);
        assert!(names(&f.paths[0]).is_empty());

        let undone = undo(&f, &cleared.record);
        assert_eq!(undone.done, 2);
        assert_eq!(names(&f.paths[0]), ["Invoice", "Red"]);
        assert_eq!(names(&f.paths[1]), ["Red"]);
        undo(&f, &done.record);
        assert_eq!(names(&f.paths[0]), ["Invoice"]);
        assert!(names(&f.paths[1]).is_empty());
        undo(&f, &undo(&f, &run(&f.paths, red()).record).inverse);
        assert_eq!(names(&f.paths[0]), ["Invoice", "Red"]);
    }

    #[test]
    fn an_edit_is_undone_in_one_step() {
        let f = files(&["a", "b"]);
        run(&f.paths[..1], red());
        let edit = TagChange::edit(
            vec![Tag::new("Blue", 4), Tag::new("Work", 0)],
            vec!["Red".into()],
        );
        let done = run(&f.paths, edit.unwrap());
        assert_eq!(names(&f.paths[0]), ["Blue", "Work"]);
        assert_eq!(names(&f.paths[1]), ["Blue", "Work"]);
        assert_eq!(undo(&f, &done.record).done, 2);
        assert_eq!(names(&f.paths[0]), ["Red"]);
        assert!(names(&f.paths[1]).is_empty());
    }

    #[test]
    fn items_that_have_it_already_are_not_recorded() {
        let f = files(&["a", "b"]);
        run(&f.paths[..1], red());
        let done = run(&f.paths, red());
        assert_eq!(done.record.steps.len(), 1);
        assert!(run(&f.paths, red()).record.is_empty());
    }

    #[test]
    fn undo_leaves_tags_that_changed_since_and_misses_gone_items() {
        let f = files(&["a", "b"]);
        let done = run(&f.paths, red());
        run(&f.paths[..1], TagChange::Add(Tag::new("Later", 0)));
        fs::remove_file(&f.paths[1]).unwrap();
        let undone = undo(&f, &done.record);
        assert_eq!((undone.done, undone.changed, undone.moved), (0, 1, 1));
        assert_eq!(names(&f.paths[0]), ["Red", "Later"]);
    }

    #[test]
    fn undo_and_redo_work_after_icloud_drive_turned_the_colours_gray() {
        let f = files(&["a"]);
        let gray = |names: &[&str]| {
            let tags: Vec<Tag> = names.iter().map(|n| Tag::new(*n, tags::GRAY)).collect();
            tags::save(&f.paths[0], &Stored::from_tags(&tags)).unwrap();
        };
        run(&f.paths, red());
        gray(&["Red"]);
        let done = run(&f.paths, TagChange::Add(Tag::new("Blue", 4)));
        gray(&["Red", "Blue"]);
        let undone = undo(&f, &done.record);
        assert_eq!((undone.done, undone.changed), (1, 0));
        assert_eq!(names(&f.paths[0]), ["Red"]);
        assert_eq!(undo(&f, &undone.inverse).done, 1);
        assert_eq!(names(&f.paths[0]), ["Red", "Blue"]);
        // Having the tag already is no change, gray or not.
        gray(&["Red", "Blue"]);
        assert!(run(&f.paths, red()).record.is_empty());
    }

    #[test]
    fn failures_name_the_item_and_the_rest_goes_on() {
        let f = files(&["a"]);
        let gone = f.dir.path().join("gone");
        let done = run(&[gone, f.paths[0].clone()], red());
        assert_eq!(
            done.failures,
            ["Couldn't change the tags of “gone”: it no longer exists"]
        );
        assert_eq!(done.record.steps.len(), 1);
    }
}
