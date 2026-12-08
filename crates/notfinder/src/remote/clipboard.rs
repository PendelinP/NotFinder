//! Copy and paste between the Mac and servers or phones (spec 41 §6).
//!
//! ⌘C in a remote tab remembers the items with their server or phone and
//! empties the system file clipboard (remote paths mean nothing to Finder,
//! and a later copy in Finder must be able to take over). ⌘C in a Mac tab
//! forgets them. ⌘V then follows [`decide`]: Mac files on the clipboard
//! always win.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Global};
use nf_core::vfs::Vfs;

use super::transfer::RemoteItems;

/// Items copied in a server or phone tab.
#[derive(Default)]
struct Remembered(Option<RemoteItems>);

impl Global for Remembered {}

/// ⌘C in a remote tab.
pub fn copy(vfs: Arc<dyn Vfs>, paths: Vec<String>, cx: &mut App) {
    if paths.is_empty() {
        return;
    }
    let count = paths.len();
    let place = vfs.display_name();
    // The system file clipboard and any pending Mac cut go.
    crate::ops::ops(cx).update(cx, |ops, cx| ops.put_files(Vec::new(), false, cx));
    cx.set_global(Remembered(Some(RemoteItems { vfs, paths })));
    let what = if count == 1 {
        "1 item".to_string()
    } else {
        format!("{count} items")
    };
    crate::notices::show(
        cx,
        format!("Copied {what} from \u{201c}{place}\u{201d}. Paste into a Mac folder to download."),
    );
}

/// ⌘C in a Mac tab: the Mac files take over.
pub fn forget(cx: &mut App) {
    if remembered(cx).is_some() {
        cx.set_global(Remembered(None));
    }
}

/// The items remembered by the last ⌘C in a remote tab.
pub fn remembered(cx: &App) -> Option<RemoteItems> {
    cx.try_global::<Remembered>().and_then(|r| r.0.clone())
}

/// What ⌘V does (spec 41 §6 table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paste {
    /// Mac files into a Mac folder: the normal paste.
    MacToMac,
    /// Mac files into a remote folder.
    Upload(Vec<PathBuf>),
    /// Remembered remote items into a Mac folder.
    Download,
    /// Remembered remote items into a remote folder.
    RefuseRemoteToRemote,
    Nothing,
}

/// Decide a paste from the Mac files on the clipboard, whether remote
/// items are remembered, and whether the destination is remote.
pub fn decide(mac_files: Vec<PathBuf>, remembered: bool, into_remote: bool) -> Paste {
    match (mac_files.is_empty(), remembered, into_remote) {
        (false, _, false) => Paste::MacToMac,
        (false, _, true) => Paste::Upload(mac_files),
        (true, true, false) => Paste::Download,
        (true, true, true) => Paste::RefuseRemoteToRemote,
        (true, false, _) => Paste::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paste_decision_table() {
        let files = || vec![PathBuf::from("/Users/me/a.txt")];
        // Mac → Mac, whatever is remembered.
        assert_eq!(decide(files(), false, false), Paste::MacToMac);
        assert_eq!(decide(files(), true, false), Paste::MacToMac);
        // Mac → remote uploads; Finder files win over remembered items.
        assert_eq!(decide(files(), false, true), Paste::Upload(files()));
        assert_eq!(decide(files(), true, true), Paste::Upload(files()));
        // Remote → Mac downloads; remote → remote is refused.
        assert_eq!(decide(Vec::new(), true, false), Paste::Download);
        assert_eq!(decide(Vec::new(), true, true), Paste::RefuseRemoteToRemote);
        assert_eq!(decide(Vec::new(), false, true), Paste::Nothing);
        assert_eq!(decide(Vec::new(), false, false), Paste::Nothing);
    }
}
