//! The polling side of live refresh (spec 17 "Polling fallback"): which
//! folders FSEvents can't be trusted with, and a cheap signature that
//! changes when a folder's direct entries change.
//!
//! Everything that touches the disk here is blocking: call it off the UI
//! thread.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::SystemTime;

/// How one folder is kept up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchPlan {
    /// Use FSEvents.
    pub events: bool,
    /// Check the folder's [`Signature`] once per second.
    pub poll: bool,
    /// Include the entry names in the signature (cloud folders, where
    /// providers add files without touching the folder's date).
    pub hash_names: bool,
}

impl WatchPlan {
    /// A local folder: FSEvents only.
    pub const LOCAL: WatchPlan = WatchPlan {
        events: true,
        poll: false,
        hash_names: false,
    };
    /// A folder on a network volume: FSEvents only reports changes made from
    /// this Mac, so it is polled instead.
    pub const NETWORK: WatchPlan = WatchPlan {
        events: false,
        poll: true,
        hash_names: false,
    };
    /// A cloud folder: watched and polled, names included.
    pub const CLOUD: WatchPlan = WatchPlan {
        events: true,
        poll: true,
        hash_names: true,
    };
}

/// Paths that may be on a network volume. Only these are checked with
/// `statfs` (no I/O to decide).
pub fn is_network_candidate(path: &Path) -> bool {
    ["/Volumes", "/Network", "/net"]
        .iter()
        .any(|root| path.starts_with(root) && path != Path::new(root))
}

/// Cloud provider folders: iCloud Drive, File Provider folders in
/// `~/Library/CloudStorage`, and a legacy `~/Dropbox`.
pub fn is_cloud_folder(path: &Path, home: &Path) -> bool {
    let under = |rel: &str| {
        let root = home.join(rel);
        path.starts_with(&root) && path != root
    };
    under("Library/Mobile Documents")
        || under("Library/CloudStorage")
        || path.starts_with(home.join("Dropbox"))
}

/// Decide how to watch `path`. Blocking: network candidates are checked
/// with `statfs` (a volume counts as network when it isn't local or when
/// `statfs` fails).
pub fn plan_for(path: &Path, home: &Path) -> WatchPlan {
    if is_network_candidate(path) {
        let network = match crate::space::space_info(path) {
            Ok(info) => !info.is_local,
            Err(_) => true,
        };
        if network {
            return WatchPlan::NETWORK;
        }
    }
    if is_cloud_folder(path, home) {
        WatchPlan::CLOUD
    } else {
        WatchPlan::LOCAL
    }
}

/// What a folder looked like at one moment. Two signatures differ when the
/// folder was changed in between.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signature {
    modified: Option<SystemTime>,
    /// Order-independent hash of the entry names, and their count.
    names: Option<(u64, usize)>,
}

/// The folder's [`Signature`]: its modification time and, with
/// `hash_names`, a hash of all entry names. Blocking.
pub fn signature(path: &Path, hash_names: bool) -> Signature {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let names = hash_names.then(|| {
        let names = std::fs::read_dir(path)
            .map(|read| {
                read.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        hash_names_unordered(names.iter().map(String::as_str))
    });
    Signature { modified, names }
}

/// An order-independent hash of `names` plus their count.
pub fn hash_names_unordered<'a>(names: impl IntoIterator<Item = &'a str>) -> (u64, usize) {
    let mut sum = 0u64;
    let mut xor = 0u64;
    let mut count = 0usize;
    for name in names {
        let mut hasher = DefaultHasher::new();
        name.hash(&mut hasher);
        let h = hasher.finish();
        sum = sum.wrapping_add(h);
        xor ^= h.rotate_left(17);
        count += 1;
    }
    (sum ^ xor.wrapping_mul(0x9E37_79B9_7F4A_7C15), count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn network_candidates() {
        assert!(is_network_candidate(Path::new("/Volumes/Share/docs")));
        assert!(is_network_candidate(Path::new("/Network/Servers/x")));
        assert!(is_network_candidate(Path::new("/net/host/export")));
        assert!(!is_network_candidate(Path::new("/Volumes")));
        assert!(!is_network_candidate(Path::new("/Users/me")));
        assert!(!is_network_candidate(Path::new("/VolumesX/a")));
    }

    #[test]
    fn cloud_folders() {
        let home = PathBuf::from("/Users/me");
        let cloud = |p: &str| is_cloud_folder(Path::new(p), &home);
        assert!(cloud(
            "/Users/me/Library/Mobile Documents/com~apple~CloudDocs"
        ));
        assert!(cloud("/Users/me/Library/CloudStorage/Dropbox/Work"));
        assert!(cloud("/Users/me/Dropbox"));
        assert!(!cloud("/Users/me/Library/CloudStorage"));
        assert!(!cloud("/Users/me/Documents"));
        assert!(!cloud("/Users/other/Dropbox"));
    }

    #[test]
    fn plans() {
        let home = PathBuf::from("/Users/me");
        assert_eq!(plan_for(Path::new("/tmp"), &home), WatchPlan::LOCAL);
        assert_eq!(
            plan_for(Path::new("/Users/me/Library/CloudStorage/X"), &home),
            WatchPlan::CLOUD
        );
        // statfs fails for a missing mount: treated as network.
        assert_eq!(
            plan_for(Path::new("/Volumes/nf-missing-share-xyz"), &home),
            WatchPlan::NETWORK
        );
    }

    #[test]
    fn name_hash_ignores_order() {
        let a = hash_names_unordered(["a", "b", "c"]);
        let b = hash_names_unordered(["c", "a", "b"]);
        assert_eq!(a, b);
        assert_eq!(a.1, 3);
        assert_ne!(a, hash_names_unordered(["a", "b", "d"]));
        assert_ne!(a, hash_names_unordered(["a", "b"]));
    }

    #[test]
    fn signature_changes_with_entries() {
        let dir = tempfile::tempdir().unwrap();
        let before = signature(dir.path(), true);
        assert_eq!(before, signature(dir.path(), true));
        std::fs::write(dir.path().join("new.txt"), b"x").unwrap();
        assert_ne!(before, signature(dir.path(), true));
    }
}
