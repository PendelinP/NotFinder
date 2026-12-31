//! Sidebar preferences (docs/specs/13-sidebar.md, 34-settings.md §4.4,
//! 40-extended-features.md F01, F02, F25, F37, F40, F43).

use serde::{Deserialize, Deserializer, Serialize};

const DEFAULT_WIDTH: f32 = SidebarPrefs::DEFAULT_WIDTH;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarPrefs {
    /// Collapsed to the 52 px icon rail.
    pub rail: bool,
    /// Ids of sections whose items are folded away (`group:<name>` for
    /// groups).
    pub collapsed_sections: Vec<String>,
    /// How many recent folders the Recent Folders section shows (0–12).
    pub recent_folders: u32,
    /// Expanded width in points (F02). Shown narrower when the window is
    /// small; see `sidebar::width`.
    #[serde(deserialize_with = "lenient_width")]
    pub width: f32,
    /// "Sidebar groups": named collections of files and folders.
    pub groups_enabled: bool,
    /// "Waterfall folder tree" at the bottom of the sidebar.
    pub waterfall_tree: bool,
    /// "Explorer folder tree" (F01): disclosure triangles and This Mac.
    pub explorer_tree: bool,
    /// Default Favorites the user removed (F25), by stable id
    /// (`sidebar::favorites::DEFAULT_FAVORITES`).
    pub hidden_favorites: Vec<String>,
    /// The order the user dragged Favorites into (F37), top to bottom, by
    /// the same ids. Empty for the default order; unknown ids are ignored.
    pub favorite_order: Vec<String>,
    /// The order the user dragged the sections into (F40), top to bottom,
    /// by id (`sidebar::sections::SECTIONS`). Empty for the default order;
    /// unknown ids are ignored.
    pub section_order: Vec<String>,
    /// Every Smart Folder is shown, not only the first ones (F43).
    pub all_smart_folders: bool,
    /// "Show computers on the network" (F34): the Network section.
    pub network: bool,
    /// The user clicked Find Computers… once (F34): look for computers at
    /// every launch from then on.
    pub find_computers: bool,
}

impl Default for SidebarPrefs {
    fn default() -> Self {
        SidebarPrefs {
            rail: false,
            collapsed_sections: Vec::new(),
            recent_folders: 3,
            width: DEFAULT_WIDTH,
            groups_enabled: false,
            waterfall_tree: false,
            explorer_tree: false,
            hidden_favorites: Vec::new(),
            favorite_order: Vec::new(),
            section_order: Vec::new(),
            all_smart_folders: false,
            network: true,
            find_computers: false,
        }
    }
}

/// Any JSON value: a number becomes the width, anything else the default,
/// so a broken width never throws away the rest of `prefs.json`.
fn lenient_width<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_f64().map(|w| w as f32).unwrap_or(DEFAULT_WIDTH))
}

fn sanitize_width(width: f32) -> f32 {
    SidebarPrefs::sanitize_width(width)
}

impl SidebarPrefs {
    /// Default expanded width (spec 40 F02).
    pub const DEFAULT_WIDTH: f32 = 220.0;
    pub const MIN_WIDTH: f32 = 160.0;
    pub const MAX_WIDTH: f32 = 480.0;

    /// Bring a stored width into 160–480 px; not-a-number and infinite
    /// values give the default (F02 "Settings/persistence").
    pub fn sanitize_width(width: f32) -> f32 {
        if width.is_finite() {
            width.clamp(Self::MIN_WIDTH, Self::MAX_WIDTH)
        } else {
            Self::DEFAULT_WIDTH
        }
    }

    pub fn clamp(&mut self) {
        self.recent_folders = self.recent_folders.min(12);
        self.width = sanitize_width(self.width);
        self.hidden_favorites.sort();
        self.hidden_favorites.dedup();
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

    pub fn is_favorite_hidden(&self, id: &str) -> bool {
        self.hidden_favorites.iter().any(|h| h == id)
    }

    /// Hide or show a default Favorite (F25). Hiding twice keeps one entry.
    pub fn set_favorite_hidden(&mut self, id: &str, hidden: bool) {
        self.hidden_favorites.retain(|h| h != id);
        if hidden {
            self.hidden_favorites.push(id.to_string());
            self.hidden_favorites.sort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_WIDTH: f32 = SidebarPrefs::MIN_WIDTH;
    const MAX_WIDTH: f32 = SidebarPrefs::MAX_WIDTH;

    #[test]
    fn widths_are_sanitized() {
        assert_eq!(sanitize_width(300.0), 300.0);
        assert_eq!(sanitize_width(-5.0), MIN_WIDTH);
        assert_eq!(sanitize_width(1e9), MAX_WIDTH);
        assert_eq!(sanitize_width(f32::NAN), DEFAULT_WIDTH);
        assert_eq!(sanitize_width(f32::INFINITY), DEFAULT_WIDTH);
    }

    #[test]
    fn broken_width_keeps_the_other_fields() {
        let json = r#"{ "width": "wide", "rail": true, "recent_folders": 40 }"#;
        let mut p: SidebarPrefs = serde_json::from_str(json).unwrap();
        p.clamp();
        assert_eq!(p.width, DEFAULT_WIDTH);
        assert!(p.rail);
        assert_eq!(p.recent_folders, 12);
        let p: SidebarPrefs = serde_json::from_str(r#"{ "width": null }"#).unwrap();
        assert_eq!(p.width, DEFAULT_WIDTH);
        let p: SidebarPrefs = serde_json::from_str(r#"{ "width": 400 }"#).unwrap();
        assert_eq!(p.width, 400.0);
    }

    #[test]
    fn width_round_trip() {
        let p = SidebarPrefs {
            width: 333.0,
            ..SidebarPrefs::default()
        };
        let back: SidebarPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.width, 333.0);
    }

    #[test]
    fn orders_round_trip() {
        let p = SidebarPrefs {
            favorite_order: vec!["trash".into(), "home".into()],
            section_order: vec!["bookmarks".into(), "favorites".into()],
            ..SidebarPrefs::default()
        };
        let mut back: SidebarPrefs =
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        // The orders survive the tidying done after loading.
        back.clamp();
        assert_eq!(back.favorite_order, p.favorite_order);
        assert_eq!(back.section_order, p.section_order);
        // Older files have none.
        let old: SidebarPrefs = serde_json::from_str(r#"{ "width": 300 }"#).unwrap();
        assert!(old.favorite_order.is_empty() && old.section_order.is_empty());
    }

    #[test]
    fn hiding_favorites() {
        let mut p = SidebarPrefs::default();
        p.set_favorite_hidden("music", true);
        p.set_favorite_hidden("movies", true);
        p.set_favorite_hidden("music", true);
        assert_eq!(p.hidden_favorites, vec!["movies", "music"]);
        assert!(p.is_favorite_hidden("music"));
        p.set_favorite_hidden("music", false);
        assert_eq!(p.hidden_favorites, vec!["movies"]);
        assert!(!p.is_favorite_hidden("music"));
    }

    #[test]
    fn defaults() {
        let p = SidebarPrefs::default();
        assert_eq!(p.width, DEFAULT_WIDTH);
        assert_eq!(p.recent_folders, 3);
        assert!(!p.groups_enabled && !p.waterfall_tree && !p.explorer_tree);
        assert!(p.hidden_favorites.is_empty());
    }
}
