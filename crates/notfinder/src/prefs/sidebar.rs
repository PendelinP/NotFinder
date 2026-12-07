//! Sidebar preferences (docs/specs/13-sidebar.md, 34-settings.md §4.4).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarPrefs {
    /// Collapsed to the 52 px icon rail.
    pub rail: bool,
    /// Ids of sections whose items are folded away.
    pub collapsed_sections: Vec<String>,
    /// How many recent folders the Recents section shows (0–12).
    pub recent_folders: u32,
}

impl Default for SidebarPrefs {
    fn default() -> Self {
        SidebarPrefs {
            rail: false,
            collapsed_sections: Vec::new(),
            recent_folders: 3,
        }
    }
}

impl SidebarPrefs {
    pub fn clamp(&mut self) {
        self.recent_folders = self.recent_folders.min(12);
    }

    pub fn is_collapsed(&self, section: &str) -> bool {
        self.collapsed_sections.iter().any(|s| s == section)
    }

    pub fn toggle_collapsed(&mut self, section: &str) {
        if let Some(i) = self.collapsed_sections.iter().position(|s| s == section) {
            self.collapsed_sections.remove(i);
        } else {
            self.collapsed_sections.push(section.to_string());
        }
    }
}
