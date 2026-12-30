//! Mounted volumes and cloud locations, shared by the Devices, Servers and
//! Cloud sections (docs/specs/25-volumes.md "Refresh", 23 "Detection").
//!
//! A background loop lists the names in `/Volumes` every 1.5 s; when the
//! set changes (or a rescan is requested, e.g. after an eject) the volumes
//! are rescanned with their `statfs` facts (nobrowse, local vs network).
//! Cloud locations are rescanned on every tick (two small directory
//! reads). Nothing here runs on the main thread; the old lists are shown
//! until new ones are ready.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{App, AsyncApp, Context, Global, Task, WeakEntity};
use nf_core::cloud::CloudLocation;
use nf_core::volumes::{Volume, DEFAULT_BOOT_NAME};

const POLL: Duration = Duration::from_millis(1500);

/// The startup disk, as learned from `/Volumes`.
#[derive(Clone, PartialEq, Eq)]
struct BootVolume {
    /// Its display name.
    name: String,
    /// Its link in `/Volumes`, which leads to `/`.
    link: Option<PathBuf>,
}

impl Global for BootVolume {}

/// The startup disk's name ("Macintosh HD" until `/Volumes` was read).
pub fn boot_volume_name(cx: &App) -> String {
    cx.try_global::<BootVolume>()
        .map(|boot| boot.name.clone())
        .unwrap_or_else(|| DEFAULT_BOOT_NAME.to_string())
}

/// `path` without the detour over the startup disk's link in `/Volumes`:
/// "/Volumes/Macintosh HD" is `/` (spec 25 "Go to Computer"). For places to
/// go to; a command on the link itself keeps the link's path, so that
/// deleting it can never mean the disk.
pub fn direct_path<'a>(path: &'a Path, cx: &App) -> Cow<'a, Path> {
    let link = cx
        .try_global::<BootVolume>()
        .and_then(|boot| boot.link.as_deref());
    nf_core::volumes::direct_path(path, link)
}

/// The label of a folder row: its name, the startup disk's name for `/`,
/// "iCloud Drive" for the iCloud Drive folder.
pub fn path_label(path: &Path, cx: &App) -> String {
    if path == Path::new("/") {
        return boot_volume_name(cx);
    }
    if path == nf_core::cloud::icloud_drive_dir(&nf_core::places::home_dir()) {
        return nf_core::cloud::ICLOUD_LABEL.to_string();
    }
    nf_core::entry::display_name(path)
}

pub struct Places {
    /// The boot disk first, then local volumes (Devices, spec 40 F11).
    pub devices: Vec<Volume>,
    /// Network shares (Servers).
    pub shares: Vec<Volume>,
    pub cloud: Vec<CloudLocation>,
    _poll: Task<()>,
}

struct Scan {
    devices: Vec<Volume>,
    shares: Vec<Volume>,
    boot_link: Option<PathBuf>,
}

fn scan_volumes() -> Scan {
    let volumes = nf_core::volumes::list_volumes();
    let (devices, shares) =
        nf_core::volumes::split_by_locality(volumes, |v| nf_core::volumes::is_local_mount(&v.path));
    Scan {
        devices,
        shares,
        boot_link: nf_core::volumes::boot_link(),
    }
}

fn volume_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir("/Volumes")
        .map(|read| {
            read.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

impl Places {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let home = nf_core::places::home_dir();
        // Cloud folders are local directories: read them now so the first
        // frame is complete. Volumes may stall on a dead share: background.
        let cloud = nf_core::cloud::scan_locations(&home);
        let poll = cx.spawn(async move |this, cx| {
            let mut last_names: Option<Vec<String>> = None;
            loop {
                let home = home.clone();
                let (names, cloud) = cx
                    .background_executor()
                    .spawn(async move { (volume_names(), nf_core::cloud::scan_locations(&home)) })
                    .await;
                if last_names.as_ref() != Some(&names) {
                    last_names = Some(names);
                    if Self::rescan_volumes(&this, cx).await.is_err() {
                        break;
                    }
                }
                let alive = this.update(cx, |this, cx| {
                    if this.cloud != cloud {
                        this.cloud = cloud;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(POLL).await;
            }
        });
        Places {
            devices: vec![Volume {
                name: DEFAULT_BOOT_NAME.into(),
                path: PathBuf::from("/"),
                is_boot: true,
            }],
            shares: Vec::new(),
            cloud,
            _poll: poll,
        }
    }

    async fn rescan_volumes(this: &WeakEntity<Self>, cx: &mut AsyncApp) -> Result<(), ()> {
        let scan = cx
            .background_executor()
            .spawn(async { scan_volumes() })
            .await;
        this.update(cx, |this, cx| this.apply(scan, cx))
            .map_err(|_| ())
    }

    fn apply(&mut self, scan: Scan, cx: &mut Context<Self>) {
        if let Some(boot) = scan.devices.iter().find(|v| v.is_boot) {
            let boot = BootVolume {
                name: boot.name.clone(),
                link: scan.boot_link,
            };
            let renamed = boot_volume_name(cx) != boot.name;
            if cx.try_global::<BootVolume>() != Some(&boot) {
                cx.set_global(boot);
            }
            if renamed {
                cx.refresh_windows();
            }
        }
        if self.devices != scan.devices || self.shares != scan.shares {
            self.devices = scan.devices;
            self.shares = scan.shares;
            cx.notify();
        }
    }

    /// Rescan volumes and cloud locations now (after an eject).
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        let home = nf_core::places::home_dir();
        cx.spawn(async move |this, cx| {
            Self::rescan_volumes(&this, cx).await.ok();
            let cloud = cx
                .background_executor()
                .spawn(async move { nf_core::cloud::scan_locations(&home) })
                .await;
            this.update(cx, |this, cx| {
                if this.cloud != cloud {
                    this.cloud = cloud;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
