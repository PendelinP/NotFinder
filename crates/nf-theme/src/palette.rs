//! The 11 core colors a theme is made of (docs/specs/33-themes.md §1).
//!
//! Every themed pixel comes from one of these, sometimes with alpha applied
//! where it is used. Derived UI roles live in [`crate::roles`].

use serde::{Deserialize, Serialize};

use crate::color::Rgba;

/// All fields are required when loading: an incomplete palette is rejected
/// so the caller can fall back to the default theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Palette {
    /// Main window, title strip, file list, status bar.
    pub background: Rgba,
    /// Sidebar, Settings rail, inspector, tab strip.
    pub sidebar: Rgba,
    /// Elevated surfaces: menus, palette, dialogs, active tab chip.
    pub surface: Rgba,
    /// Hovered rows, buttons and menu items.
    pub hover: Rgba,
    /// Selected rows, pressed buttons.
    pub selected: Rgba,
    /// Hairlines.
    pub border: Rgba,
    /// Heavier dividers and outlines of menus and dialogs.
    pub strong_border: Rgba,
    /// Primary text.
    pub text: Rgba,
    /// Secondary text (Kind/Date/Size, status summary).
    pub muted_text: Rgba,
    /// Tertiary text (section headers, placeholders).
    pub dim_text: Rgba,
    /// Folder names, focus borders, banners, toggles.
    pub accent: Rgba,
}

impl Palette {
    /// Roles in the order the Settings page lists them, with labels.
    pub fn roles(&self) -> [(&'static str, Rgba); 11] {
        [
            ("Background", self.background),
            ("Sidebar", self.sidebar),
            ("Surface", self.surface),
            ("Hover", self.hover),
            ("Selected", self.selected),
            ("Border", self.border),
            ("Strong border", self.strong_border),
            ("Text", self.text),
            ("Muted text", self.muted_text),
            ("Dim text", self.dim_text),
            ("Accent", self.accent),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_palette_is_rejected() {
        let json = r##"{ "background": "#000000" }"##;
        assert!(serde_json::from_str::<Palette>(json).is_err());
    }
}
