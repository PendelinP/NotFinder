//! File-level Foundation calls: moving items to the Trash (with the
//! location they landed at, for undo), Finder aliases from bookmark data,
//! and colour labels.
//!
//! NSFileManager and NSURL are thread-safe; call these from a background
//! thread (they touch the disk).

use std::io;
use std::path::{Path, PathBuf};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSError, NSFileManager, NSNumber, NSString, NSURLBookmarkCreationOptions,
    NSURLBookmarkFileCreationOptions, NSURLLabelNumberKey, NSURL,
};

pub(crate) fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

/// The last component of a path as text.
pub(crate) fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub(crate) fn url_path(url: &NSURL) -> Option<PathBuf> {
    url.path().map(|p| PathBuf::from(p.to_string()))
}

/// Cocoa error codes (FoundationErrors.h) that map to errno values.
fn io_error(err: &NSError) -> io::Error {
    const NO_SUCH_FILE: isize = 4;
    const READ_NO_PERMISSION: isize = 257;
    const WRITE_NO_PERMISSION: isize = 513;
    const WRITE_VOLUME_READ_ONLY: isize = 642;
    const FEATURE_UNSUPPORTED: isize = 3328;
    let errno = match err.code() {
        NO_SUCH_FILE => Some(libc::ENOENT),
        READ_NO_PERMISSION | WRITE_NO_PERMISSION => Some(libc::EACCES),
        WRITE_VOLUME_READ_ONLY => Some(libc::EROFS),
        FEATURE_UNSUPPORTED => Some(libc::ENOTSUP),
        _ => None,
    };
    match errno {
        Some(errno) => io::Error::from_raw_os_error(errno),
        None => io::Error::other(err.localizedDescription().to_string()),
    }
}

/// Move `path` to the Trash. Returns where it landed (for undo), if the
/// system says. Volumes without a Trash fail with `Unsupported`; this
/// never falls back to deleting.
pub fn trash_item(path: &Path) -> io::Result<Option<PathBuf>> {
    autoreleasepool(|_| {
        let url = file_url(path);
        let mut landed: Option<Retained<NSURL>> = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, Some(&mut landed))
            .map_err(|e| io_error(&e))?;
        Ok(landed.as_deref().and_then(url_path))
    })
}

/// Write a Finder alias file at `alias` that points to `target`, made
/// from the target's bookmark data (no Finder automation needed).
/// `alias` must not exist yet (the caller writes to a staging name and
/// publishes it exclusively).
pub fn write_alias(target: &Path, alias: &Path) -> io::Result<()> {
    autoreleasepool(|_| {
        let data = file_url(target)
            .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                NSURLBookmarkCreationOptions::SuitableForBookmarkFile,
                None,
                None,
            )
            .map_err(|e| io_error(&e))?;
        NSURL::writeBookmarkData_toURL_options_error(
            &data,
            &file_url(alias),
            0 as NSURLBookmarkFileCreationOptions,
        )
        .map_err(|e| io_error(&e))
    })
}

/// Finder colour labels (one colour per item): 0 none, 1 gray, 2 green,
/// 3 purple, 4 blue, 5 yellow, 6 red, 7 orange.
pub fn set_label(path: &Path, label: u8) -> io::Result<()> {
    autoreleasepool(|_| {
        let number = NSNumber::new_isize(label.min(7) as isize);
        let value: &AnyObject = &number;
        // SAFETY: NSURLLabelNumberKey takes an NSNumber.
        unsafe { file_url(path).setResourceValue_forKey_error(Some(value), NSURLLabelNumberKey) }
            .map_err(|e| io_error(&e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_are_written() {
        let dir = tempfile_dir();
        let target = dir.join("doc.txt");
        std::fs::write(&target, "x").unwrap();
        let alias = dir.join("doc alias");
        write_alias(&target, &alias).unwrap();
        assert!(std::fs::metadata(&alias).unwrap().len() > 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn tempfile_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-macos-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
