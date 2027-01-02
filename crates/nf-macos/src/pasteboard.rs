//! The general pasteboard: files as file URLs (one item per file, the
//! format Finder and every other app understand) and plain text.
//!
//! NSPasteboard is fine to use from any thread, but these calls are quick;
//! the app calls them on the main thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::ClassType;
use objc2_app_kit::{
    NSImage, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString,
    NSPasteboardURLReadingFileURLsOnlyKey, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSNumber, NSString, NSURL};

use crate::files::{file_url, url_path};

/// The general pasteboard. `NF_PASTEBOARD=<name>` uses another one, so tests
/// leave the user's clipboard alone.
fn pasteboard() -> Retained<NSPasteboard> {
    match std::env::var("NF_PASTEBOARD") {
        Ok(name) if !name.is_empty() => {
            NSPasteboard::pasteboardWithName(&NSString::from_str(&name))
        }
        _ => NSPasteboard::generalPasteboard(),
    }
}

/// An empty pasteboard that nobody else uses. `pasteboardWithUniqueName` takes
/// its name from the clock, so threads that ask at the same moment get the same
/// one.
pub(crate) fn own_pasteboard() -> Retained<NSPasteboard> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let name = format!("NotFinder-{}-{count}", std::process::id());
    let pasteboard = NSPasteboard::pasteboardWithName(&NSString::from_str(&name));
    // An earlier process may have had the same id.
    pasteboard.clearContents();
    pasteboard
}

/// The pasteboard's change count; it changes whenever any app writes.
pub fn change_count() -> isize {
    pasteboard().changeCount()
}

/// Put `paths` on the general pasteboard as file URLs. Returns the new
/// change count.
pub fn write_files(paths: &[PathBuf]) -> isize {
    write_files_to(&pasteboard(), paths)
}

fn write_files_to(pasteboard: &NSPasteboard, paths: &[PathBuf]) -> isize {
    autoreleasepool(|_| {
        pasteboard.clearContents();
        let writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = paths
            .iter()
            .map(|p| ProtocolObject::from_retained(file_url(p)))
            .collect();
        pasteboard.writeObjects(&NSArray::from_retained_slice(&writers));
        pasteboard.changeCount()
    })
}

/// Whether an app that asks the general pasteboard for a picture, such as for
/// "New from Clipboard", gets one. macOS reads it from a copied image file,
/// but only if it knows the format.
pub fn has_picture() -> bool {
    has_picture_in(&pasteboard())
}

fn has_picture_in(pasteboard: &NSPasteboard) -> bool {
    autoreleasepool(|_| NSImage::canInitWithPasteboard(pasteboard))
}

/// Add a picture (PNG) of the file that [`write_files`] put on the general
/// pasteboard, next to its URL. `change_count` is what `write_files` returned,
/// and it stays the same. Returns false, and adds nothing, if something else
/// was copied since.
pub fn add_picture(change_count: isize, png: &[u8]) -> bool {
    add_picture_to(&pasteboard(), change_count, png)
}

fn add_picture_to(pasteboard: &NSPasteboard, change_count: isize, png: &[u8]) -> bool {
    autoreleasepool(|_| {
        if pasteboard.changeCount() != change_count {
            return false;
        }
        // SAFETY: NSPasteboardTypePNG is a valid type constant.
        let kind = unsafe { NSPasteboardTypePNG };
        // Another app may have copied something just now. macOS then refuses
        // both calls.
        // SAFETY: no owner, since the data follows right away.
        unsafe { pasteboard.addTypes_owner(&NSArray::from_slice(&[kind]), None) };
        pasteboard.setData_forType(Some(&NSData::with_bytes(png)), kind)
    })
}

/// Put plain text on the general pasteboard.
pub fn write_text(text: &str) {
    autoreleasepool(|_| {
        let pasteboard = pasteboard();
        pasteboard.clearContents();
        // SAFETY: NSPasteboardTypeString is a valid type constant.
        pasteboard.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    })
}

/// The plain text on the general pasteboard, if there is any.
pub fn read_text() -> Option<String> {
    autoreleasepool(|_| {
        // SAFETY: NSPasteboardTypeString is a valid type constant.
        let text = pasteboard().stringForType(unsafe { NSPasteboardTypeString })?;
        Some(text.to_string())
    })
}

/// The file URLs on the general pasteboard (from any app), as paths that
/// exist now. Text, images and other content are ignored.
pub fn read_files() -> Vec<PathBuf> {
    read_files_from(&pasteboard())
}

fn read_files_from(pasteboard: &NSPasteboard) -> Vec<PathBuf> {
    autoreleasepool(|_| {
        let classes = NSArray::from_slice(&[NSURL::class()]);
        let yes = NSNumber::new_bool(true);
        let value: &AnyObject = &yes;
        // SAFETY: the key constant is valid; the option takes an NSNumber.
        let options = NSDictionary::from_slices(
            &[unsafe { NSPasteboardURLReadingFileURLsOnlyKey }],
            &[value],
        );
        // SAFETY: asking for NSURL objects with a valid options dictionary.
        let Some(objects) =
            (unsafe { pasteboard.readObjectsForClasses_options(&classes, Some(&options)) })
        else {
            return Vec::new();
        };
        objects
            .iter()
            .filter_map(|object| object.downcast::<NSURL>().ok())
            .filter_map(|url| url_path(&url))
            .map(|path| trim_trailing_slashes(&path))
            .filter(|path| std::fs::symlink_metadata(path).is_ok())
            .collect()
    })
}

fn trim_trailing_slashes(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let trimmed = text.trim_end_matches('/');
    if trimmed.is_empty() {
        PathBuf::from("/")
    } else {
        PathBuf::from(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use objc2::AllocAnyThread;
    use objc2_core_graphics::CGBitmapContextCreateImage;
    use objc2_foundation::NSSize;

    use super::*;

    /// A pasteboard of its own, so that tests leave the clipboard alone.
    struct Board(Retained<NSPasteboard>);

    impl Board {
        fn new() -> Board {
            Board(own_pasteboard())
        }

        /// The size of the picture another app gets.
        fn picture(&self) -> Option<(f64, f64)> {
            let image = NSImage::initWithPasteboard(NSImage::alloc(), &self.0)?;
            let NSSize { width, height } = image.size();
            Some((width, height))
        }
    }

    impl Drop for Board {
        fn drop(&mut self) {
            // SAFETY: nobody uses the pasteboard after this.
            let _: () = unsafe { objc2::msg_send![&*self.0, releaseGlobally] };
        }
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let bitmap = crate::bitmap::Bitmap::new(width, height, false).unwrap();
        let image = CGBitmapContextCreateImage(Some(&bitmap.context)).unwrap();
        crate::bitmap::png(&image).unwrap()
    }

    /// Tests run side by side, and now and then two of them wrote to the same
    /// pasteboard.
    #[test]
    fn nobody_shares_an_own_pasteboard() {
        let (threads, rounds) = (8, 250);
        let start = std::sync::Barrier::new(threads);
        let names: Vec<String> = std::thread::scope(|scope| {
            let asking: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let names = (0..rounds).map(|_| {
                            start.wait();
                            Board::new().0.name().to_string()
                        });
                        names.collect::<Vec<_>>()
                    })
                })
                .collect();
            asking.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let different: std::collections::HashSet<_> = names.iter().collect();
        assert_eq!(different.len(), threads * rounds);
    }

    /// Reported in the comments of a video about NotFinder: a copied
    /// Pixelmator Pro document (a package) did nothing for "New from
    /// Clipboard", while a PNG did.
    #[test]
    fn a_copied_pixelmator_document_has_a_picture_for_other_apps() {
        let dir = tempfile::tempdir().unwrap();
        let poster = dir.path().join("Poster.pxd");
        std::fs::create_dir(&poster).unwrap();
        let board = Board::new();
        let copied = write_files_to(&board.0, std::slice::from_ref(&poster));
        assert!(!has_picture_in(&board.0));
        assert_eq!(board.picture(), None);

        assert!(add_picture_to(&board.0, copied, &png(120, 70)));
        assert!(has_picture_in(&board.0));
        assert_eq!(board.picture(), Some((120.0, 70.0)));
        // It is still the same copied file, also for a pending cut.
        assert_eq!(read_files_from(&board.0), [poster]);
        assert_eq!(board.0.changeCount(), copied);
    }

    #[test]
    fn a_copied_png_is_a_picture_already() {
        let dir = tempfile::tempdir().unwrap();
        let shot = dir.path().join("shot.png");
        std::fs::write(&shot, png(160, 100)).unwrap();
        let board = Board::new();
        write_files_to(&board.0, &[shot]);
        assert!(has_picture_in(&board.0));
        assert_eq!(board.picture(), Some((160.0, 100.0)));
    }

    #[test]
    fn a_picture_that_comes_too_late_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let [poster, notes] = ["Poster.pxd", "notes.txt"].map(|name| dir.path().join(name));
        std::fs::create_dir(&poster).unwrap();
        std::fs::write(&notes, "notes").unwrap();
        let board = Board::new();
        let copied = write_files_to(&board.0, &[poster]);
        write_files_to(&board.0, std::slice::from_ref(&notes));
        assert!(!add_picture_to(&board.0, copied, &png(120, 70)));
        assert!(!has_picture_in(&board.0));
        assert_eq!(read_files_from(&board.0), [notes]);
    }

    #[test]
    fn trailing_slashes() {
        assert_eq!(
            trim_trailing_slashes(Path::new("/a/b/")),
            PathBuf::from("/a/b")
        );
        assert_eq!(trim_trailing_slashes(Path::new("/")), PathBuf::from("/"));
    }
}
