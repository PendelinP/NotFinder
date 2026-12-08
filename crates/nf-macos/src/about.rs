//! The standard macOS About panel (docs/specs/40-extended-features.md F26).

use anyhow::{anyhow, Result};
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAboutPanelOptionApplicationName, NSAboutPanelOptionApplicationVersion,
    NSAboutPanelOptionVersion, NSApplication,
};
use objc2_foundation::{NSDictionary, NSString};

/// Show AppKit's About panel with the app name (from the bundle, else
/// `name`), "Version `version` (`build`)" and the bundle icon. Must be
/// called on the main thread.
pub fn show_about_panel(name: &str, version: &str, build: &str) -> Result<()> {
    let mtm = MainThreadMarker::new().ok_or_else(|| anyhow!("not on the main thread"))?;
    let name = NSString::from_str(name);
    let version = NSString::from_str(version);
    let build = NSString::from_str(build);
    // SAFETY: the option keys are AppKit's own constants.
    let keys = unsafe {
        [
            NSAboutPanelOptionApplicationName,
            NSAboutPanelOptionApplicationVersion,
            NSAboutPanelOptionVersion,
        ]
    };
    let values: [&AnyObject; 3] = [&name, &version, &build];
    let options = NSDictionary::from_slices(&keys, &values);
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: every key is an NSAboutPanelOptionKey with an NSString value,
    // as the documentation requires.
    unsafe { app.orderFrontStandardAboutPanelWithOptions(&options) };
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    Ok(())
}
