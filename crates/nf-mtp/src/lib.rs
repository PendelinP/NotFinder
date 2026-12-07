//! Android phones (MTP over USB) behind the nf-core [`Vfs`](nf_core::vfs::Vfs)
//! trait. See docs/ARCHITECTURE.md.
//!
//! Nothing has to be installed: no Android File Transfer, no libmtp. The
//! protocol is spoken in pure Rust by [`mtp_rs`] on top of `nusb`.
//!
//! # Using it from the UI
//!
//! 1. Poll [`list_devices`] every couple of seconds (it only reads the USB
//!    registry and never opens a device) and show the phones in the sidebar.
//! 2. When the user opens one, call [`open`] with its [`DeviceId`] on a
//!    background thread. It returns an `Arc<`[`PhoneVfs`]`>`, which implements
//!    [`Vfs`](nf_core::vfs::Vfs) with kind [`VfsKind::Phone`](nf_core::vfs::VfsKind::Phone).
//!    Opening the same phone again returns the same session.
//! 3. Errors come back as `std::io::Error`. For problems with the phone, the
//!    error carries a [`PhoneError`] whose text is ready for a banner; get it
//!    with [`PhoneError::from_io`] and check
//!    [`PhoneError::is_connection_problem`] to decide between a banner for the
//!    whole phone and a message about one item.
//!
//! # Paths
//!
//! `/` lists the phone's storages as folders, named by their description
//! ("Internal shared storage", "SD card"). Below that are the phone's real
//! folders, e.g. `/Internal shared storage/DCIM/Camera`. Names are matched
//! exactly first and then ignoring letter case, as Android does. The title
//! strip shows [`display_url`](nf_core::vfs::Vfs::display_url), e.g.
//! `mtp://Pixel 8/Internal shared storage/DCIM`.
//!
//! # What the phone may answer
//!
//! * A locked phone shows no storage: listing `/` fails with
//!   [`PhoneError::Locked`] until the phone is unlocked.
//! * A phone set to "Charging only" can't be opened:
//!   [`PhoneError::NotInFileTransferMode`]. Discovery still lists it (with
//!   [`UsbMode::NoFileTransfer`]) when it can be recognised as an Android phone.
//! * Android File Transfer, Image Capture and similar apps may hold the
//!   phone: [`PhoneError::InUseByAnotherApp`].
//! * Unplugging gives [`PhoneError::Disconnected`]; plugging the phone in
//!   again makes the next call reconnect by itself.

mod cache;
mod connection;
mod dates;
mod discovery;
mod error;
mod names;
mod ops;
mod phone;
mod transfer;

pub use discovery::{list_devices, DeviceId, PhoneDevice, UsbMode};
pub use error::PhoneError;
pub use phone::{open, PhoneVfs, StorageSpace};
