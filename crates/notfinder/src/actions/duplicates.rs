//! Find Duplicates (spec 40 F29). `FindDuplicates` comes from the folder
//! and volume menus and is handled by the workspace (`workspace/actions.rs`);
//! the others come from the duplicates view's menus and are handled by the
//! view (`duplicates/view.rs`). "Find Duplicates" in the home folder is a
//! navigation command (`actions/navigation.rs`). None has a default
//! shortcut.

use std::path::PathBuf;

use gpui::Action;
use nf_core::duplicates::Keep;

/// Show the duplicates below this folder or volume in the active tab.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = duplicates, no_json)]
pub struct FindDuplicates {
    pub path: PathBuf,
}

/// Keep one copy of each set and select the others.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = duplicates, no_json)]
pub struct SelectDuplicates {
    pub keep: Keep,
}

/// Select the other copies of this file's set, and nothing else.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = duplicates, no_json)]
pub struct KeepThisOne {
    pub path: PathBuf,
}

/// List the copy's folder in the tab, with the copy selected.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = duplicates, no_json)]
pub struct ShowCopyInFolder {
    pub path: PathBuf,
}
