//! One session per phone, reconnecting, and losing the phone.

use std::io::ErrorKind;
use std::sync::Arc;

use mtp_rs::virtual_device::force_operation_wedge;
use nf_core::vfs::Vfs;
use nf_mtp::{DeviceId, PhoneError};

use crate::support::*;

#[test]
fn opening_twice_reuses_the_session() {
    let t = test_phone("reuse");
    let again = nf_mtp::open(&t.id).unwrap();
    assert!(Arc::ptr_eq(&t.phone, &again));
    assert_eq!(names(&again, "/"), ["Internal shared storage", "SD card"]);
}

#[test]
fn opening_an_absent_phone_says_it_is_not_connected() {
    let err = nf_mtp::open(&DeviceId::from_serial("nf-mtp-no-such-phone")).unwrap_err();
    assert!(matches!(err, PhoneError::Disconnected { .. }), "{err:?}");
    assert!(err.is_connection_problem());
    assert!(err.to_string().contains("Plug it in"), "{err}");
}

#[test]
fn a_stuck_phone_reconnects_on_the_next_call() {
    let t = test_phone("wedge");
    assert_eq!(names(&t.phone, INTERNAL), ["DCIM", "Download", "Music"]);
    assert!(force_operation_wedge(&t.serial));
    let err = t.phone.list(INTERNAL).unwrap_err();
    assert!(
        matches!(phone_error(&err), PhoneError::NotResponding { .. }),
        "{err:?}"
    );
    assert_eq!(err.kind(), ErrorKind::TimedOut);
    // The dead session was dropped; the next call opens a new one.
    assert_eq!(names(&t.phone, "/Internal shared storage/DCIM"), ["Camera"]);
}

#[test]
fn an_unplugged_phone_is_reported_as_disconnected() {
    let mut t = test_phone("unplug");
    assert_eq!(names(&t.phone, SD_CARD), ["Movies"]);
    t.unplug();
    // The session is still up (a virtual phone can't be pulled out), so end
    // it the way a stuck phone would; reconnecting then finds no phone.
    assert!(force_operation_wedge(&t.serial));
    let _ = t.phone.list(SD_CARD);
    let err = t.phone.list(SD_CARD).unwrap_err();
    assert!(
        matches!(phone_error(&err), PhoneError::Disconnected { .. }),
        "{err:?}"
    );
    assert_eq!(err.kind(), ErrorKind::NotConnected);
    assert!(phone_error(&err).is_connection_problem());
}

#[test]
fn closing_ends_the_session_and_using_it_again_reconnects() {
    let t = test_phone("close");
    t.phone.close();
    assert_eq!(names(&t.phone, SD_CARD), ["Movies"]);
}
