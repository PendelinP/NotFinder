//! Small system services for the item menu's Services and Quick Actions
//! (docs/specs/26-scripts-and-image-tools.md): the desktop picture, finding
//! an app by bundle id, and the macOS version.

use std::ffi::CStr;
use std::path::{Path, PathBuf};

use nf_i18n::tr;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};

/// Set `image` as the desktop picture of every display (NSWorkspace's
/// desktop image API). Call it on the main thread: it asks AppKit for the
/// screens.
pub fn set_desktop_picture(image: &Path) -> Result<(), String> {
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&image.to_string_lossy()));
        let workspace = NSWorkspace::sharedWorkspace();
        // SAFETY: `+[NSScreen screens]` takes no arguments and returns an
        // NSArray of NSScreen (possibly empty, never nil on a running
        // system; nil is handled).
        let screens: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![class!(NSScreen), screens] };
        let screens = screens.ok_or(tr("no displays found"))?;
        if screens.count() == 0 {
            return Err(tr("no displays found").to_string());
        }
        let options = NSDictionary::<NSString, AnyObject>::new();
        for screen in screens.iter() {
            // SAFETY: the documented signature
            // `-setDesktopImageURL:forScreen:options:error:` with an NSURL,
            // an NSScreen from `+screens` and an empty options dictionary;
            // the BOOL + NSError** pair is turned into a Result.
            let result: Result<(), Retained<NSError>> = unsafe {
                msg_send![
                    &workspace,
                    setDesktopImageURL: &*url,
                    forScreen: &*screen,
                    options: &*options,
                    error: _
                ]
            };
            result.map_err(|e| e.localizedDescription().to_string())?;
        }
        Ok(())
    })
}

/// Where the app with `bundle_id` is installed, as LaunchServices knows
/// it. May block briefly: call it off the UI thread.
pub fn app_for_bundle_id(bundle_id: &str) -> Option<PathBuf> {
    autoreleasepool(|_| {
        let url = NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
        url.path().map(|p| PathBuf::from(p.to_string()))
    })
}

/// The running macOS major version (14 for Sonoma), from
/// `kern.osproductversion`.
pub fn macos_major_version() -> Option<u32> {
    let mut buf = [0u8; 64];
    let mut len = buf.len();
    let name = c"kern.osproductversion";
    // SAFETY: a NUL-terminated name, a writable buffer and its length; no
    // new value is set.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 {
        return None;
    }
    let version = CStr::from_bytes_until_nul(&buf[..len.min(buf.len())])
        .ok()?
        .to_str()
        .ok()?;
    parse_major(version)
}

/// "14.4.1" → 14.
fn parse_major(version: &str) -> Option<u32> {
    version.split('.').next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn major_versions() {
        assert_eq!(parse_major("14.4.1"), Some(14));
        assert_eq!(parse_major("26"), Some(26));
        assert_eq!(parse_major(""), None);
    }

    #[test]
    fn this_mac_has_a_version() {
        assert!(macos_major_version().is_some_and(|v| v >= 11));
    }

    #[test]
    fn finder_is_found_by_bundle_id() {
        let finder = app_for_bundle_id("com.apple.finder").expect("Finder");
        assert!(finder.to_string_lossy().ends_with("Finder.app"));
        assert_eq!(app_for_bundle_id("invalid.example.nothing"), None);
    }
}
