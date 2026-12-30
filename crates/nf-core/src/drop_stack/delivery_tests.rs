use super::*;
use crate::drop_stack::{redone, undone, DropStack, StackItem};
use crate::ops::trash::FolderTrash;
use crate::ops::undo::reverse;
use std::fs;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        for folder in ["a", "b", "dst", "Trash"] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        Fixture { _dir: dir, root }
    }

    /// Write a file that holds `text` and return its path.
    fn file(&self, path: &str, text: &str) -> PathBuf {
        let path = self.root.join(path);
        fs::write(&path, text).unwrap();
        path
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn there(&self, path: &str) -> bool {
        sys::exists(&self.root.join(path))
    }

    fn trash(&self) -> FolderTrash {
        FolderTrash(self.root.join("Trash"))
    }

    fn plan(&self, sources: &[PathBuf], force: Option<Mode>) -> Vec<Planned> {
        plan(sources, &self.root.join("dst"), force)
    }

    fn deliver(&self, sources: &[PathBuf], force: Option<Mode>, answers: &[Answer]) -> Report {
        let mut planned = self.plan(sources, force);
        assert_eq!(questions(&planned).len(), answers.len());
        settle(&mut planned, answers, false);
        self.run(&planned)
    }

    fn run(&self, planned: &[Planned]) -> Report {
        run(
            planned,
            &self.root.join("dst"),
            &self.trash(),
            &Progress::default(),
            &CancelToken::default(),
        )
    }

    fn undo(&self, record: &Record) -> crate::ops::undo::Reversal {
        reverse(
            record,
            &self.trash(),
            &Progress::default(),
            &CancelToken::default(),
        )
    }
}

fn steps(planned: &[Planned]) -> Vec<Step> {
    planned.iter().map(|p| p.step.clone()).collect()
}

fn reasons(report: &Report) -> Vec<Reason> {
    report.stayed.iter().map(|(_, r)| r.clone()).collect()
}

#[test]
fn delivers_from_several_folders_and_undoes_it_at_once() {
    let f = Fixture::new();
    let sources = [f.file("a/one", "1"), f.file("b/two", "2")];
    let report = f.deliver(&sources, None, &[]);
    // The same volume: moved, like any drag.
    assert_eq!(report.record().label, "Move of 2 items");
    assert!(report.stayed.is_empty());
    assert_eq!(report.delivered().count(), 2);
    assert!(f.there("dst/one") && f.there("dst/two") && !f.there("a/one"));
    let undone = f.undo(&report.record());
    assert_eq!((undone.done, undone.failures.len()), (2, 0));
    assert_eq!((f.read("a/one"), f.read("b/two")), ("1".into(), "2".into()));
}

#[test]
fn copies_when_forced() {
    let f = Fixture::new();
    let report = f.deliver(&[f.file("a/one", "1")], Some(Mode::Copy), &[]);
    assert_eq!(report.record().label, "Copy of 1 item");
    assert!(f.there("a/one") && f.there("dst/one"));
}

#[test]
fn what_cannot_go_stays() {
    let f = Fixture::new();
    let sources = [
        f.root.join("a/gone"),
        PathBuf::from("/Volumes/nf no such drive/x"),
        f.file("dst/here", ""),
        f.root.join("dst"),
        f.file("a/fine", ""),
    ];
    let planned = f.plan(&sources, Some(Mode::Move));
    let report = f.run(&planned);
    let mut got: Vec<_> = report.stayed.clone();
    got.sort_by_key(|(path, _)| sources.iter().position(|s| s == path));
    let expected = [
        Reason::Missing,
        Reason::NotConnected("nf no such drive".into()),
        Reason::AlreadyThere,
        Reason::IntoItself,
    ];
    assert_eq!(
        got.into_iter().map(|(_, r)| r).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(report.delivered().collect::<Vec<_>>(), [&sources[4]]);
}

#[test]
fn into_the_folder_it_came_from() {
    let f = Fixture::new();
    let here = f.file("dst/here.txt", "x");
    // A move has nothing to do, a copy is "name copy" as everywhere.
    let moved = f.deliver(std::slice::from_ref(&here), None, &[]);
    assert_eq!(reasons(&moved), [Reason::AlreadyThere]);
    assert!(moved.record().is_empty());
    let copied = f.deliver(&[here], Some(Mode::Copy), &[]);
    assert_eq!(copied.delivered().count(), 1);
    assert_eq!(f.read("dst/here copy.txt"), "x");
}

#[test]
fn a_taken_name_is_asked_about() {
    let f = Fixture::new();
    f.file("dst/x", "old");
    let source = [f.file("a/x", "new")];
    assert_eq!(
        steps(&f.plan(&source, None)),
        [Step::Ask(Conflict::InFolder)]
    );
    let skipped = f.deliver(&source, None, &[Answer::Skip]);
    assert_eq!(reasons(&skipped), [Reason::Skipped]);
    assert_eq!(
        (f.read("a/x"), f.read("dst/x")),
        ("new".into(), "old".into())
    );
    let both = f.deliver(&source, Some(Mode::Copy), &[Answer::KeepBoth]);
    assert_eq!(both.delivered().count(), 1);
    assert_eq!(
        (f.read("dst/x"), f.read("dst/x 2")),
        ("old".into(), "new".into())
    );
    let replaced = f.deliver(&source, None, &[Answer::Replace]);
    assert_eq!(
        (f.read("dst/x"), f.read("Trash/x")),
        ("new".into(), "old".into())
    );
    f.undo(&replaced.record());
    assert_eq!(
        (f.read("dst/x"), f.read("a/x")),
        ("old".into(), "new".into())
    );
}

#[test]
fn a_name_in_two_groups_is_asked_about() {
    let f = Fixture::new();
    // Names that are the same on the usual volume, written differently.
    let sources = [f.file("a/Über.txt", "a"), f.file("b/u\u{308}ber.TXT", "b")];
    let planned = f.plan(&sources, None);
    assert_eq!(
        steps(&planned),
        [Step::Go(NamePolicy::Own), Step::Ask(Conflict::OnTheWay)]
    );
}

#[test]
fn both_or_one_of_two_with_the_same_name() {
    // The answer, what arrives, and which file stays.
    for (answer, arrives, stays) in [
        (Answer::KeepBoth, "a", None),
        (Answer::Replace, "b", Some("a/x")),
        (Answer::Skip, "a", Some("b/x")),
    ] {
        let f = Fixture::new();
        let sources = [f.file("a/x", "a"), f.file("b/x", "b")];
        let report = f.deliver(&sources, None, &[answer]);
        assert_eq!(f.read("dst/x"), arrives, "{answer:?}");
        assert_eq!(f.there("dst/x 2"), stays.is_none(), "{answer:?}");
        let expected: Vec<_> = stays
            .map(|path| (f.root.join(path), Reason::Skipped))
            .into_iter()
            .collect();
        assert_eq!(report.stayed, expected);
        assert!(report.outcome.replaced.is_empty());
        let undone = f.undo(&report.record());
        assert!(undone.failures.is_empty(), "{:?}", undone.failures);
        assert_eq!((f.read("a/x"), f.read("b/x")), ("a".into(), "b".into()));
        assert!(!f.there("dst/x"), "{answer:?}");
        f.undo(&undone.inverse);
        assert_eq!(f.read("dst/x"), arrives, "redo after {answer:?}");
    }
}

#[test]
fn two_with_a_name_that_is_taken_in_the_folder() {
    // Answers for a/x and b/x, then what "x", "x 2" and the Trash hold.
    let (replace, both, skip) = (Answer::Replace, Answer::KeepBoth, Answer::Skip);
    for (answers, x, x2, trashed) in [
        // b/x takes the place a/x was given.
        ([replace, replace], "b", None, Some("old")),
        ([replace, both], "a", Some("b"), Some("old")),
        ([replace, skip], "a", None, Some("old")),
        // The one in the folder was to stay, whatever is said about a/x.
        ([both, replace], "old", Some("b"), None),
        ([skip, replace], "old", Some("b"), None),
        ([skip, both], "old", Some("b"), None),
        ([skip, skip], "old", None, None),
    ] {
        let f = Fixture::new();
        f.file("dst/x", "old");
        let sources = [f.file("a/x", "a"), f.file("b/x", "b")];
        let asked = [Step::Ask(Conflict::InFolder), Step::Ask(Conflict::OnTheWay)];
        assert_eq!(steps(&f.plan(&sources, None)), asked);
        let report = f.deliver(&sources, None, &answers);
        let held = |path: &str| f.there(path).then(|| f.read(path));
        let expected = [Some(x), x2, trashed].map(|text| text.map(str::to_string));
        assert_eq!(
            [held("dst/x"), held("dst/x 2"), held("Trash/x")],
            expected,
            "{answers:?}"
        );
        assert_eq!(report.delivered().count() + report.stayed.len(), 2);
        let undone = f.undo(&report.record());
        assert!(undone.failures.is_empty(), "{:?}", undone.failures);
        let back = ["dst/x", "a/x", "b/x"].map(|path| f.read(path));
        assert_eq!(back, ["old", "a", "b"], "{answers:?}");
    }
}

#[test]
fn the_last_replace_wins_among_three() {
    let f = Fixture::new();
    fs::create_dir(f.root.join("c")).unwrap();
    let sources = [f.file("a/x", "a"), f.file("b/x", "b"), f.file("c/x", "c")];
    let report = f.deliver(&sources, None, &[Answer::Replace, Answer::Replace]);
    assert_eq!(f.read("dst/x"), "c");
    assert_eq!(reasons(&report), [Reason::Skipped, Reason::Skipped]);
    assert!(f.there("a/x") && f.there("b/x"));
}

#[test]
fn questions_about_the_folder_come_first() {
    let f = Fixture::new();
    f.file("dst/y", "old");
    let sources = [
        f.file("a/x", ""),
        f.file("b/x", ""),
        f.file("a/y", "new"),
        f.file("a/z", ""),
    ];
    let mut planned = f.plan(&sources, None);
    assert_eq!(questions(&planned), [2, 1]);
    settle(&mut planned, &[Answer::Replace], false);
    assert_eq!(planned[2].step, Step::Go(NamePolicy::Replace));
    // Without an answer it stays.
    assert_eq!(planned[1].step, Step::Stay(Reason::Skipped));
    assert_eq!(moving(&planned), 3);
}

#[test]
fn a_file_goes_before_its_folder() {
    let f = Fixture::new();
    let folder = f.root.join("a/folder");
    fs::create_dir_all(folder.join("sub")).unwrap();
    let inner = f.file("a/folder/sub/x", "x");
    let report = f.deliver(&[folder.clone(), inner], None, &[]);
    assert!(report.stayed.is_empty());
    assert!(f.there("dst/x") && f.there("dst/folder/sub") && !f.there("dst/folder/sub/x"));
    let undone = f.undo(&report.record());
    assert_eq!(undone.done, 2, "{:?}", undone.failures);
    assert_eq!(f.read("a/folder/sub/x"), "x");
}

#[test]
fn a_folder_that_is_gone_keeps_everything() {
    let f = Fixture::new();
    let sources = [f.file("a/x", ""), f.file("b/y", "")];
    let planned = f.plan(&sources, Some(Mode::Move));
    fs::remove_dir(f.root.join("dst")).unwrap();
    let report = f.run(&planned);
    assert_eq!(reasons(&report), [Reason::Failed, Reason::Failed]);
    assert!(report.record().is_empty());
    assert!(f.there("a/x") && f.there("b/y"));
}

#[test]
fn cancelling_keeps_the_rest() {
    let f = Fixture::new();
    let planned = f.plan(&[f.file("a/x", ""), f.file("b/y", "")], None);
    let cancel = CancelToken::default();
    cancel.cancel();
    let report = run(
        &planned,
        &f.root.join("dst"),
        &f.trash(),
        &Progress::default(),
        &cancel,
    );
    assert_eq!(reasons(&report), [Reason::Cancelled, Reason::Cancelled]);
    assert!(f.there("a/x"));
}

#[test]
fn a_file_that_vanished_after_planning_stays() {
    let f = Fixture::new();
    let sources = [f.file("a/x", ""), f.file("b/y", "")];
    let planned = f.plan(&sources, None);
    fs::remove_file(&sources[0]).unwrap();
    // And one took the name in the folder meanwhile: never overwritten.
    f.file("dst/y", "other");
    let report = f.run(&planned);
    assert_eq!(reasons(&report), [Reason::Failed, Reason::Failed]);
    assert_eq!(f.read("dst/y"), "other");
    assert!(f.there("b/y"));
}

#[test]
fn the_stack_follows_undo_and_redo() {
    let f = Fixture::new();
    let sources = [f.file("a/one", "1"), f.file("a/two", "2")];
    let mut stack = DropStack::default();
    let item = |path: &PathBuf| StackItem {
        path: path.clone(),
        folder: false,
    };
    stack.add(sources.iter().map(item).collect());
    let before = stack.clone();
    let report = f.deliver(&sources, None, &[]);
    let delivered: Vec<PathBuf> = report.delivered().cloned().collect();
    let mut record = report.record();
    record.from_stack = stack.take(&delivered);
    assert!(stack.is_empty());

    let reversal = f.undo(&record);
    stack.put_back(&undone(&reversal.inverse.from_stack));
    assert_eq!(stack, before);

    let reversal = f.undo(&reversal.inverse);
    let gone = redone(&reversal.inverse.from_stack, reversal.failures.is_empty());
    stack.take(gone.iter().flat_map(|g| g.paths()));
    assert!(stack.is_empty());
}
