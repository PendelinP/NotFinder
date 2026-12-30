//! The safety net between the Mac-only file code and server or phone tabs:
//! nothing may ever touch a Mac file because a remote item's path happens to
//! match one.
//!
//! Two layers:
//!
//! 1. **Paths that can't exist.** A remote listing entry's `Entry::path` is
//!    [`entry_path`]: the remote path under `/dev/null`. `/dev/null` is a
//!    device, so nothing can exist below it, nothing can be created there,
//!    and every file call on such a path fails (`ENOTDIR`). Code that forgets
//!    to check the tab's location therefore fails harmlessly instead of
//!    reading, trashing or overwriting a Mac file. [`remote_path`] turns it
//!    back into the path inside the remote.
//! 2. **Routing.** Every file command is looked up in [`route`] when the
//!    active tab shows a server or phone (`remote::register` intercepts them
//!    in the capture phase, before the Mac handlers see them): it either
//!    runs as a remote operation or is refused with a notice. No command
//!    falls through to the Mac code.

use std::path::{Path, PathBuf};

use nf_i18n::{tf, tr, tr_in};

/// Where remote entries' paths live (see the module docs).
pub const SENTINEL: &str = "/dev/null";

/// The `Entry::path` of `name` in the remote folder `dir`.
pub fn entry_path(dir: &str, name: &str) -> PathBuf {
    let remote = nf_core::vfs::join(dir, name);
    Path::new(SENTINEL).join(remote.trim_start_matches('/'))
}

/// The path inside the remote of an [`entry_path`], or `None` for a Mac
/// path.
pub fn remote_path(path: &Path) -> Option<String> {
    let rest = path.strip_prefix(SENTINEL).ok()?;
    Some(format!("/{}", rest.to_string_lossy()))
}

/// Whether `path` is a remote entry's path (never a Mac file).
pub fn is_remote_entry(path: &Path) -> bool {
    path.starts_with(SENTINEL)
}

/// A file command, as the guard sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileAction {
    Open,
    Copy,
    Cut,
    Paste,
    /// ⌥⌘V: "Move Item Here".
    PasteMove,
    CopyPath,
    Rename,
    BatchRename,
    Duplicate,
    NewFolder,
    NewFile,
    MakeAlias,
    MakeSymlink,
    Compress,
    Extract,
    MoveToTrash,
    DeleteImmediately,
    RevealInFinder,
    Share,
    OpenWith,
    Tag,
    CopyToOtherPane,
    MoveToOtherPane,
    QuickLook,
    GetInfo,
    ShowPackageContents,
    ShowContextMenu,
    RunScript,
    ImageTool,
    CloudAction,
    AddToDropStack,
    /// Move or copy the Drop Stack here (spec 43).
    DeliverDropStack,
}

impl FileAction {
    /// Every command, for tests.
    #[cfg(test)]
    pub const ALL: [FileAction; 32] = [
        FileAction::Open,
        FileAction::Copy,
        FileAction::Cut,
        FileAction::Paste,
        FileAction::PasteMove,
        FileAction::CopyPath,
        FileAction::Rename,
        FileAction::BatchRename,
        FileAction::Duplicate,
        FileAction::NewFolder,
        FileAction::NewFile,
        FileAction::MakeAlias,
        FileAction::MakeSymlink,
        FileAction::Compress,
        FileAction::Extract,
        FileAction::MoveToTrash,
        FileAction::DeleteImmediately,
        FileAction::RevealInFinder,
        FileAction::Share,
        FileAction::OpenWith,
        FileAction::Tag,
        FileAction::CopyToOtherPane,
        FileAction::MoveToOtherPane,
        FileAction::QuickLook,
        FileAction::GetInfo,
        FileAction::ShowPackageContents,
        FileAction::ShowContextMenu,
        FileAction::RunScript,
        FileAction::ImageTool,
        FileAction::CloudAction,
        FileAction::AddToDropStack,
        FileAction::DeliverDropStack,
    ];

    /// The command's name in a refusal ("Duplicate isn't available …").
    fn label(self) -> &'static str {
        match self {
            FileAction::Duplicate => tr("Duplicate"),
            FileAction::MakeAlias => tr("Make Alias"),
            FileAction::MakeSymlink => tr("Make Symlink"),
            FileAction::Compress => tr("Compress"),
            FileAction::Extract => tr("Extract"),
            FileAction::RevealInFinder => tr("Reveal in Finder"),
            FileAction::Share => tr("Share"),
            FileAction::OpenWith => tr("Open With"),
            FileAction::Tag => tr("Tags"),
            FileAction::GetInfo => tr("Get Info"),
            FileAction::ShowPackageContents => tr("Show Package Contents"),
            FileAction::RunScript => tr("Script actions"),
            FileAction::ImageTool => tr("Quick Actions"),
            FileAction::CloudAction => tr("iCloud actions"),
            FileAction::BatchRename => tr("Renaming several items"),
            _ => tr_in("command that isn't available", "This"),
        }
    }
}

/// A remote operation (`remote::ops`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RemoteOp {
    /// Folders: go into them; files: download a copy and open it.
    Open,
    /// Into ~/Downloads, keep-both names.
    Download,
    /// Remember the items for a paste into a Mac folder.
    Copy,
    CopyPath,
    Rename,
    /// Permanently, after a confirmation.
    Delete,
    NewFolder,
    NewFile,
    /// Upload the Mac files on the pasteboard into this folder.
    Paste,
    /// Download into the other pane's Mac folder (split view).
    CopyToOtherPane,
    ShowMenu,
    /// Show or hide the preview, which also works for remote items.
    TogglePreview,
}

/// What a file command does in a server or phone tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Remote(RemoteOp),
    /// A notice saying why not.
    Refuse(String),
}

/// The refusal for cut and move (spec 41 §5).
pub const CUT_REFUSED: &str =
    "Cut isn\u{2019}t supported on a server or phone. Copy instead, paste into a Mac folder, then delete.";

/// What `action` does in a tab showing a server (`phone` false) or a
/// phone. Never anything that would run the Mac file code.
pub fn route(action: FileAction, phone: bool) -> Route {
    use FileAction as A;
    match action {
        A::Open => Route::Remote(RemoteOp::Open),
        A::Copy => Route::Remote(RemoteOp::Copy),
        A::Paste | A::PasteMove => Route::Remote(RemoteOp::Paste),
        A::CopyPath => Route::Remote(RemoteOp::CopyPath),
        A::Rename => Route::Remote(RemoteOp::Rename),
        A::NewFolder => Route::Remote(RemoteOp::NewFolder),
        A::NewFile => Route::Remote(RemoteOp::NewFile),
        A::MoveToTrash | A::DeleteImmediately => Route::Remote(RemoteOp::Delete),
        A::CopyToOtherPane => Route::Remote(RemoteOp::CopyToOtherPane),
        A::ShowContextMenu => Route::Remote(RemoteOp::ShowMenu),
        // The system panel only shows Mac files; the preview steps in.
        A::QuickLook => Route::Remote(RemoteOp::TogglePreview),
        A::Cut | A::MoveToOtherPane => Route::Refuse(tr(CUT_REFUSED).into()),
        A::AddToDropStack => Route::Refuse(tr(crate::drop_stack::REMOTE).into()),
        A::DeliverDropStack => Route::Refuse(tr(crate::drop_stack::NOT_TO_REMOTE).into()),
        other if phone => Route::Refuse(tf!(
            "{} isn\u{2019}t available for items on a phone.",
            other.label()
        )),
        other => Route::Refuse(tf!(
            "{} isn\u{2019}t available for items on a server.",
            other.label()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_entry_paths_can_never_be_mac_files() {
        let path = entry_path("/Users/me", "notes.txt");
        assert_eq!(path, PathBuf::from("/dev/null/Users/me/notes.txt"));
        assert!(is_remote_entry(&path));
        assert_eq!(remote_path(&path).as_deref(), Some("/Users/me/notes.txt"));
        assert_eq!(
            remote_path(&entry_path("/", "DCIM")).as_deref(),
            Some("/DCIM")
        );
        assert_eq!(remote_path(Path::new("/Users/me/notes.txt")), None);
        assert!(!is_remote_entry(Path::new("/dev/nullx/a")));
        // Nothing can be read, created or removed below /dev/null.
        let probe = entry_path("/tmp", "nf-guard-probe");
        assert!(probe.symlink_metadata().is_err());
        assert!(std::fs::write(&probe, b"x").is_err());
        assert!(std::fs::create_dir_all(&probe).is_err());
        assert!(std::fs::remove_file(&probe).is_err());
        assert!(std::fs::read_dir(probe.parent().unwrap()).is_err());
    }

    #[test]
    fn no_file_command_reaches_the_mac_code_in_a_remote_tab() {
        for phone in [false, true] {
            for action in FileAction::ALL {
                // `route` has no "let it through" answer at all; check the
                // operations that must run remotely and the refusals.
                match route(action, phone) {
                    Route::Remote(op) => assert!(matches!(
                        (action, op),
                        (FileAction::Open, RemoteOp::Open)
                            | (FileAction::Copy, RemoteOp::Copy)
                            | (FileAction::Paste | FileAction::PasteMove, RemoteOp::Paste)
                            | (FileAction::CopyPath, RemoteOp::CopyPath)
                            | (FileAction::Rename, RemoteOp::Rename)
                            | (FileAction::NewFolder, RemoteOp::NewFolder)
                            | (FileAction::NewFile, RemoteOp::NewFile)
                            | (
                                FileAction::MoveToTrash | FileAction::DeleteImmediately,
                                RemoteOp::Delete
                            )
                            | (FileAction::CopyToOtherPane, RemoteOp::CopyToOtherPane)
                            | (FileAction::ShowContextMenu, RemoteOp::ShowMenu)
                            | (FileAction::QuickLook, RemoteOp::TogglePreview)
                    )),
                    Route::Refuse(text) => assert!(!text.is_empty()),
                }
            }
        }
    }

    #[test]
    fn refusals_read_well() {
        assert_eq!(
            route(FileAction::Cut, true),
            Route::Refuse(CUT_REFUSED.into())
        );
        assert_eq!(
            route(FileAction::Duplicate, false),
            Route::Refuse("Duplicate isn\u{2019}t available for items on a server.".into())
        );
        assert_eq!(
            route(FileAction::GetInfo, true),
            Route::Refuse("Get Info isn\u{2019}t available for items on a phone.".into())
        );
        // Quick Look's keys show or hide the preview instead.
        assert_eq!(
            route(FileAction::QuickLook, true),
            Route::Remote(RemoteOp::TogglePreview)
        );
        // Trash means a permanent delete on a remote (with a confirmation).
        assert_eq!(
            route(FileAction::MoveToTrash, false),
            Route::Remote(RemoteOp::Delete)
        );
    }
}
