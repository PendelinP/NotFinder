//! Remote failures as readable text, and the error toast they use
//! (spec 24 "Errors", spec 41 §9). The toast is cleared by the next
//! successful remote operation or listing.

use std::io;

use gpui::{App, Global};
use nf_core::ListError;

/// The error toast showing the last remote failure, if any.
#[derive(Default)]
struct RemoteErrorShown(Option<crate::notices::ToastId>);

impl Global for RemoteErrorShown {}

/// The sentence for a failed remote call: the phone's or server's own
/// wording when there is one, else the system's.
pub fn message(err: &io::Error) -> String {
    if let Some(phone) = nf_mtp::PhoneError::from_io(err) {
        return phone.to_string();
    }
    if let Some(remote) = nf_remote::RemoteError::from_io(err) {
        return remote.to_string();
    }
    err.to_string()
}

/// A listing failure for the listing's error state. "Not found" keeps its
/// own wording; everything else shows the remote's sentence (never the
/// Mac's "Full Disk Access" advice).
pub fn list_error(err: &io::Error) -> ListError {
    match err.kind() {
        io::ErrorKind::NotFound => ListError::NotFound,
        _ => ListError::Other(message(err)),
    }
}

/// Show `"<prefix>: <message>"` in the error toast.
pub fn show(cx: &mut App, prefix: &str, err: &io::Error) {
    show_text(cx, format!("{prefix}: {}", message(err)));
}

/// Show a remote failure that is already a sentence.
pub fn show_text(cx: &mut App, text: String) {
    let id = crate::notices::show_owned_error(cx, text);
    cx.set_global(RemoteErrorShown(Some(id)));
}

/// A remote operation succeeded: take down a remote failure's error toast,
/// unless it was closed or another error has replaced it since.
pub fn clear(cx: &mut App) {
    let Some(id) = cx.try_global::<RemoteErrorShown>().and_then(|s| s.0) else {
        return;
    };
    cx.set_global(RemoteErrorShown(None));
    crate::notices::dismiss_error(cx, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_prefer_the_remote_wording() {
        let phone: io::Error = nf_mtp::PhoneError::Locked {
            device: "Pixel 8".into(),
        }
        .into();
        assert!(message(&phone).starts_with("Pixel 8 is locked."));
        // A locked phone must not get the Mac's permission advice.
        assert!(matches!(list_error(&phone), ListError::Other(_)));
        let server: io::Error = nf_remote::RemoteError::NoPassword.into();
        assert_eq!(
            message(&server),
            "No saved password \u{2014} edit the server to set it."
        );
        let gone = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(list_error(&gone), ListError::NotFound);
    }
}
