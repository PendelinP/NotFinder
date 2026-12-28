//! [`PhoneVfs`]: one phone as a [`Vfs`], with its long-lived MTP session.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use futures::executor::block_on;
use mtp_rs::MtpDevice;
use nf_core::vfs::{self, Progress, Vfs, VfsEntry, VfsKind};
use nf_i18n::tr;
use parking_lot::Mutex;

use crate::connection::{Connection, Target};
use crate::discovery::{self, DeviceId, UsbMode, UsbSummary};
use crate::error::{Failure, PhoneError};
use crate::{names, ops, transfer};

/// Phones opened so far. A second [`open`] of the same phone returns the
/// same [`PhoneVfs`] (and so the same MTP session) while it is alive.
static SESSIONS: Mutex<Vec<(DeviceId, Weak<PhoneVfs>)>> = Mutex::new(Vec::new());

/// Open a phone found by [`list_devices`](crate::list_devices).
///
/// The MTP session is started right away, so problems such as another app
/// holding the phone or the wrong USB mode show up here. While the returned
/// `Arc` (or a clone) is alive, opening the same id again returns it, so a
/// phone has one session however many tabs show it. The session reconnects
/// by itself after the phone was unplugged and plugged in again, or after the
/// USB mode was switched.
///
/// Blocks for up to the USB timeout; call it off the main thread.
pub fn open(id: &DeviceId) -> Result<Arc<PhoneVfs>, PhoneError> {
    let mut sessions = SESSIONS.lock();
    sessions.retain(|(_, phone)| phone.strong_count() > 0);
    if let Some(phone) = sessions
        .iter()
        .find(|(known, _)| known == id)
        .and_then(|(_, phone)| phone.upgrade())
    {
        return Ok(phone);
    }
    let phone = Arc::new(PhoneVfs::connect(id)?);
    sessions.push((id.clone(), Arc::downgrade(&phone)));
    Ok(phone)
}

/// Total and free bytes of one storage on a phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageSpace {
    pub total: u64,
    pub free: u64,
}

/// An Android phone (or other MTP device) as a [`Vfs`] of kind
/// [`VfsKind::Phone`].
///
/// `/` lists the phone's storages as folders ("Internal shared storage", an
/// SD card); below them are the real folders and files. Every method blocks;
/// run them on a background executor.
pub struct PhoneVfs {
    id: DeviceId,
    name: String,
    conn: Mutex<Option<Arc<Connection>>>,
}

impl PhoneVfs {
    fn connect(id: &DeviceId) -> Result<Self, PhoneError> {
        let (device, name) = open_device(id)?;
        let conn = Connection::new(device, name.clone());
        Ok(Self {
            id: id.clone(),
            name,
            conn: Mutex::new(Some(Arc::new(conn))),
        })
    }

    /// The id this phone was opened with.
    pub fn id(&self) -> &DeviceId {
        &self.id
    }

    /// Size and free space of the storage `path` is on, or `None` for `/`.
    pub fn space(&self, path: &str) -> io::Result<Option<StorageSpace>> {
        self.run(path, |conn| {
            let slot = match conn.resolve(path)?.target {
                Target::Root => return Ok(None),
                Target::Storage(slot) | Target::Object { slot, .. } => slot,
            };
            let info = block_on(conn.device.storage(slot.id()))?.info().clone();
            Ok(Some(StorageSpace {
                total: info.total_capacity,
                free: info.free_space,
            }))
        })
    }

    /// End the MTP session now (for an "Eject" button). The phone can be
    /// unplugged afterwards; using this `PhoneVfs` again starts a new session.
    pub fn close(&self) {
        if let Some(conn) = self.conn.lock().take() {
            if let Err(e) = block_on(conn.device.clone().close()) {
                log::debug!("closing the MTP session of {}: {e}", self.name);
            }
        }
    }

    /// The open connection, or a new one.
    fn connection(&self) -> Result<Arc<Connection>, Failure> {
        let mut slot = self.conn.lock();
        if let Some(conn) = slot.as_ref() {
            return Ok(Arc::clone(conn));
        }
        let (device, _) = open_device(&self.id)?;
        let conn = Arc::new(Connection::new(device, self.name.clone()));
        *slot = Some(Arc::clone(&conn));
        Ok(conn)
    }

    fn drop_connection(&self, conn: &Arc<Connection>) {
        let mut slot = self.conn.lock();
        if slot.as_ref().is_some_and(|c| Arc::ptr_eq(c, conn)) {
            *slot = None;
        }
    }

    /// Run `op` on the session. A stale handle clears the cache and retries
    /// once; a dead session is dropped so the next call reconnects.
    fn run<T>(&self, path: &str, op: impl Fn(&Connection) -> Result<T, Failure>) -> io::Result<T> {
        let conn = self
            .connection()
            .map_err(|f| self.explain_lost(f).into_io(&self.name, path))?;
        let mut result = op(&conn);
        if matches!(&result, Err(f) if f.is_stale()) {
            conn.forget_all();
            result = op(&conn);
        }
        result.map_err(|failure| {
            if failure.ends_session() {
                self.drop_connection(&conn);
                self.explain_lost(failure).into_io(&self.name, path)
            } else {
                failure.into_io(&self.name, path)
            }
        })
    }

    /// Tell "unplugged" from "switched to charging only" from "stuck".
    fn explain_lost(&self, failure: Failure) -> Failure {
        let gone = matches!(
            failure,
            Failure::Mtp(mtp_rs::Error::Disconnected | mtp_rs::Error::NoDevice)
                | Failure::Phone(PhoneError::Disconnected { .. })
        );
        if !gone {
            return failure;
        }
        lost_reason(discovery::find_usb(&self.id).as_ref(), &self.name).into()
    }
}

/// Why a session ended with "no device", judged by what is on the USB bus
/// now: nothing (unplugged), the phone without file access (USB mode
/// switched to charging only), or the phone still browsable (it stalled).
fn lost_reason(usb: Option<&UsbSummary>, device: &str) -> PhoneError {
    let device = device.to_owned();
    match usb {
        None => PhoneError::Disconnected { device },
        Some(usb) if browsable(usb) => PhoneError::NotResponding { device },
        Some(_) => PhoneError::NotInFileTransferMode { device },
    }
}

fn browsable(usb: &UsbSummary) -> bool {
    usb.to_phone().is_some_and(|p| p.mode.can_browse())
}

/// Before opening: a device that is plugged in but offers no file access
/// can't be opened. Returns the USB ids to hand to mtp-rs, if the device was
/// found on the bus at all.
fn check_file_access(
    usb: Option<&UsbSummary>,
    device: &str,
) -> Result<Option<(u16, u16)>, PhoneError> {
    let Some(usb) = usb else {
        return Ok(None);
    };
    match usb.to_phone().map(|p| p.mode) {
        Some(UsbMode::FileTransfer | UsbMode::PhotoTransfer) => {
            Ok(Some((usb.vendor_id, usb.product_id)))
        }
        _ => Err(PhoneError::NotInFileTransferMode {
            device: device.to_owned(),
        }),
    }
}

/// Start an MTP session with the phone `id` names. Returns the device and its
/// display name.
fn open_device(id: &DeviceId) -> Result<(MtpDevice, String), PhoneError> {
    let usb = discovery::find_usb(id);
    let mut name = usb.as_ref().map(UsbSummary::display_name);
    let fallback = || name.clone().unwrap_or_else(|| tr("The phone").to_owned());
    let mut builder = MtpDevice::builder();
    if let Some(known) = check_file_access(usb.as_ref(), &fallback())? {
        builder = builder.known_devices(&[known]);
    }
    // Devices nusb doesn't show (such as test devices) are still looked up by
    // mtp-rs; a missing device then ends as `NoDevice`.
    let opened = match (id.serial(), id.port()) {
        (Some(serial), _) => block_on(builder.open_by_serial(serial)),
        (None, Some((vid, pid, _))) => {
            let location = MtpDevice::list_devices_with_known(&[(vid, pid)])
                .ok()
                .and_then(|all| {
                    all.into_iter().find(|d| {
                        d.vendor_id == vid && d.product_id == pid && d.serial_number.is_none()
                    })
                })
                .map(|d| d.location_id);
            match location {
                Some(location) => block_on(builder.open_by_location(location)),
                None => Err(mtp_rs::Error::NoDevice),
            }
        }
        _ => Err(mtp_rs::Error::NoDevice),
    };
    let device = opened.map_err(|e| PhoneError::from_mtp(&e, &fallback(), "/"))?;
    let name = name.take().unwrap_or_else(|| {
        let info = device.device_info();
        let vendor = discovery::vendor_name(Some(&info.manufacturer));
        discovery::device_name(&vendor, Some(&info.model))
    });
    Ok((device, name))
}

impl Vfs for PhoneVfs {
    fn kind(&self) -> VfsKind {
        VfsKind::Phone
    }

    fn display_name(&self) -> String {
        self.name.clone()
    }

    fn display_url(&self, path: &str) -> String {
        names::display_url(&self.name, path)
    }

    fn list(&self, path: &str) -> io::Result<Vec<VfsEntry>> {
        self.run(path, |conn| ops::list(conn, path))
    }

    fn stat(&self, path: &str) -> io::Result<VfsEntry> {
        self.run(path, |conn| ops::stat(conn, path))
    }

    /// Copy a file or folder from the phone into `local_dir`. `progress`
    /// receives the running total of bytes copied in this call. Never
    /// overwrites; a file that fails halfway is removed again.
    fn download(
        &self,
        path: &str,
        local_dir: &Path,
        progress: Progress<'_>,
    ) -> io::Result<PathBuf> {
        self.run(path, |conn| {
            transfer::download(conn, path, local_dir, progress)
        })
    }

    /// Copy a local file or folder into the phone folder `remote_dir`.
    /// `progress` receives the running total of bytes copied in this call.
    /// Fails with `AlreadyExists` if the name is taken (ignoring letter case,
    /// as Android does). `.DS_Store` files are left out.
    fn upload(&self, local: &Path, remote_dir: &str, progress: Progress<'_>) -> io::Result<String> {
        let target = local
            .file_name()
            .map(|n| vfs::join(remote_dir, &n.to_string_lossy()))
            .unwrap_or_else(|| remote_dir.to_owned());
        self.run(&target, |conn| {
            transfer::upload(conn, local, remote_dir, progress)
        })
    }

    fn create_dir(&self, parent: &str, name: &str) -> io::Result<String> {
        self.run(&vfs::join(parent, name), |conn| {
            ops::create_dir(conn, parent, name)
        })
    }

    fn create_file(&self, parent: &str, name: &str) -> io::Result<String> {
        self.run(&vfs::join(parent, name), |conn| {
            ops::create_file(conn, parent, name)
        })
    }

    fn rename(&self, path: &str, new_name: &str) -> io::Result<String> {
        self.run(path, |conn| ops::rename(conn, path, new_name))
    }

    fn delete(&self, path: &str) -> io::Result<()> {
        self.run(path, |conn| ops::delete(conn, path))
    }
}

impl std::fmt::Debug for PhoneVfs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhoneVfs")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::InterfaceSummary;

    fn phone_with(interfaces: &[(u8, u8, u8, &str)]) -> UsbSummary {
        UsbSummary {
            vendor_id: 0x18D1,
            product_id: 0x4EE7,
            class: 0,
            subclass: 0,
            protocol: 0,
            manufacturer: Some("Google".into()),
            product: Some("Pixel 8".into()),
            serial: Some("SERIAL".into()),
            bus: "01".into(),
            ports: vec![2],
            interfaces: interfaces
                .iter()
                .map(|&(class, subclass, protocol, name)| InterfaceSummary {
                    class,
                    subclass,
                    protocol,
                    name: Some(name.to_owned()),
                })
                .collect(),
        }
    }

    const MTP: (u8, u8, u8, &str) = (0xFF, 0xFF, 0x00, "MTP");
    const PTP: (u8, u8, u8, &str) = (0x06, 0x01, 0x01, "PTP");
    const ADB: (u8, u8, u8, &str) = (0xFF, 0x42, 0x01, "ADB Interface");

    #[test]
    fn charging_only_phones_are_not_opened() {
        let charging = phone_with(&[ADB]);
        assert_eq!(
            check_file_access(Some(&charging), "Pixel 8"),
            Err(PhoneError::NotInFileTransferMode {
                device: "Pixel 8".into()
            })
        );
        // No interfaces at all: charging only without USB debugging.
        assert!(check_file_access(Some(&phone_with(&[])), "Pixel 8").is_err());
    }

    #[test]
    fn file_and_photo_transfer_phones_are_opened() {
        let mtp = phone_with(&[MTP, ADB]);
        assert_eq!(
            check_file_access(Some(&mtp), "Pixel 8"),
            Ok(Some((0x18D1, 0x4EE7)))
        );
        let ptp = phone_with(&[PTP]);
        assert!(matches!(
            check_file_access(Some(&ptp), "Pixel 8"),
            Ok(Some(_))
        ));
        // Not on the bus: mtp-rs looks for it (and reports it missing).
        assert_eq!(check_file_access(None, "Pixel 8"), Ok(None));
    }

    #[test]
    fn a_lost_session_is_explained_by_what_is_plugged_in() {
        let device = || "Pixel 8".to_owned();
        assert_eq!(
            lost_reason(None, "Pixel 8"),
            PhoneError::Disconnected { device: device() }
        );
        assert_eq!(
            lost_reason(Some(&phone_with(&[ADB])), "Pixel 8"),
            PhoneError::NotInFileTransferMode { device: device() }
        );
        assert_eq!(
            lost_reason(Some(&phone_with(&[MTP])), "Pixel 8"),
            PhoneError::NotResponding { device: device() }
        );
    }
}
