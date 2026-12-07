//! NSWorkspace: opening files with their default app, revealing items,
//! package detection.
//!
//! NSWorkspace is thread-safe; these functions may block for a moment while
//! LaunchServices answers, so call them from a background thread.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSString, NSURL};

fn file_url(path: &Path) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

/// Open `path` with its default application (folders and apps open too).
pub fn open_path(path: &Path) -> Result<()> {
    autoreleasepool(|_| {
        let url = file_url(path);
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(anyhow!("no application can open “{}”", path.display()))
        }
    })
}

/// Show the items selected in a Finder window.
pub fn reveal_in_finder(paths: &[PathBuf]) {
    autoreleasepool(|_| {
        let urls: Vec<_> = paths.iter().map(|p| file_url(p)).collect();
        let array = NSArray::from_retained_slice(&urls);
        NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&array);
    })
}

/// Ask LaunchServices whether a folder is a package (opens as one item).
pub fn is_package(path: &Path) -> bool {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .isFilePackageAtPath(&NSString::from_str(&path.to_string_lossy()))
    })
}
