//! Named UI roles derived from a [`crate::Palette`]. Views use these names; adding
//! a role means adding a field here and its derivation in one place.

use crate::color::Rgba;
use crate::theme::{Appearance, Theme};

/// Fixed, non-theme colors (docs/specs/33-themes.md §1).
pub mod fixed {
    use crate::color::Rgba;
    pub const ON_ACCENT: Rgba = Rgba::hex(0xffffff);
    pub const ERROR: Rgba = Rgba::hex(0xef4444);
    pub const DESTRUCTIVE_HOVER: Rgba = Rgba::hex(0xd9544f);
    pub const PALETTE_BACKDROP: Rgba = Rgba::hexa(0x00000033);
    pub const MODAL_BACKDROP: Rgba = Rgba::hexa(0x00000066);
    pub const SHADOW: Rgba = Rgba::hexa(0x00000059);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    pub appearance: Appearance,

    // Window
    pub background: Rgba,
    pub title_strip: Rgba,
    pub surface: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub shadow: Rgba,
    pub modal_backdrop: Rgba,
    pub palette_backdrop: Rgba,

    // Text
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_dim: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub error: Rgba,
    pub destructive_hover: Rgba,
    /// Drop targets and similar accent tints (~16 %).
    pub accent_tint: Rgba,
    /// Text selection highlight (~40 % accent).
    pub text_selection: Rgba,

    // Sidebar
    pub sidebar: Rgba,
    pub sidebar_text: Rgba,
    pub sidebar_heading: Rgba,
    pub sidebar_hover: Rgba,
    pub sidebar_current: Rgba,
    pub sidebar_current_text: Rgba,

    // Tabs
    pub tab_bar: Rgba,
    pub tab_active: Rgba,
    pub tab_text: Rgba,
    pub tab_text_active: Rgba,
    pub tab_hover: Rgba,

    // Listing
    pub header_text: Rgba,
    pub header_text_active: Rgba,
    pub row_hover: Rgba,
    /// Selected items in the list, icon, column and gallery views (F15/F16).
    pub row_selected: Rgba,
    /// Text on selected rows; `None` keeps the normal colors.
    pub row_selected_text: Option<Rgba>,
    /// Folder names: the normal text colour, like files (F06).
    pub folder_name: Rgba,
    pub file_name: Rgba,

    // Status bar
    pub status_bar: Rgba,
    pub status_text: Rgba,

    // Scrollbars
    pub scrollbar_thumb: Rgba,
    pub scrollbar_thumb_hover: Rgba,
    pub scrollbar_thumb_active: Rgba,
}

impl ThemeColors {
    pub fn derive(theme: &Theme) -> Self {
        let p = &theme.palette;
        ThemeColors {
            appearance: theme.appearance(),
            background: p.background,
            title_strip: p.background,
            surface: p.surface,
            hover: p.hover,
            pressed: p.selected,
            border: p.border,
            border_strong: p.strong_border,
            shadow: fixed::SHADOW,
            modal_backdrop: fixed::MODAL_BACKDROP,
            palette_backdrop: fixed::PALETTE_BACKDROP,

            text: p.text,
            text_muted: p.muted_text,
            text_dim: p.dim_text,
            accent: p.accent,
            on_accent: fixed::ON_ACCENT,
            error: fixed::ERROR,
            destructive_hover: fixed::DESTRUCTIVE_HOVER,
            accent_tint: p.accent.alpha(0.16),
            text_selection: p.accent.alpha(0.4),

            sidebar: p.sidebar,
            sidebar_text: p.muted_text,
            sidebar_heading: p.muted_text,
            sidebar_hover: p.hover,
            sidebar_current: p.surface,
            sidebar_current_text: p.text,

            tab_bar: p.sidebar,
            tab_active: p.surface,
            tab_text: p.muted_text,
            tab_text_active: p.text,
            tab_hover: p.hover,

            header_text: p.muted_text,
            header_text_active: p.text,
            row_hover: p.hover,
            row_selected: theme.effective_row_selected(),
            row_selected_text: theme.row_selected_text,
            folder_name: p.text,
            file_name: p.text,

            status_bar: p.background,
            status_text: p.muted_text,

            scrollbar_thumb: p.text.alpha(0.2),
            scrollbar_thumb_hover: p.text.alpha(0.33),
            scrollbar_thumb_active: p.text.alpha(0.4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn derived_roles_follow_the_palette() {
        let theme = presets::by_name(presets::DEFAULT).unwrap();
        let c = theme.colors();
        assert_eq!(c.folder_name, c.file_name);
        assert_eq!(c.tab_bar, theme.palette.sidebar);
        assert_eq!(c.row_selected, theme.palette.selected);
        assert_eq!(c.row_selected_text, None);
        assert_eq!(c.scrollbar_thumb.a, 51);
        assert_eq!(c.error, Rgba::hex(0xef4444));
    }

    /// The lowest contrast of the sidebar's headings and names and of List
    /// view's column titles, each on its own background (#108).
    fn heading_contrast(c: &ThemeColors) -> f64 {
        [
            c.sidebar_heading.contrast(c.sidebar),
            c.sidebar_text.contrast(c.sidebar),
            c.header_text.contrast(c.background),
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn headings_are_readable_in_the_default_themes() {
        for name in [presets::DEFAULT_LIGHT, presets::DEFAULT_DARK] {
            let contrast = heading_contrast(&presets::by_name(name).unwrap().colors());
            assert!(contrast >= 4.5, "{name}: {contrast:.3}");
        }
    }

    /// These palettes' own muted text stays below 4.5. Every other theme,
    /// and every new one, has to reach it.
    #[test]
    fn only_known_themes_have_faint_headings() {
        let faint: Vec<String> = presets::builtin()
            .into_iter()
            .filter(|theme| heading_contrast(&theme.colors()) < 4.5)
            .map(|theme| theme.name)
            .collect();
        let known = [
            "Catppuccin Latte",
            "One Dark",
            "Solarized Dark",
            "Everforest",
            "Finder Light",
            "Solarized Light",
            "Rosé Pine Dawn",
            "Mint",
            "Sky",
            "Lavender",
        ];
        assert_eq!(faint, known);
    }

    #[test]
    fn finder_presets_select_in_blue_with_white_text() {
        for name in ["Finder Light", "Finder Dark"] {
            let c = presets::by_name(name).unwrap().colors();
            assert_eq!(c.row_selected_text, Some(Rgba::hex(0xffffff)), "{name}");
            assert_ne!(c.row_selected, c.row_hover, "{name}");
            // Unselected rows keep the normal colours.
            assert_eq!(c.file_name, c.text, "{name}");
            assert_eq!(c.folder_name, c.text, "{name}");
        }
    }

    #[test]
    fn generated_presets_select_in_explorer_blue() {
        let light = presets::by_name("Mint").unwrap().colors();
        assert_eq!(light.row_selected, Rgba::hex(0xcce8ff));
        assert_eq!(light.row_selected_text, None);
        let dark = presets::by_name("Dracula").unwrap().colors();
        assert_eq!(dark.row_selected, Rgba::hex(0x264f78));
        assert_eq!(dark.row_selected_text, None);
    }
}
