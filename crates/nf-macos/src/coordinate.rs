//! Coordinated reads (NSFileCoordinator): the way to files that another app
//! fills only on request (spec 20 "Files that arrive on request"). A remote
//! desktop app, for one, puts empty files on the pasteboard and fetches
//! their contents from the other computer once somebody asks for them.

use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2_foundation::{
    NSArray, NSError, NSFileAccessIntent, NSFileCoordinator, NSFileCoordinatorReadingOptions,
    NSOperationQueue,
};

use crate::files::file_url;

/// How often a wait looks at `stop`.
const POLL: Duration = Duration::from_millis(100);
/// `SF_DATALESS` in `<sys/stat.h>`: the kernel fetches these contents by
/// itself when the file is read.
const SF_DATALESS: u32 = 0x4000_0000;

/// Why the files weren't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// `stop` returned true before the files were there.
    Stopped,
    /// An app couldn't provide its file; the reason as macOS words it.
    Failed(String),
}

/// Ask the apps behind `sources` (files and whole folders) for their
/// contents, wait until they are there, then run `work` on this thread. The
/// contents are certain to be there only until `work` returns: an app may
/// empty its files again afterwards.
///
/// Blocks for as long as the apps need, or until `stop` returns true.
pub fn with_contents<T>(
    sources: &[PathBuf],
    stop: &dyn Fn() -> bool,
    work: impl FnOnce() -> T,
) -> Result<T, Refused> {
    let files = to_ask_for(sources, stop);
    if stop() {
        return Err(Refused::Stopped);
    }
    if files.is_empty() {
        return Ok(work());
    }
    let (granted, grant) = mpsc::channel();
    let (finished, finish) = mpsc::channel::<()>();
    // Called on the queue's thread; the access lasts until it returns, so it
    // waits there until `finished` is dropped.
    let accessor = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: nil, or an error that is valid during the call.
        let error = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string());
        if granted.send(error).is_ok() {
            finish.recv().ok();
        }
    });
    let coordinator = NSFileCoordinator::new();
    autoreleasepool(|_| {
        let intents: Vec<_> = files
            .iter()
            .map(|path| {
                NSFileAccessIntent::readingIntentWithURL_options(
                    &file_url(path),
                    NSFileCoordinatorReadingOptions::empty(),
                )
            })
            .collect();
        // SAFETY: the queue is our own, and the block holds only channels,
        // which may be used from another thread.
        unsafe {
            coordinator.coordinateAccessWithIntents_queue_byAccessor(
                &NSArray::from_retained_slice(&intents),
                &NSOperationQueue::new(),
                &accessor,
            );
        }
    });
    drop(accessor);
    loop {
        match grant.recv_timeout(POLL) {
            Ok(None) => break,
            Ok(Some(reason)) => return Err(Refused::Failed(reason)),
            Err(RecvTimeoutError::Timeout) if !stop() => {}
            Err(_) => {
                coordinator.cancel();
                return Err(Refused::Stopped);
            }
        }
    }
    let result = work();
    drop(finished);
    Ok(result)
}

/// The files to ask for: the sources themselves, and in folders every file
/// that has no contents. Asking for a folder doesn't reach the files in it,
/// and asking for all of them takes seconds in a large one.
fn to_ask_for(sources: &[PathBuf], stop: &dyn Fn() -> bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for source in sources {
        let Ok(meta) = std::fs::symlink_metadata(source) else {
            continue;
        };
        if meta.st_flags() & SF_DATALESS != 0 {
            continue;
        }
        if meta.is_dir() {
            files.push(source.clone());
            add_empty_files(source, &mut files, stop);
        } else if meta.is_file() {
            files.push(source.clone());
        }
    }
    files
}

fn add_empty_files(folder: &Path, files: &mut Vec<PathBuf>, stop: &dyn Fn() -> bool) {
    let Ok(children) = std::fs::read_dir(folder) else {
        return; // The copy reports it.
    };
    for child in children.flatten() {
        if stop() {
            return;
        }
        // Doesn't follow symlinks; they are copied as symlinks.
        let Ok(meta) = child.metadata() else {
            continue;
        };
        if meta.st_flags() & SF_DATALESS != 0 {
            continue;
        }
        if meta.is_dir() {
            add_empty_files(&child.path(), files, stop);
        } else if meta.is_file() && (meta.len() == 0 || meta.blocks() == 0) {
            files.push(child.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{Answer, Provider};
    use std::fs;
    use std::time::Instant;

    fn go() -> bool {
        false
    }

    #[test]
    fn asks_for_the_sources_and_the_empty_files_in_folders() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        fs::create_dir_all(path("folder/sub")).unwrap();
        fs::write(path("full.txt"), "x").unwrap();
        fs::write(path("folder/full.txt"), "x").unwrap();
        fs::write(path("folder/empty.txt"), "").unwrap();
        fs::write(path("folder/sub/empty.txt"), "").unwrap();
        std::os::unix::fs::symlink("empty.txt", path("folder/link")).unwrap();
        std::os::unix::fs::symlink("full.txt", path("link")).unwrap();
        let sources = ["full.txt", "folder", "link", "gone.txt"].map(path);
        let mut files = to_ask_for(&sources, &go);
        files.sort();
        let expected = [
            "folder",
            "folder/empty.txt",
            "folder/sub/empty.txt",
            "full.txt",
        ];
        assert_eq!(files, expected.map(path));
    }

    #[test]
    fn contents_are_there_while_the_work_runs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let app = Provider::new(&[(&file, "contents")], Answer::FillsForNow);
        let read = with_contents(std::slice::from_ref(&file), &go, || {
            // Long enough for the app to empty the file again if it could.
            std::thread::sleep(Duration::from_millis(200));
            fs::read_to_string(&file).unwrap()
        });
        assert_eq!(read.as_deref(), Ok("contents"));
        assert_eq!(app.asked(), 1);
    }

    #[test]
    fn a_stopped_wait_ends_and_leaves_the_file_to_others() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let app = Provider::new(&[(&file, "contents")], Answer::Hangs);
        let started = Instant::now();
        let stop = || started.elapsed() > Duration::from_millis(300);
        let result = with_contents(std::slice::from_ref(&file), &stop, || {
            panic!("nothing to work on")
        });
        assert_eq!(result, Err::<(), _>(Refused::Stopped));
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(app);
        let _app = Provider::new(&[(&file, "contents")], Answer::Fills);
        let read = with_contents(std::slice::from_ref(&file), &go, || {
            fs::read_to_string(&file).unwrap()
        });
        assert_eq!(read.as_deref(), Ok("contents"));
    }

    #[test]
    fn an_app_that_cant_provide_the_file_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let _app = Provider::new(&[(&file, "contents")], Answer::Fails);
        let result = with_contents(&[file], &go, || panic!("nothing to work on"));
        match result {
            Err::<(), _>(Refused::Failed(reason)) => assert!(!reason.is_empty()),
            other => panic!("{other:?}"),
        }
    }
}
