//! File operations and the file clipboard (spec 35 §2, spec 20). The
//! handlers live in `workspace/file_ops.rs`; this file only declares the
//! commands.

use std::path::PathBuf;

use gpui::{actions, Action, WeakEntity};
use nf_core::tags::TagChange;

use crate::keymap::{Category, KeyAction};
use crate::preview::info::InfoPanel;

actions!(
    file,
    [
        /// Inline rename of the focused item.
        Rename,
        /// Batch rename the selection (a single item renames inline).
        BatchRename,
        /// The selection (or focused item) to the pasteboard as files.
        CopyFiles,
        /// Like Copy; the next paste of the same items moves them.
        CutFiles,
        /// Copy (or, after a cut, move) the pasteboard files here.
        PasteFiles,
        /// Always move the pasteboard files here (Finder's "Move Item Here").
        MovePastedFilesHere,
        /// The focused item's absolute path as text.
        CopyPath,
        Duplicate,
        NewFolder,
        NewFile,
        MakeAlias,
        /// Symlinks for the selection (into the other pane when split).
        MakeSymlink,
        /// Zip the focused item.
        Compress,
        MoveToTrash,
        /// Asks, then deletes permanently.
        DeleteImmediately,
        /// Asks, then deletes everything in the Trash (spec 40 F33).
        EmptyTrash,
        /// Undo the last file operation.
        Undo,
        /// Redo the last undone file operation.
        Redo,
        /// The tag picker for the selection (spec 40 F38).
        EditTags,
        RevealInFinder,
        /// The system share picker for the selection.
        Share,
        /// The context menu of the selection, from the keyboard.
        ShowContextMenu,
    ]
);

/// A command from a context menu, with the items it acts on (the
/// right-clicked item, or the whole selection when the item is part of it).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = file, no_json)]
pub struct FileCommand {
    pub command: Command,
    pub targets: Vec<PathBuf>,
    /// Where the menu was opened (window coordinates), for Share.
    pub anchor: Option<(f32, f32)>,
}

/// What a [`FileCommand`] does.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Open,
    OpenWith(PathBuf),
    Copy,
    /// Like Copy; the next paste moves the items (out of the Trash).
    Cut,
    CopyPath,
    /// Paste the pasteboard files into this folder.
    PasteInto(PathBuf),
    Rename,
    Duplicate,
    MakeAlias,
    MakeSymlinks,
    Compress,
    ExtractHere,
    Share,
    BatchRename,
    CopyToOtherPane,
    MoveToOtherPane,
    RevealInFinder,
    /// Add or remove Finder tags.
    Tag(TagChange),
    /// Ask for a name and a colour, then add that tag.
    NewTag,
    /// The tag picker.
    EditTags(TagPlace),
    /// Items that are in the Trash already are deleted, after asking.
    MoveToTrash,
    /// Asks, then deletes permanently.
    DeleteImmediately,
    NewFolder,
    NewFile,
    /// The system Quick Look panel for the targets.
    QuickLook,
    /// The Get Info card of the (single) target.
    GetInfo,
    /// Onto the Drop Stack (spec 43).
    AddToDropStack,
}

/// Where the tag picker opens.
#[derive(Clone, Debug, PartialEq)]
pub enum TagPlace {
    /// At this item's Tags cell in the listing.
    Item(PathBuf),
    /// At the Tags row of this Information section.
    Information(WeakEntity<InfoPanel>),
}

/// Files dropped onto a folder (from NotFinder or another app).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = file, no_json)]
pub struct DropFiles {
    pub paths: Vec<PathBuf>,
    pub dest: PathBuf,
    /// ⌥ was held: always copy.
    pub force_copy: bool,
    /// ⌘ was held: always move.
    pub force_move: bool,
}

/// Files dropped onto the Trash (its sidebar row or its listing).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = file, no_json)]
pub struct TrashFiles {
    pub paths: Vec<PathBuf>,
}

pub fn key_actions() -> Vec<KeyAction> {
    let clip = Category::SelectionAndClipboard;
    let c = Category::FileOperations;
    vec![
        KeyAction::new::<CopyFiles>("clip.copy_files", "Copy files", clip).mac(&["cmd-c"]),
        KeyAction::new::<CutFiles>("clip.cut_files", "Cut files (paste moves them)", clip)
            .mac(&["cmd-x"]),
        KeyAction::new::<PasteFiles>("clip.paste", "Paste files", clip).mac(&["cmd-v"]),
        KeyAction::new::<MovePastedFilesHere>("clip.paste_move", "Move pasted files here", clip)
            .mac(&["alt-cmd-v"]),
        KeyAction::new::<CopyPath>("clip.copy_path", "Copy path", clip),
        KeyAction::new::<NewFile>("file.new_file", "New file", c),
        KeyAction::new::<NewFolder>("file.new_folder", "New folder", c).mac(&["cmd-shift-n"]),
        KeyAction::new::<Rename>("file.rename", "Rename", c).mac(&["f2"]),
        KeyAction::new::<BatchRename>("file.batch_rename", "Rename selected items…", c)
            .mac(&["cmd-shift-r"]),
        KeyAction::new::<Duplicate>("file.duplicate", "Duplicate", c).mac(&["cmd-d"]),
        KeyAction::new::<MakeAlias>("file.alias", "Make alias", c),
        KeyAction::new::<MakeSymlink>(
            "file.symlink",
            "Make symlink (in the other pane when split)",
            c,
        ),
        KeyAction::new::<Compress>("file.compress", "Compress", c),
        KeyAction::new::<EditTags>("file.edit_tags", "Edit tags", c).mac(&["ctrl-t"]),
        KeyAction::new::<MoveToTrash>("file.trash", "Move to Trash", c)
            .mac(&["cmd-backspace"])
            .hint("Also ⌦ (forward delete, fn⌫)"),
        KeyAction::new::<DeleteImmediately>("file.delete_now", "Delete immediately…", c)
            .mac(&["alt-cmd-backspace"]),
        KeyAction::new::<EmptyTrash>("file.empty_trash", "Empty Trash…", c)
            .mac(&["cmd-shift-backspace"]),
        KeyAction::new::<Undo>("file.undo", "Undo last file operation", c).mac(&["cmd-z"]),
        KeyAction::new::<Redo>("file.redo", "Redo", c).mac(&["cmd-shift-z"]),
        KeyAction::new::<RevealInFinder>("file.reveal", "Reveal in Finder", c),
        KeyAction::new::<Share>("file.share", "Share…", c).mac(&["cmd-shift-s"]),
        KeyAction::new::<ShowContextMenu>("file.context_menu", "Show the context menu", c)
            .mac(&["shift-f10"]),
    ]
}
