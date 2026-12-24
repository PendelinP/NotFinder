//! General › Explorer (docs/specs/34-settings.md §4.1).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerPrefs {
    /// A single click only selects a folder; double-click opens it.
    pub double_click_opens_folders: bool,
    /// Return opens the focused item instead of renaming it.
    pub return_opens_items: bool,
    /// Show the ".." row at the top of List view.
    pub show_parent_row: bool,
    /// Show Settings as a tab instead of a separate window.
    pub open_settings_in_tab: bool,
    /// Show the always-visible "Filter" pill.
    pub filter_button: bool,
    /// Ask before Move to Trash (00-decisions #3).
    pub confirm_trash: bool,
    /// Play Finder's sounds after file operations (spec 20 "Sounds").
    pub sounds: bool,
}

impl Default for ExplorerPrefs {
    fn default() -> Self {
        ExplorerPrefs {
            double_click_opens_folders: false,
            return_opens_items: false,
            show_parent_row: true,
            open_settings_in_tab: false,
            filter_button: true,
            confirm_trash: false,
            sounds: true,
        }
    }
}
