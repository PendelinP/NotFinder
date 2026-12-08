//! The running app's Dock / ⌘-Tab icon (docs/specs/33-themes.md §5).

use anyhow::{anyhow, Result};
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::NSData;

/// Use an encoded image (PNG, JPEG, …) as the application icon. Must be
/// called on the main thread.
pub fn set_app_icon(encoded: &[u8]) -> Result<()> {
    let mtm = MainThreadMarker::new().ok_or_else(|| anyhow!("not on the main thread"))?;
    let data = NSData::with_bytes(encoded);
    let image = NSImage::initWithData(NSImage::alloc(), &data)
        .ok_or_else(|| anyhow!("the icon image can't be decoded"))?;
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: a valid NSImage on the main thread.
    unsafe { app.setApplicationIconImage(Some(&image)) };
    Ok(())
}

/// Go back to the bundle's own icon. Must be called on the main thread.
pub fn reset_app_icon() -> Result<()> {
    let mtm = MainThreadMarker::new().ok_or_else(|| anyhow!("not on the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: AppKit documents nil as "restore the default icon".
    unsafe { app.setApplicationIconImage(None) };
    Ok(())
}
