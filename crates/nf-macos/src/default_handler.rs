//! The default app for folders (docs/specs/22-open-with-and-default-app.md,
//! "Open folders in NotFinder"; 40-extended-features.md F04).
//!
//! LaunchServices keeps one default role handler per content type. These
//! calls may block briefly while LaunchServices answers: call them from a
//! background thread.

use std::ffi::c_void;

use nf_i18n::{tf, tr};
use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::NSString;

/// The content type of folders.
pub const FOLDER_CONTENT_TYPE: &str = "public.folder";
/// Finder's bundle id, the handler NotFinder hands folders back to.
pub const FINDER_BUNDLE_ID: &str = "com.apple.finder";

/// `kLSRolesAll`.
const ROLES_ALL: u32 = 0xFFFF_FFFF;
/// `paramErr`: macOS 26 answers this to every app asking to handle folders.
pub const PARAM_ERR: i32 = -50;

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn LSCopyDefaultRoleHandlerForContentType(
        content_type: *const c_void,
        role: u32,
    ) -> *mut c_void;
    fn LSSetDefaultRoleHandlerForContentType(
        content_type: *const c_void,
        role: u32,
        handler_bundle_id: *const c_void,
    ) -> i32;
}

fn cf(string: &NSString) -> *const c_void {
    // NSString is toll-free bridged with CFString.
    string as *const NSString as *const c_void
}

/// The bundle id of the current default handler for `content_type`, if any.
pub fn default_handler(content_type: &str) -> Option<String> {
    autoreleasepool(|_| {
        let content_type = NSString::from_str(content_type);
        // SAFETY: a valid CFString; the result follows the Copy rule (+1),
        // which `Retained::from_raw` takes over.
        let raw = unsafe { LSCopyDefaultRoleHandlerForContentType(cf(&content_type), ROLES_ALL) };
        let handler: Option<Retained<NSString>> =
            unsafe { Retained::from_raw(raw as *mut NSString) };
        handler.map(|h| h.to_string())
    })
}

/// Make `bundle_id` the default handler of `content_type` for all roles.
/// On refusal, the LaunchServices status code.
pub fn set_default_handler(content_type: &str, bundle_id: &str) -> Result<(), i32> {
    autoreleasepool(|_| {
        let content_type = NSString::from_str(content_type);
        let bundle_id = NSString::from_str(bundle_id);
        // SAFETY: two valid CFStrings.
        let status = unsafe {
            LSSetDefaultRoleHandlerForContentType(cf(&content_type), ROLES_ALL, cf(&bundle_id))
        };
        if status == 0 {
            Ok(())
        } else {
            Err(status)
        }
    })
}

/// Whether `bundle_id` currently opens folders.
pub fn is_default_folder_handler(bundle_id: &str) -> bool {
    default_handler(FOLDER_CONTENT_TYPE).is_some_and(|h| h.eq_ignore_ascii_case(bundle_id))
}

/// Why the default folder app couldn't be changed, for the Settings row
/// (F04): -50 means this macOS doesn't let apps replace Finder for folders.
pub fn refusal_message(status: i32) -> String {
    if status == PARAM_ERR {
        tr(
            "⚠ This version of macOS doesn't let apps replace Finder for folders. \
         Open With › NotFinder and dropping folders on NotFinder's Dock icon still work.",
        )
        .to_string()
    } else {
        tf!("⚠ Couldn't change the default folder app: macOS refused the change (error {status}).")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_messages() {
        let explained = refusal_message(-50);
        assert!(explained.contains("doesn't let apps replace Finder"));
        assert!(!explained.contains("-50"));
        let generic = refusal_message(-10814);
        assert!(generic.contains("error -10814"));
        assert!(generic.contains("Couldn't change the default folder app"));
    }

    #[test]
    fn reading_the_folder_handler_does_not_crash() {
        // Whatever the machine's setting is, reading it must work.
        let _ = default_handler(FOLDER_CONTENT_TYPE);
        let _ = is_default_folder_handler(FINDER_BUNDLE_ID);
    }
}
