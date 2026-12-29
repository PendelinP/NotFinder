//! The general pasteboard: files as file URLs (one item per file, the
//! format Finder and every other app understand) and plain text.
//!
//! NSPasteboard is fine to use from any thread, but these calls are quick;
//! the app calls them on the main thread.

use std::path::{Path, PathBuf};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::ClassType;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardTypeString, NSPasteboardURLReadingFileURLsOnlyKey,
    NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSURL};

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

/// The pasteboard's change count; it changes whenever any app writes.
pub fn change_count() -> isize {
    pasteboard().changeCount()
}

/// Put `paths` on the general pasteboard as file URLs. Returns the new
/// change count.
pub fn write_files(paths: &[PathBuf]) -> isize {
    autoreleasepool(|_| {
        let pasteboard = pasteboard();
        pasteboard.clearContents();
        let writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = paths
            .iter()
            .map(|p| ProtocolObject::from_retained(file_url(p)))
            .collect();
        pasteboard.writeObjects(&NSArray::from_retained_slice(&writers));
        pasteboard.changeCount()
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

/// The file URLs on the general pasteboard (from any app), as paths that
/// exist now. Text, images and other content are ignored.
pub fn read_files() -> Vec<PathBuf> {
    autoreleasepool(|_| {
        let pasteboard = pasteboard();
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
    use super::*;

    #[test]
    fn trailing_slashes() {
        assert_eq!(
            trim_trailing_slashes(Path::new("/a/b/")),
            PathBuf::from("/a/b")
        );
        assert_eq!(trim_trailing_slashes(Path::new("/")), PathBuf::from("/"));
    }
}
