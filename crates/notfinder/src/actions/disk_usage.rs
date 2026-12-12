//! Disk usage (spec 40 F28). `ShowDiskUsage` comes from the folder and
//! volume menus and is handled by the workspace (`workspace/actions.rs`);
//! the others come from the disk usage view's item menu and are handled by
//! the view (`disk_usage/view.rs`). "Go to Disk Usage" is a navigation
//! command (`actions/navigation.rs`). None has a default shortcut.

use std::path::PathBuf;

use gpui::Action;

/// Show the disk usage of this folder or volume in the active tab.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = disk_usage, no_json)]
pub struct ShowDiskUsage {
    pub path: PathBuf,
}

/// Zoom the disk usage view into this folder of its scan.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = disk_usage, no_json)]
pub struct ZoomInto {
    pub path: PathBuf,
}

/// Show this folder's disk usage in a new tab.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = disk_usage, no_json)]
pub struct OpenUsageInNewTab {
    pub path: PathBuf,
}

/// List the enclosing folder in the tab, with the item selected.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = disk_usage, no_json)]
pub struct ShowInEnclosingFolder {
    pub path: PathBuf,
}
