//! Cloud actions (spec 23): offered in the listing's item menu for a single
//! cloud item (`cloud::menu_entries`). Handlers: `cloud/mod.rs`.

use std::path::PathBuf;

use gpui::Action;

/// Download Now (a file) / Download Contents (a folder): fetch the
/// online-only files.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = cloud, no_json)]
pub struct DownloadNow {
    pub path: PathBuf,
}

/// Free Up Space (a file) / Free Up Space in Folder: evict the local
/// copies of iCloud Drive items.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = cloud, no_json)]
pub struct FreeUpSpace {
    pub path: PathBuf,
}
