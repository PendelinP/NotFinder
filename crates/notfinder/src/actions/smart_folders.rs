//! Finder's Smart Folders (spec 40 F43): what the menus and buttons for one
//! do. Handlers: `smart_folders.rs`. None has a default shortcut.

use std::path::PathBuf;

use gpui::Action;

#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = smart_folder, no_json)]
pub struct OpenSmartFolderInNewTab {
    pub path: PathBuf,
}

/// Open it in Finder, the only place where its search can be changed.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = smart_folder, no_json)]
pub struct EditSmartFolder {
    pub path: PathBuf,
}

/// Show its file in Finder.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = smart_folder, no_json)]
pub struct RevealSmartFolder {
    pub path: PathBuf,
}

/// A new Find Files tab for `folder`, where Spotlight can't look.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = smart_folder, no_json)]
pub struct FindFilesIn {
    pub folder: PathBuf,
}
