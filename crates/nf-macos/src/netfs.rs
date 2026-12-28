//! Mounting network shares with the NetFS framework (spec 40 F34, spec 24
//! "Connect to Server"): macOS shows its own sign-in dialog (Guest or a
//! registered user, "Remember this password in my keychain") and, for an
//! address without a share, its list of shares to choose from. The shares
//! are mounted under `/Volumes` and their mount points come back.
//!
//! [`mount`] blocks until the user is done with those dialogs: call it on
//! a thread of its own.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;

use nf_i18n::{language, tf, tr, Language};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSMutableDictionary, NSNumber, NSString, NSURL};

#[link(name = "NetFS", kind = "framework")]
extern "C" {
    fn NetFSMountURLSync(
        url: *const c_void,
        mountpath: *const c_void,
        user: *const c_void,
        passwd: *const c_void,
        open_options: *const c_void,
        mount_options: *const c_void,
        mountpoints: *mut *const c_void,
    ) -> i32;
}

/// `userCanceledErr`, what the sign-in dialog's Cancel can report.
const USER_CANCELED: i32 = -128;
/// `ENETFSNOSHARESAVAIL`.
const NO_SHARES: i32 = -5998;

/// How a mount ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mounted {
    /// Mounted (or already mounted) at these mount points.
    At(Vec<PathBuf>),
    /// The share is mounted already, and NetFS didn't say where.
    AlreadyMounted,
    /// The user cancelled a dialog.
    Cancelled,
    /// NetFS's error code (an errno or a NetFS/NetAuth code).
    Failed(i32),
}

/// Mount `url` (`smb://host`, `smb://host/share`, `afp://…`, `ftp://…`),
/// letting macOS ask for a name, a password and shares as needed.
/// `sign_in_again` forces the sign-in dialog and a new session, for
/// Connect As… when a share is mounted already. Blocks.
pub fn mount(url: &str, sign_in_again: bool) -> Mounted {
    if url.trim().is_empty() {
        return Mounted::Failed(libc::EINVAL);
    }
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else {
        return Mounted::Failed(libc::EINVAL);
    };
    let open: Retained<NSMutableDictionary<NSString, AnyObject>> = NSMutableDictionary::new();
    // kNAUIOptionKey / kNAUIOptionAllowUI / kNAUIOptionForceUI and
    // kNetFSForceNewSessionKey are CFSTR macros in NetFS.h.
    let ui = NSString::from_str(if sign_in_again { "ForceUI" } else { "AllowUI" });
    open.insert(&*NSString::from_str("UIOption"), &*ui);
    if sign_in_again {
        let yes = NSNumber::numberWithBool(true);
        open.insert(&*NSString::from_str("ForceNewSession"), &*yes);
    }
    let mut points: *const c_void = ptr::null();
    // SAFETY: the URL and dictionary are valid toll-free bridged objects
    // for the duration of the call; `points` receives a +1 CFArray or NULL.
    let status = unsafe {
        NetFSMountURLSync(
            Retained::as_ptr(&url).cast(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            Retained::as_ptr(&open).cast(),
            ptr::null(),
            &mut points,
        )
    };
    let paths = mount_points(points);
    match status {
        0 => Mounted::At(paths),
        libc::EEXIST if !paths.is_empty() => Mounted::At(paths),
        libc::EEXIST => Mounted::AlreadyMounted,
        libc::ECANCELED | USER_CANCELED => Mounted::Cancelled,
        code => Mounted::Failed(code),
    }
}

/// The paths in NetFS's mount point array, which this releases.
fn mount_points(points: *const c_void) -> Vec<PathBuf> {
    if points.is_null() {
        return Vec::new();
    }
    // SAFETY: NetFS hands over a retained CFArray of CFStrings
    // (toll-free bridged to NSArray<NSString>).
    let array: Option<Retained<NSArray<NSString>>> =
        unsafe { Retained::from_raw(points as *mut NSArray<NSString>) };
    array
        .map(|a| a.iter().map(|s| PathBuf::from(s.to_string())).collect())
        .unwrap_or_default()
}

/// A sentence for a failed mount ("The server can’t be reached.").
pub fn error_text(code: i32) -> String {
    match code {
        libc::EAUTH | libc::EACCES | libc::EPERM => {
            tr("The name or password wasn\u{2019}t accepted.").into()
        }
        libc::ENOENT
        | libc::EHOSTUNREACH
        | libc::EHOSTDOWN
        | libc::ENETUNREACH
        | libc::ETIMEDOUT
        | libc::ECONNREFUSED => tr("The server can\u{2019}t be reached.").into(),
        NO_SHARES => tr("The server has no shares you can open.").into(),
        code if code > 0 && language() == Language::ENGLISH => {
            // SAFETY: strerror returns a valid C string for any code.
            let text = unsafe { std::ffi::CStr::from_ptr(libc::strerror(code)) };
            format!("{}.", text.to_string_lossy())
        }
        code => tf!("macOS reported error {code}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_as_sentences() {
        assert_eq!(
            error_text(libc::EAUTH),
            "The name or password wasn\u{2019}t accepted."
        );
        assert_eq!(
            error_text(libc::EHOSTUNREACH),
            "The server can\u{2019}t be reached."
        );
        assert_eq!(
            error_text(NO_SHARES),
            "The server has no shares you can open."
        );
        assert!(error_text(libc::ENOSPC).ends_with('.'));
        assert_eq!(error_text(-4242), "macOS reported error -4242.");
    }

    #[test]
    fn a_bad_url_fails_without_asking() {
        assert_eq!(mount("", false), Mounted::Failed(libc::EINVAL));
    }
}
