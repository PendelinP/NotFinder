//! NSWorkspace: opening files with their default app, revealing items,
//! package detection.
//!
//! NSWorkspace is thread-safe; these functions may block for a moment while
//! LaunchServices answers, so call them from a background thread.

use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use anyhow::{anyhow, Result};
use block2::RcBlock;
use nf_i18n::tf;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};
use objc2_foundation::{NSArray, NSNotification, NSString, NSURL};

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
            Err(anyhow!(tf!("no application can open “{}”", path.display())))
        }
    })
}

/// The app that opens `path` by default, if any.
pub fn default_app(path: &Path) -> Option<PathBuf> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .URLForApplicationToOpenURL(&file_url(path))
            .and_then(|url| crate::files::url_path(&url))
    })
}

/// True for Archive Utility, the system's own app for zip and tar
/// archives. Pure.
pub fn is_archive_utility(app: &Path) -> bool {
    app.file_name()
        .is_some_and(|name| name == "Archive Utility.app")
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

/// "Reduce motion" is on in System Settings › Accessibility. Quick enough
/// for the main thread.
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// "Increase contrast" is on in System Settings › Accessibility. Quick
/// enough for the main thread.
pub fn increase_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

/// Call `changed` whenever one of the display settings in System Settings ›
/// Accessibility changes, for as long as the app runs. macOS does that on
/// the main thread.
pub fn on_display_options_change(changed: impl Fn() + Send + Sync + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| changed());
    // SAFETY: the block may run on any thread, and no object or queue is given.
    let observer = unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
                None,
                &block,
            )
    };
    // It is never removed.
    std::mem::forget(observer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn changed_display_options_are_noticed_every_time() {
        let seen = Arc::new(AtomicUsize::new(0));
        let count = seen.clone();
        on_display_options_change(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(seen.load(Ordering::SeqCst), 0);
        crate::synthetic::display_options_changed();
        crate::synthetic::display_options_changed();
        assert_eq!(seen.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn packages_are_detected_by_the_system() {
        let root = std::env::temp_dir().join(format!("nf-macos-pkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Tool.app/Contents")).unwrap();
        std::fs::create_dir_all(root.join("Notes.rtfd")).unwrap();
        std::fs::create_dir_all(root.join("release.v2")).unwrap();
        std::fs::create_dir_all(root.join("Plain")).unwrap();
        assert!(is_package(&root.join("Tool.app")));
        assert!(is_package(&root.join("Notes.rtfd")));
        assert!(!is_package(&root.join("release.v2")));
        assert!(!is_package(&root.join("Plain")));
        // A path ending in .app that doesn't exist is not a package.
        assert!(!is_package(&root.join("Missing.app")));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn archive_utility_is_recognised_by_its_bundle() {
        assert!(is_archive_utility(Path::new(
            "/System/Library/CoreServices/Applications/Archive Utility.app"
        )));
        assert!(!is_archive_utility(Path::new("/Applications/Keka.app")));
        assert!(!is_archive_utility(Path::new(
            "/Applications/The Unarchiver.app"
        )));
    }
}
