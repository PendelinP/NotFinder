//! Files that another app only promises while they are dragged (issue #151):
//! a message from Mail, a picture from Photos, an attachment. There is no
//! file yet, the app writes it into a folder of our choice once the drag is
//! dropped. GPUI knows nothing but finished files, so `drag.rs` shows it a
//! stand-in, and the app asks here what a drop really brings.
//!
//! Everything but [`Receiving`] belongs to the main thread.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use block2::RcBlock;
use objc2::exception;
use objc2::rc::{autoreleasepool, Retained};
use objc2::ClassType;
use objc2_app_kit::{NSFilePromiseReceiver, NSPasteboard, NSView};
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSMutableArray, NSOperationQueue, NSString, NSURL,
};

use crate::files::{file_url, url_path};

/// The pasteboard type of finished files, the only one GPUI asks for.
pub(crate) const FILENAMES: &str = "NSFilenamesPboardType";

/// How often a wait looks at `stop`.
const POLL: Duration = Duration::from_millis(100);

thread_local! {
    /// The drag over the window carries promised files.
    static OVER: Cell<bool> = const { Cell::new(false) };
    /// What the drop that is being handled brings.
    static DROPPED: RefCell<Vec<Retained<NSFilePromiseReceiver>>> =
        const { RefCell::new(Vec::new()) };
    /// See [`simulate`].
    static SIMULATED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Developer tool (`synthetic.rs`): the next drop brings files with these
/// names, written here. AppKit hands out promised files during a real drag
/// only, which follows the real pointer.
pub(crate) fn simulate(names: Vec<String>) {
    SIMULATED.set(Some(names));
}

/// What a simulated app does: one whose name starts with "broken" can't be
/// delivered.
fn write_simulated(folder: &Path, name: &str) -> Result<PathBuf, String> {
    if name.starts_with("broken") {
        return Err(format!("{name} can't be delivered"));
    }
    let path = folder.join(name);
    std::fs::write(&path, format!("Subject: {name}\n")).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Have AppKit tell the view's window about drags of promised files, too.
///
/// # Safety
/// `ns_view` must point to a live `NSView`.
pub unsafe fn accept(ns_view: *mut c_void) {
    if ns_view.is_null() {
        return;
    }
    // SAFETY: the caller guarantees a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else {
        return;
    };
    let types = NSMutableArray::from_retained_slice(&[NSString::from_str(FILENAMES)]);
    types.addObjectsFromArray(&NSFilePromiseReceiver::readableDraggedTypes());
    window.registerForDraggedTypes(&types);
}

/// The promised files on a drag's pasteboard; none if it has finished files,
/// which are simpler and work as ever.
fn receivers(pasteboard: &NSPasteboard) -> Vec<Retained<NSFilePromiseReceiver>> {
    autoreleasepool(|_| {
        let files = NSArray::from_retained_slice(&[NSString::from_str(FILENAMES)]);
        if pasteboard.availableTypeFromArray(&files).is_some() {
            return Vec::new();
        }
        let classes = NSArray::from_slice(&[NSFilePromiseReceiver::class()]);
        // SAFETY: NSFilePromiseReceiver reads from pasteboards; no options.
        let objects = unsafe { pasteboard.readObjectsForClasses_options(&classes, None) };
        objects
            .iter()
            .flat_map(|objects| objects.iter())
            .filter_map(|object| object.downcast::<NSFilePromiseReceiver>().ok())
            .collect()
    })
}

/// A drag came over the window. Returns the stand-ins for its promised
/// files, or nothing if it doesn't carry any.
pub(crate) fn entered(pasteboard: &NSPasteboard) -> Vec<PathBuf> {
    DROPPED.take();
    let count = receivers(pasteboard).len();
    OVER.set(count > 0);
    (1..=count)
        .map(|n| PathBuf::from(format!("/promised file {n}")))
        .collect()
}

/// The drag is about to be dropped.
pub(crate) fn dropping(pasteboard: &NSPasteboard) {
    if OVER.get() {
        DROPPED.set(receivers(pasteboard));
    }
}

/// Whether the drag over the window, or the one just dropped, carries
/// promised files. Its paths are only stand-ins then.
pub fn dragged() -> bool {
    OVER.get()
}

/// The promised files of the drop that is being handled. Call it, and
/// [`Promised::receive`], right from the drop handler.
pub fn take_dropped() -> Option<Promised> {
    let receivers = DROPPED.take();
    (!receivers.is_empty()).then_some(Promised(receivers))
}

/// Promised files that were dropped.
pub struct Promised(Vec<Retained<NSFilePromiseReceiver>>);

impl Promised {
    /// Ask the app to write its files into `folder`, which must exist.
    pub fn receive(self, folder: &Path) -> Receiving {
        let (sender, files) = mpsc::channel();
        if let Some(names) = SIMULATED.take() {
            let (folder, expected) = (folder.to_path_buf(), names.len());
            std::thread::spawn(move || {
                for name in names {
                    sender.send(write_simulated(&folder, &name)).ok();
                }
            });
            return Receiving { files, expected };
        }
        let mut expected = 0;
        let queue = NSOperationQueue::new();
        for receiver in &self.0 {
            expected += or_error(&sender, || ask(receiver, folder, &queue, sender.clone()));
        }
        Receiving { files, expected }
    }
}

/// Returns what `ask` does. AppKit raises an exception if it doesn't like the
/// moment, and that would end the app, so it becomes an error instead of one
/// file.
fn or_error(sender: &mpsc::Sender<Result<PathBuf, String>>, ask: impl FnOnce() -> usize) -> usize {
    exception::catch(AssertUnwindSafe(ask)).unwrap_or_else(|exception| {
        let reason = exception.map_or(String::new(), |e| e.to_string());
        log::error!("can't receive promised files: {reason}");
        sender.send(Err(reason)).ok();
        1
    })
}

/// Ask for the files of one promise. Returns how many there are.
fn ask(
    receiver: &NSFilePromiseReceiver,
    folder: &Path,
    queue: &NSOperationQueue,
    sender: mpsc::Sender<Result<PathBuf, String>>,
) -> usize {
    let reader = RcBlock::new(move |url: NonNull<NSURL>, error: *mut NSError| {
        // SAFETY: both are valid during the call; no error is nil.
        let (url, error) = unsafe { (url.as_ref(), error.as_ref()) };
        let file = match (error, url_path(url)) {
            (Some(error), _) => Err(error.localizedDescription().to_string()),
            (None, Some(path)) => Ok(path),
            (None, None) => return,
        };
        sender.send(file).ok();
    });
    // SAFETY: no options, and the queue is our own.
    unsafe {
        receiver.receivePromisedFilesAtDestination_options_operationQueue_reader(
            &file_url(folder),
            &NSDictionary::new(),
            queue,
            &reader,
        );
    }
    // An older kind of promise holds several files and knows their names only
    // now.
    receiver.fileNames().len().max(1)
}

/// Files that the other app is writing.
pub struct Receiving {
    files: mpsc::Receiver<Result<PathBuf, String>>,
    expected: usize,
}

/// What became of promised files.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Received {
    pub files: Vec<PathBuf>,
    /// Why others didn't come, as macOS words it.
    pub errors: Vec<String>,
}

impl Receiving {
    /// Wait for the files. `None` if `stop` returned true before all of them
    /// were there. Blocks, so call it off the main thread, where the other
    /// app's answers arrive.
    pub fn wait(self, stop: &dyn Fn() -> bool) -> Option<Received> {
        let mut received = Received::default();
        for _ in 0..self.expected {
            let file = loop {
                match self.files.recv_timeout(POLL) {
                    Ok(file) => break file,
                    Err(RecvTimeoutError::Timeout) if stop() => return None,
                    Err(RecvTimeoutError::Timeout) => {}
                    // macOS gave up on the rest.
                    Err(RecvTimeoutError::Disconnected) => return Some(received),
                }
            };
            match file {
                Ok(path) => received.files.push(path),
                Err(reason) => received.errors.push(reason),
            }
        }
        Some(received)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drag::pasteboard_with;
    use crate::synthetic::promising;

    fn messages() -> Vec<String> {
        ["Hello.eml", "Bye.eml"].map(str::to_string).to_vec()
    }

    /// Issue #151: a message from Mail comes without a file, and was turned
    /// away.
    #[test]
    fn a_drag_of_messages_gets_stand_ins() {
        let mail = promising(&messages());
        assert_eq!(entered(&mail).len(), 2);
        assert!(dragged());
        dropping(&mail);
        assert!(take_dropped().is_some());
        assert!(take_dropped().is_none());

        // The next drag starts afresh, also if nobody took the last one.
        dropping(&mail);
        let finder = pasteboard_with(&[PathBuf::from("/tmp/a.txt")]);
        assert!(entered(&finder).is_empty());
        assert!(!dragged());
        dropping(&finder);
        assert!(take_dropped().is_none());
    }

    #[test]
    fn files_arrive_and_the_rest_says_why_not() {
        let folder = tempfile::tempdir().unwrap();
        let mail = promising(&messages());
        entered(&mail);
        dropping(&mail);
        simulate(vec!["Hello.eml".into(), "broken.eml".into()]);
        let receiving = take_dropped().unwrap().receive(folder.path());
        let received = receiving.wait(&|| false).unwrap();
        assert_eq!(received.files, [folder.path().join("Hello.eml")]);
        assert_eq!(received.errors, ["broken.eml can't be delivered"]);
    }

    /// The first try in the app ended it: AppKit raised an exception.
    #[test]
    fn an_exception_is_an_error() {
        let (sender, files) = mpsc::channel();
        let expected = or_error(&sender, || {
            NSArray::<NSString>::new().objectAtIndex(0);
            unreachable!("there is no first item");
        });
        let received = Receiving { files, expected }.wait(&|| false).unwrap();
        assert!(received.files.is_empty());
        assert_eq!(received.errors.len(), 1);
        assert!(!received.errors[0].is_empty());
    }

    /// Outside of a real drag, macOS 27 raises an exception, and macOS 26
    /// never answers. Neither may take the app down.
    #[test]
    fn asking_without_a_drag_gives_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let mail = promising(&messages());
        entered(&mail);
        dropping(&mail);
        let receiving = take_dropped().unwrap().receive(folder.path());
        let started = std::time::Instant::now();
        let received = receiving.wait(&|| started.elapsed() > Duration::from_secs(1));
        assert!(received.unwrap_or_default().files.is_empty());
    }

    #[test]
    fn waiting_can_be_stopped() {
        let (_sender, files) = mpsc::channel();
        let receiving = Receiving { files, expected: 1 };
        assert_eq!(receiving.wait(&|| true), None);
    }
}
