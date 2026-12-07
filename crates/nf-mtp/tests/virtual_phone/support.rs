//! A virtual phone backed by temporary folders (mtp-rs `virtual-device`),
//! opened through the crate's public `open()` like a real one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Local, Offset, TimeZone};
use mtp_rs::virtual_device::{
    register_virtual_device, unregister_virtual_device, VirtualDeviceConfig, VirtualStorageConfig,
};
use mtp_rs::UtcOffset;
use nf_core::vfs::Vfs;
use nf_mtp::{DeviceId, PhoneError, PhoneVfs};
use tempfile::TempDir;

pub const INTERNAL: &str = "/Internal shared storage";
pub const SD_CARD: &str = "/SD card";
/// The modification date given to the seeded photo (2024-06-01 12:00 UTC).
pub const PHOTO_TIME: u64 = 1_717_243_200;

/// A registered virtual phone. Unregisters itself when dropped.
pub struct TestPhone {
    pub serial: String,
    pub id: DeviceId,
    pub phone: Arc<PhoneVfs>,
    internal: TempDir,
    /// Kept so the SD card's folder lives as long as the phone.
    _sd_card: TempDir,
    location: Option<u64>,
}

impl TestPhone {
    /// Folder backing `/Internal shared storage`.
    pub fn internal_dir(&self) -> &Path {
        self.internal.path()
    }

    /// Take the phone off the (virtual) bus, as if unplugged.
    pub fn unplug(&mut self) {
        if let Some(location) = self.location.take() {
            unregister_virtual_device(location);
        }
    }
}

impl Drop for TestPhone {
    fn drop(&mut self) {
        self.unplug();
    }
}

/// A unique serial per test, so tests can run in parallel.
fn serial(tag: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!(
        "nf-mtp-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// The local UTC offset at `secs`, as the phone's clock (Android reports
/// dates in its own zone, without saying which).
fn local_offset_at(secs: u64) -> UtcOffset {
    let at = Local.timestamp_opt(secs as i64, 0).unwrap();
    let minutes = at.offset().fix().local_minus_utc() / 60;
    UtcOffset::from_minutes(minutes as i16).unwrap()
}

pub fn write_file(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

pub fn set_mtime(path: &Path, secs: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// A phone with two storages. The internal one holds
/// `DCIM/Camera/IMG_0001.jpg` (dated [`PHOTO_TIME`]), `Download/readme.txt`
/// and an empty `Music` folder; the SD card holds `Movies/clip.mp4`.
pub fn test_phone(tag: &str) -> TestPhone {
    test_phone_with(tag, |_| {})
}

pub fn test_phone_with(tag: &str, adjust: impl FnOnce(&mut VirtualDeviceConfig)) -> TestPhone {
    let internal = tempfile::tempdir().unwrap();
    let sd_card = tempfile::tempdir().unwrap();
    let photo = internal.path().join("DCIM/Camera/IMG_0001.jpg");
    write_file(&photo, b"not really a jpeg");
    set_mtime(&photo, PHOTO_TIME);
    write_file(&internal.path().join("Download/readme.txt"), b"hello phone");
    fs::create_dir(internal.path().join("Music")).unwrap();
    write_file(&sd_card.path().join("Movies/clip.mp4"), &[7u8; 5000]);

    let serial = serial(tag);
    let mut config = VirtualDeviceConfig {
        manufacturer: "Google".into(),
        model: "Pixel 8".into(),
        serial: serial.clone(),
        storages: vec![
            VirtualStorageConfig {
                description: "Internal shared storage".into(),
                capacity: 64 << 30,
                backing_dir: internal.path().to_path_buf(),
                read_only: false,
            },
            VirtualStorageConfig {
                description: "SD card".into(),
                capacity: 32 << 30,
                backing_dir: sd_card.path().to_path_buf(),
                read_only: false,
            },
        ],
        event_poll_interval: Duration::ZERO,
        watch_backing_dirs: false,
        utc_offset: local_offset_at(PHOTO_TIME),
        dates_include_offset: false,
        ..Default::default()
    };
    adjust(&mut config);
    let info = register_virtual_device(&config);
    let id = DeviceId::from_serial(&serial);
    let phone = nf_mtp::open(&id).expect("open the virtual phone");
    TestPhone {
        serial,
        id,
        phone,
        internal,
        _sd_card: sd_card,
        location: Some(info.location_id),
    }
}

/// Names in a listing, sorted.
pub fn names(phone: &PhoneVfs, path: &str) -> Vec<String> {
    let mut names: Vec<String> = phone
        .list(path)
        .unwrap_or_else(|e| panic!("list {path}: {e}"))
        .into_iter()
        .map(|e| e.name)
        .collect();
    names.sort();
    names
}

/// The `PhoneError` inside an io::Error, which must be there.
pub fn phone_error(err: &io::Error) -> &PhoneError {
    PhoneError::from_io(err).unwrap_or_else(|| panic!("not a phone error: {err:?}"))
}

/// Every file below `root` with its contents, relative paths sorted.
pub fn tree(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut out = Vec::new();
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let rel = path.strip_prefix(root).unwrap().to_path_buf();
            if path.is_dir() {
                out.push((rel, None));
                walk(root, &path, out);
            } else {
                out.push((rel, Some(fs::read(&path).unwrap())));
            }
        }
    }
    walk(root, root, &mut out);
    out
}

/// Seconds since the epoch of a file's modification date.
pub fn mtime_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A progress callback that records the last value.
pub fn recorder() -> (Arc<AtomicUsize>, impl Fn(u64) + Send + Sync) {
    let last = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&last);
    (last, move |bytes| {
        seen.store(bytes as usize, Ordering::SeqCst)
    })
}
