//! The theme model: a name, an appearance and a set of named color roles.
//!
//! Add a new role by adding a field to [`ThemeColors`] (with a value in every
//! preset; `#[serde(default)]` keeps old theme files loading) and a matching
//! field in the app's `theme.rs` bridge.

use serde::{Deserialize, Serialize};

use crate::color::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub appearance: Appearance,
    pub colors: ThemeColors,
}

impl Default for Theme {
    fn default() -> Self {
        crate::presets::notfinder_dark::theme()
    }
}

impl Theme {
    pub fn is_dark(&self) -> bool {
        self.appearance == Appearance::Dark
    }
}

/// Every color the UI uses, by role. Views never hard-code colors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeColors {
    // Window and surfaces
    /// Main content background (the listing).
    pub background: Rgba,
    /// Raised surfaces: dialogs, popovers, menus, the palette.
    pub surface: Rgba,
    /// Hover state of buttons and other controls.
    pub surface_hover: Rgba,
    /// Dividers between areas.
    pub border: Rgba,
    /// Outlines of controls such as text fields.
    pub border_strong: Rgba,
    pub focus_ring: Rgba,
    /// Dimmed backdrop behind modal overlays.
    pub overlay_backdrop: Rgba,
    pub shadow: Rgba,

    // Text
    pub text: Rgba,
    pub text_muted: Rgba,
    /// Placeholders and disabled items.
    pub text_faint: Rgba,
    pub accent: Rgba,
    /// Text drawn on an `accent` background.
    pub text_on_accent: Rgba,

    // Title strip / toolbar
    pub toolbar: Rgba,
    pub toolbar_text: Rgba,

    // Sidebar
    pub sidebar: Rgba,
    pub sidebar_text: Rgba,
    pub sidebar_heading: Rgba,
    pub sidebar_hover: Rgba,
    pub sidebar_selected: Rgba,
    pub sidebar_selected_text: Option<Rgba>,

    // Tabs
    pub tab_bar: Rgba,
    pub tab_active: Rgba,
    pub tab_inactive: Rgba,
    pub tab_hover: Rgba,
    pub tab_text: Rgba,
    pub tab_text_active: Rgba,
    pub tab_border: Rgba,

    // Listing
    /// Column header background.
    pub header: Rgba,
    pub header_text: Rgba,
    /// Zebra stripe for every other row; `None` for no stripes.
    pub row_alt: Option<Rgba>,
    pub row_hover: Rgba,
    /// Selected rows while the listing has focus.
    pub row_selected: Rgba,
    /// Selected rows while the listing doesn't have focus.
    pub row_selected_inactive: Rgba,
    /// Text on selected rows; `None` keeps the normal text color.
    pub row_selected_text: Option<Rgba>,

    // Status bar
    pub status_bar: Rgba,
    pub status_text: Rgba,

    // Semantic
    pub error: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    pub info: Rgba,

    // Scrollbars
    pub scrollbar_thumb: Rgba,
    pub scrollbar_thumb_hover: Rgba,
}

impl Default for ThemeColors {
    fn default() -> Self {
        crate::presets::notfinder_dark::theme().colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let json = r##"{ "name": "Mine", "appearance": "light", "colors": { "accent": "#ff0000" } }"##;
        let theme: Theme = serde_json::from_str(json).unwrap();
        assert_eq!(theme.name, "Mine");
        assert_eq!(theme.appearance, Appearance::Light);
        assert_eq!(theme.colors.accent, Rgba::hex(0xff0000));
        assert_eq!(theme.colors.text, ThemeColors::default().text);
    }

    #[test]
    fn roundtrip() {
        let theme = Theme::default();
        let json = serde_json::to_string_pretty(&theme).unwrap();
        let back: Theme = serde_json::from_str(&json).unwrap();
        assert_eq!(back, theme);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json = r##"{ "name": "X", "future_field": 1, "colors": { "new_role": "#000000" } }"##;
        let theme: Theme = serde_json::from_str(json).unwrap();
        assert_eq!(theme.name, "X");
    }
}
