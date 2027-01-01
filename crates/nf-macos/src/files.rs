//! File-level Foundation calls: moving items to the Trash (with the
//! location they landed at, for undo) and Finder aliases, written from
//! bookmark data and followed to their folder.
//!
//! NSFileManager and NSURL are thread-safe; call these from a background
//! thread (they touch the disk).

use std::io;
use std::path::{Path, PathBuf};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSError, NSFileManager, NSNumber, NSString, NSURLBookmarkCreationOptions,
    NSURLBookmarkFileCreationOptions, NSURLBookmarkResolutionOptions, NSURLIsAliasFileKey, NSURL,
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

/// The folder a Finder alias at `path` leads to. `None` for anything else:
/// an alias of a file, of a package (it opens in its app) or of something
/// that is gone, and for what isn't an alias at all.
///
/// Never shows a window or connects to a server: an alias of a folder on a
/// drive that isn't there is `None`, too. May block; call it off the UI
/// thread.
pub fn alias_folder(path: &Path) -> Option<PathBuf> {
    /// An alias may lead to another one; two can lead to each other.
    const MAX_ALIASES: usize = 8;
    autoreleasepool(|_| {
        let mut at = path.to_path_buf();
        for _ in 0..MAX_ALIASES {
            if !is_alias(&at) {
                return None;
            }
            let options = NSURLBookmarkResolutionOptions::WithoutUI
                | NSURLBookmarkResolutionOptions::WithoutMounting;
            let target =
                NSURL::URLByResolvingAliasFileAtURL_options_error(&file_url(&at), options).ok()?;
            at = url_path(&target)?;
            if at.is_dir() {
                return (!crate::workspace::is_package(&at)).then_some(at);
            }
        }
        None
    })
}

/// Whether `path` is a Finder alias. macOS says so for symlinks, too, but
/// those are followed like the folder itself everywhere.
fn is_alias(path: &Path) -> bool {
    if !std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut value: Option<Retained<AnyObject>> = None;
    // SAFETY: the key is valid, and its value is an NSNumber.
    let read =
        unsafe { file_url(path).getResourceValue_forKey_error(&mut value, NSURLIsAliasFileKey) };
    read.is_ok()
        && value
            .and_then(|value| value.downcast::<NSNumber>().ok())
            .is_some_and(|value| value.boolValue())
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

    /// Reported in issue #143: an alias of a folder opened in Finder.
    #[test]
    fn an_alias_of_a_folder_leads_there() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        let folder = dir.join("Projects");
        std::fs::create_dir(&folder).unwrap();
        let alias = dir.join("Projects alias");
        write_alias(&folder, &alias).unwrap();
        assert_eq!(alias_folder(&alias), Some(folder.clone()));

        // It finds the folder again after it was moved, as in Finder.
        let moved = dir.join("Old projects");
        std::fs::rename(&folder, &moved).unwrap();
        assert_eq!(alias_folder(&alias), Some(moved.clone()));

        // An alias of an alias, and one of a link to a folder.
        let second = dir.join("Second alias");
        write_alias(&alias, &second).unwrap();
        assert_eq!(alias_folder(&second), Some(moved.clone()));

        std::fs::remove_dir(&moved).unwrap();
        assert_eq!(alias_folder(&alias), None);
    }

    /// These open as before: in their app, or with macOS's own message.
    #[test]
    fn other_items_lead_to_no_folder() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        let [file, app, folder] = ["doc.txt", "Tool.app", "Folder"].map(|n| dir.join(n));
        std::fs::write(&file, "x").unwrap();
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::create_dir(&folder).unwrap();
        for target in [&file, &app] {
            let alias = target.with_extension("alias");
            write_alias(target, &alias).unwrap();
            assert_eq!(alias_folder(&alias), None, "{}", target.display());
        }
        let link = dir.join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        for path in [&file, &app, &folder, &link, &dir.join("missing")] {
            assert_eq!(alias_folder(path), None, "{}", path.display());
        }
    }

    fn tempfile_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-macos-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
