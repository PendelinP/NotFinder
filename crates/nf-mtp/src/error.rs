//! Errors, phrased for the person in front of the screen.
//!
//! Every [`Vfs`](nf_core::vfs::Vfs) call returns `std::io::Error`. Errors that
//! come from the phone carry a [`PhoneError`] inside (get it back with
//! [`PhoneError::from_io`]); its `Display` text is ready for a banner, and
//! `io::Error::kind()` gives a coarse category. Errors from the local file
//! system (a full disk, a missing local folder) are passed through unchanged.

use std::fmt;
use std::io;

use nf_i18n::{tf, tr};

/// Something went wrong with a phone. `Display` is a complete sentence for the
/// user.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PhoneError {
    /// The phone shows no storage, which Android does while it is locked.
    Locked { device: String },

    /// The phone is plugged in, but its USB connection is set to charging
    /// only (or another mode without file access).
    NotInFileTransferMode { device: String },

    /// The phone is no longer plugged in.
    Disconnected { device: String },

    /// The phone is still plugged in but stopped answering. The next call
    /// starts a fresh connection.
    NotResponding { device: String },

    /// Another app holds the phone's USB connection.
    InUseByAnotherApp { device: String },

    /// macOS refused access to the USB device.
    PermissionDenied { device: String },

    /// The phone is busy with something else; retrying soon may work.
    Busy { device: String },

    /// The phone refused the change: a read-only storage or a protected item.
    AccessDenied { device: String },

    /// The phone's storage is full.
    StorageFull { device: String },

    /// The phone can't do this at all.
    Unsupported { device: String, action: String },

    /// The item doesn't exist (any more).
    NotFound { path: String },

    /// The name is already taken. Nothing is ever overwritten.
    AlreadyExists { name: String },

    /// A folder was expected.
    NotAFolder { name: String },

    /// The name can't be used on the phone.
    InvalidName { name: String, reason: String },

    /// The operation makes no sense at this place, e.g. creating a folder next
    /// to the phone's storages or deleting a whole storage.
    NotAllowedHere { message: String },

    /// The transfer was cancelled.
    Cancelled,

    /// Anything else. `detail` is technical and meant for logs.
    Other { device: String, detail: String },
}

impl fmt::Display for PhoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&match self {
            PhoneError::Locked { device } => tf!("{device} is locked. Unlock the phone to see its files, and tap \u{201c}Allow\u{201d} if it asks about access to phone data."),
            PhoneError::NotInFileTransferMode { device } => tf!("{device} is not set up for file transfer. On the phone, tap the \u{201c}USB\u{201d} notification and choose \u{201c}File transfer\u{201d}."),
            PhoneError::Disconnected { device } => tf!("{device} was disconnected. Plug it in again to continue."),
            PhoneError::NotResponding { device } => tf!("{device} stopped responding. Try again; if that doesn't help, unplug the phone and plug it in again."),
            PhoneError::InUseByAnotherApp { device } => tf!("{device} is in use by another app. Quit Android File Transfer, Image Capture, Photos, or any other app that may be using the phone, then try again."),
            PhoneError::PermissionDenied { device } => tf!("macOS did not allow access to {device}."),
            PhoneError::Busy { device } => tf!("{device} is busy. Wait a moment and try again."),
            PhoneError::AccessDenied { device } => tf!("{device} did not allow this. The storage may be read-only or the item protected."),
            PhoneError::StorageFull { device } => tf!("There is not enough free space on {device}."),
            PhoneError::Unsupported { device, action } => tf!("{device} does not support {action}."),
            PhoneError::NotFound { path } => tf!("\u{201c}{path}\u{201d} is not on the phone."),
            PhoneError::AlreadyExists { name } => tf!("An item named \u{201c}{name}\u{201d} already exists there."),
            PhoneError::NotAFolder { name } => tf!("\u{201c}{name}\u{201d} is not a folder."),
            PhoneError::InvalidName { name, reason } => tf!("\u{201c}{name}\u{201d} can't be used as a name: {reason}."),
            PhoneError::NotAllowedHere { message } => message.clone(),
            PhoneError::Cancelled => tr("The transfer was cancelled.").to_string(),
            PhoneError::Other { device, detail } => tf!("Something went wrong while talking to {device} ({detail})."),
        })
    }
}

impl std::error::Error for PhoneError {}

impl PhoneError {
    /// The `io::ErrorKind` this error is reported with.
    pub fn kind(&self) -> io::ErrorKind {
        use io::ErrorKind as K;
        match self {
            PhoneError::Locked { .. } => K::PermissionDenied,
            PhoneError::NotInFileTransferMode { .. } => K::Unsupported,
            PhoneError::Disconnected { .. } => K::NotConnected,
            PhoneError::NotResponding { .. } => K::TimedOut,
            PhoneError::InUseByAnotherApp { .. } | PhoneError::Busy { .. } => K::ResourceBusy,
            PhoneError::PermissionDenied { .. } | PhoneError::AccessDenied { .. } => {
                K::PermissionDenied
            }
            PhoneError::StorageFull { .. } => K::StorageFull,
            PhoneError::Unsupported { .. } => K::Unsupported,
            PhoneError::NotFound { .. } => K::NotFound,
            PhoneError::AlreadyExists { .. } => K::AlreadyExists,
            PhoneError::NotAFolder { .. } => K::NotADirectory,
            PhoneError::InvalidName { .. } => K::InvalidInput,
            PhoneError::NotAllowedHere { .. } => K::PermissionDenied,
            PhoneError::Cancelled => K::Interrupted,
            PhoneError::Other { .. } => K::Other,
        }
    }

    /// Whether this is about the phone as a whole (locked, unplugged, wrong
    /// USB mode, held by another app) rather than about one item. The UI shows
    /// these as a banner over the phone's tab, with a retry button.
    pub fn is_connection_problem(&self) -> bool {
        matches!(
            self,
            PhoneError::Locked { .. }
                | PhoneError::NotInFileTransferMode { .. }
                | PhoneError::Disconnected { .. }
                | PhoneError::NotResponding { .. }
                | PhoneError::InUseByAnotherApp { .. }
                | PhoneError::PermissionDenied { .. }
        )
    }

    /// The `PhoneError` inside an `io::Error` returned by this crate, if any.
    pub fn from_io(err: &io::Error) -> Option<&PhoneError> {
        err.get_ref()?.downcast_ref::<PhoneError>()
    }

    /// Translate an mtp-rs error. `device` is the phone's display name and
    /// `path` the item the operation was about.
    pub(crate) fn from_mtp(err: &mtp_rs::Error, device: &str, path: &str) -> PhoneError {
        use mtp_rs::Error as E;
        let device = device.to_owned();
        match err {
            E::NotFound | E::StaleHandle => PhoneError::NotFound {
                path: path.to_owned(),
            },
            E::AccessDenied => PhoneError::AccessDenied { device },
            E::ExclusiveAccess => PhoneError::InUseByAnotherApp { device },
            E::PermissionDenied => PhoneError::PermissionDenied { device },
            E::Unsupported => PhoneError::Unsupported {
                device,
                action: tr("this operation").to_owned(),
            },
            E::Busy => PhoneError::Busy { device },
            E::StorageFull => PhoneError::StorageFull { device },
            E::Cancelled => PhoneError::Cancelled,
            E::Disconnected | E::NoDevice => PhoneError::Disconnected { device },
            E::DeviceReset | E::Timeout => PhoneError::NotResponding { device },
            E::NameTooLong { .. } => PhoneError::InvalidName {
                name: nf_core::vfs::file_name(path).to_owned(),
                reason: tr("it is too long").to_owned(),
            },
            E::AlreadyExists => PhoneError::AlreadyExists {
                name: nf_core::vfs::file_name(path).to_owned(),
            },
            other => PhoneError::Other {
                device,
                detail: other.to_string(),
            },
        }
    }
}

impl From<PhoneError> for io::Error {
    fn from(err: PhoneError) -> Self {
        io::Error::new(err.kind(), err)
    }
}

/// An operation's failure before it is turned into an `io::Error`.
#[derive(Debug)]
pub(crate) enum Failure {
    /// Straight from mtp-rs; translated with the device name at the end.
    Mtp(mtp_rs::Error),
    /// Already phrased for the user.
    Phone(PhoneError),
    /// From the local file system; passed through unchanged.
    Local(io::Error),
}

impl Failure {
    /// The phone re-keyed an object handle we had cached: re-resolve and retry.
    pub fn is_stale(&self) -> bool {
        matches!(self, Failure::Mtp(e) if e.is_stale_handle())
    }

    /// The MTP session is unusable; the connection must be dropped and
    /// reopened.
    pub fn ends_session(&self) -> bool {
        matches!(
            self,
            Failure::Mtp(
                mtp_rs::Error::Disconnected
                    | mtp_rs::Error::NoDevice
                    | mtp_rs::Error::DeviceReset
                    | mtp_rs::Error::Timeout
            ) | Failure::Phone(PhoneError::Disconnected { .. } | PhoneError::NotResponding { .. })
        )
    }

    /// Phrase the failure for the user.
    pub fn into_io(self, device: &str, path: &str) -> io::Error {
        match self {
            Failure::Mtp(e) => PhoneError::from_mtp(&e, device, path).into(),
            Failure::Phone(e) => e.into(),
            Failure::Local(e) => e,
        }
    }
}

impl From<mtp_rs::Error> for Failure {
    fn from(e: mtp_rs::Error) -> Self {
        Failure::Mtp(e)
    }
}

impl From<PhoneError> for Failure {
    fn from(e: PhoneError) -> Self {
        Failure::Phone(e)
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Local(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtp_rs::Error as E;

    fn map(e: E) -> PhoneError {
        PhoneError::from_mtp(&e, "Pixel 8", "/Internal shared storage/DCIM")
    }

    #[test]
    fn mtp_errors_map_to_user_errors() {
        let device = "Pixel 8".to_owned();
        assert_eq!(
            map(E::ExclusiveAccess),
            PhoneError::InUseByAnotherApp {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::Disconnected),
            PhoneError::Disconnected {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::NoDevice),
            PhoneError::Disconnected {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::Timeout),
            PhoneError::NotResponding {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::DeviceReset),
            PhoneError::NotResponding {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::AccessDenied),
            PhoneError::AccessDenied {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::Busy),
            PhoneError::Busy {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::StorageFull),
            PhoneError::StorageFull {
                device: device.clone()
            }
        );
        assert_eq!(
            map(E::PermissionDenied),
            PhoneError::PermissionDenied { device }
        );
        assert_eq!(map(E::Cancelled), PhoneError::Cancelled);
    }

    #[test]
    fn item_errors_name_the_item() {
        let path = "/Internal shared storage/DCIM".to_owned();
        assert_eq!(
            map(E::NotFound),
            PhoneError::NotFound { path: path.clone() }
        );
        assert_eq!(map(E::StaleHandle), PhoneError::NotFound { path });
        assert_eq!(
            map(E::AlreadyExists),
            PhoneError::AlreadyExists {
                name: "DCIM".into()
            }
        );
        assert!(matches!(
            map(E::NameTooLong { units: 300 }),
            PhoneError::InvalidName { name, .. } if name == "DCIM"
        ));
        assert!(matches!(
            map(E::Other { detail: "GeneralError".into() }),
            PhoneError::Other { detail, .. } if detail.contains("GeneralError")
        ));
    }

    #[test]
    fn io_errors_carry_the_phone_error() {
        let err: io::Error = PhoneError::Locked {
            device: "Pixel 8".into(),
        }
        .into();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(err.to_string().starts_with("Pixel 8 is locked."));
        let inner = PhoneError::from_io(&err).unwrap();
        assert!(inner.is_connection_problem());

        let plain = io::Error::new(io::ErrorKind::NotFound, "local");
        assert_eq!(PhoneError::from_io(&plain), None);
    }

    #[test]
    fn kinds_match_the_situation() {
        let d = || "P".to_owned();
        assert_eq!(
            PhoneError::InUseByAnotherApp { device: d() }.kind(),
            io::ErrorKind::ResourceBusy
        );
        assert_eq!(
            PhoneError::Disconnected { device: d() }.kind(),
            io::ErrorKind::NotConnected
        );
        assert_eq!(
            PhoneError::AlreadyExists { name: d() }.kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            PhoneError::NotAFolder { name: d() }.kind(),
            io::ErrorKind::NotADirectory
        );
        assert!(!PhoneError::NotFound { path: d() }.is_connection_problem());
        assert!(PhoneError::NotInFileTransferMode { device: d() }.is_connection_problem());
    }

    #[test]
    fn messages_are_sentences_for_people() {
        let msg = PhoneError::NotInFileTransferMode {
            device: "Pixel 8".into(),
        }
        .to_string();
        assert!(msg.contains("File transfer"), "{msg}");
        let msg = PhoneError::InUseByAnotherApp {
            device: "Pixel 8".into(),
        }
        .to_string();
        assert!(msg.contains("Android File Transfer"), "{msg}");
    }

    #[test]
    fn failures_know_when_the_session_is_gone() {
        assert!(Failure::Mtp(E::Disconnected).ends_session());
        assert!(Failure::Mtp(E::Timeout).ends_session());
        assert!(!Failure::Mtp(E::Busy).ends_session());
        assert!(Failure::Mtp(E::StaleHandle).is_stale());
        assert!(!Failure::Mtp(E::NotFound).is_stale());
        let local = io::Error::new(io::ErrorKind::AlreadyExists, "x");
        let back = Failure::Local(local).into_io("P", "/a");
        assert_eq!(back.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(PhoneError::from_io(&back), None);
    }
}
