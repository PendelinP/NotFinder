//! Compare Folders (spec 44).

use std::path::PathBuf;

use gpui::{actions, Action, Pixels, Point};

use crate::keymap::{Category, KeyAction};

actions!(
    compare,
    [
        /// Compare the folders of the two panes, or stop comparing.
        CompareFolders,
        /// The master becomes the copy, and the copy the master.
        SwapSides,
        /// Hide or show what is the same on both sides.
        ToggleOnlyDifferences,
        /// List the items in the folders that are on both sides, or the
        /// folders themselves.
        ToggleSubfolders,
        /// Compare files by their contents, or by date and size.
        ToggleContents,
        /// Select the master's files that bring the copy up to date.
        SelectToCopy,
        /// Copy what is selected in the master to the copy.
        CopyAcross,
    ]
);

/// Compare two folders selected in one list: open them side by side in new
/// tabs, `master` on the left.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = compare, no_json)]
pub struct CompareTwoFolders {
    pub master: PathBuf,
    pub copy: PathBuf,
}

/// What decides whether two files are the same: a choice in the menu of
/// "Compare by".
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = compare, no_json)]
pub struct CompareBy {
    pub contents: bool,
}

/// Show the menu of "Compare by" at `position`.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = compare, no_json)]
pub struct ShowCompareByMenu {
    pub position: Point<Pixels>,
}

pub fn key_actions() -> Vec<KeyAction> {
    use Category::View as C;
    vec![
        KeyAction::new::<CompareFolders>("compare.folders", "Compare folders", C),
        KeyAction::new::<SwapSides>("compare.swap", "Compare folders: swap sides", C),
        KeyAction::new::<ToggleOnlyDifferences>(
            "compare.only_differences",
            "Compare folders: only differences",
            C,
        ),
        KeyAction::new::<ToggleSubfolders>("compare.subfolders", "Compare folders: subfolders", C),
        KeyAction::new::<ToggleContents>("compare.contents", "Compare folders: by contents", C),
        KeyAction::new::<SelectToCopy>("compare.select", "Compare folders: select to copy", C),
        KeyAction::new::<CopyAcross>("compare.copy", "Compare folders: copy what is selected", C),
    ]
}
