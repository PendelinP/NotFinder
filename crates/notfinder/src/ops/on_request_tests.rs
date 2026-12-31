//! Pastes from an app that fills its files only on request, as Royal TSX
//! does with files copied in a remote session (issue #123).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use nf_core::ops::transfer::{Item, NamePolicy};
use nf_core::ops::Mode;
use nf_macos::provider::{Answer, Provider};

use super::*;
use crate::ops::SystemTrash;
use crate::scripts::testdir::TestDir;

/// The size of the reporter's file.
fn report() -> String {
    "x".repeat(20_111)
}

/// The app's cache and the folder to paste into.
fn folders(tag: &str) -> (TestDir, PathBuf, PathBuf) {
    let dir = TestDir::new(tag);
    let (cache, dest) = (dir.path().join("cache"), dir.path().join("dest"));
    fs::create_dir(&dest).unwrap();
    (dir, cache, dest)
}

fn paste_with(sources: &[PathBuf], dest: &Path, mode: Mode, cancel: &CancelToken) -> Outcome {
    let request = Request {
        items: sources
            .iter()
            .map(|source| Item {
                source: source.clone(),
                policy: NamePolicy::Own,
            })
            .collect(),
        dest: dest.to_path_buf(),
        mode,
    };
    let progress = Progress::default();
    transfer(
        &[request],
        Contents::OnRequest,
        &SystemTrash,
        &progress,
        cancel,
    )
}

fn paste(sources: &[PathBuf], dest: &Path, mode: Mode) -> Outcome {
    paste_with(sources, dest, mode, &CancelToken::default())
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

#[test]
fn a_file_from_a_remote_session_arrives_with_its_contents() {
    let (_dir, cache, dest) = folders("provided-file");
    let file = cache.join("report.txt");
    let _app = Provider::new(&[(&file, &report())], Answer::Fills);
    let outcome = paste(&[file], &dest, Mode::Copy);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(size(&dest.join("report.txt")), 20_111);
}

#[test]
fn files_the_app_empties_after_reading_arrive_too() {
    let (_dir, cache, dest) = folders("provided-for-now");
    let file = cache.join("report.txt");
    let _app = Provider::new(&[(&file, &report())], Answer::FillsForNow);
    paste(&[file], &dest, Mode::Copy);
    assert_eq!(size(&dest.join("report.txt")), 20_111);
}

#[test]
fn files_inside_a_pasted_folder_arrive_with_their_contents() {
    let (_dir, cache, dest) = folders("provided-folder");
    let folder = cache.join("Project");
    let (a, b) = (folder.join("a.txt"), folder.join("deep/er/b.txt"));
    let app = Provider::new(&[(&a, "alpha"), (&b, "beta")], Answer::Fills);
    fs::write(folder.join("here.txt"), "already here").unwrap();
    fs::write(folder.join("empty.txt"), "").unwrap();
    let outcome = paste(&[folder], &dest, Mode::Copy);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let read = |name: &str| fs::read_to_string(dest.join("Project").join(name)).unwrap();
    assert_eq!(read("a.txt"), "alpha");
    assert_eq!(read("deep/er/b.txt"), "beta");
    assert_eq!(read("here.txt"), "already here");
    assert_eq!(read("empty.txt"), "");
    assert_eq!(app.asked(), 2);
}

#[test]
fn a_move_brings_the_contents_too() {
    let (_dir, cache, dest) = folders("provided-move");
    let file = cache.join("report.txt");
    let _app = Provider::new(&[(&file, &report())], Answer::Fills);
    let outcome = paste(std::slice::from_ref(&file), &dest, Mode::Move);
    assert_eq!(outcome.placed.len(), 1, "{:?}", outcome.problems);
    assert_eq!(size(&dest.join("report.txt")), 20_111);
    assert!(!file.exists());
}

#[test]
fn cancel_ends_the_wait_for_an_app_that_never_answers() {
    let (_dir, cache, dest) = folders("provided-hang");
    let file = cache.join("report.txt");
    let _app = Provider::new(&[(&file, &report())], Answer::Hangs);
    let cancel = CancelToken::default();
    let button = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        button.cancel();
    });
    let started = Instant::now();
    let outcome = paste_with(&[file], &dest, Mode::Copy, &cancel);
    assert!(outcome.cancelled);
    assert!(outcome.placed.is_empty() && outcome.problems.is_empty());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
}

#[test]
fn a_file_the_app_cant_provide_is_reported_and_the_others_arrive() {
    let (_dir, cache, dest) = folders("provided-fails");
    let (good, bad) = (cache.join("good.txt"), cache.join("bad.txt"));
    let _app = Provider::new(&[(&good, "good")], Answer::Fills);
    let _broken = Provider::new(&[(&bad, "bad")], Answer::Fails);
    let outcome = paste(&[bad.clone(), good], &dest, Mode::Copy);
    assert_eq!(
        fs::read_to_string(dest.join("good.txt")).unwrap(),
        "good",
        "{:?}",
        outcome.problems
    );
    assert!(!dest.join("bad.txt").exists());
    assert_eq!(outcome.failed, [bad]);
    assert_eq!(outcome.problems.len(), 1);
    assert!(
        outcome.problems[0].starts_with("Couldn't copy \u{201c}bad.txt\u{201d}: "),
        "{:?}",
        outcome.problems
    );
}

#[test]
fn uploads_send_the_contents() {
    let (_dir, cache, _dest) = folders("provided-upload");
    let file = cache.join("report.txt");
    let app = Provider::new(&[(&file, &report())], Answer::FillsForNow);
    let files = [file.clone()];
    let sent = upload(&files, Contents::OnRequest, UPLOAD_WAIT, || size(&file));
    assert_eq!(sent.unwrap(), 20_111);
    assert_eq!(app.asked(), 1);
}

#[test]
fn uploads_dont_wait_forever() {
    let (_dir, cache, _dest) = folders("provided-upload-hang");
    let file = cache.join("report.txt");
    let _app = Provider::new(&[(&file, &report())], Answer::Hangs);
    let limit = Duration::from_millis(300);
    let error = upload(&[file], Contents::OnRequest, limit, || ()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn only_files_from_other_apps_are_asked_for() {
    // Copied in NotFinder, and still what the pasteboard holds.
    assert_eq!(Contents::of_pasteboard(7, Some(7)), Contents::OnDisk);
    // Another app has copied since, or NotFinder never has.
    assert_eq!(Contents::of_pasteboard(8, Some(7)), Contents::OnRequest);
    assert_eq!(Contents::of_pasteboard(7, None), Contents::OnRequest);

    let (_dir, cache, _dest) = folders("provided-own");
    let file = cache.join("report.txt");
    let app = Provider::new(&[(&file, &report())], Answer::Fills);
    upload(&[file], Contents::OnDisk, UPLOAD_WAIT, || ()).unwrap();
    assert_eq!(app.asked(), 0);
}
