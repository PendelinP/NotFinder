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

    // The inspector and the other areas that look like the sidebar without
    // being it. They and the tabs can keep the theme's colour when the
    // sidebar has a picked one (spec 33 §3).
    pub panel: Rgba,
    pub panel_hover: Rgba,
    pub panel_current: Rgba,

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

            panel: p.sidebar,
            panel_hover: p.hover,
            panel_current: p.surface,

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

    /// Paint the sidebar in `color` (spec 33 §3). Highlights that would
    /// vanish on it get a shade of their own; all other roles stay the
    /// theme's.
    pub fn set_sidebar(&mut self, color: Rgba) {
        self.sidebar = color;
        for highlight in [&mut self.sidebar_hover, &mut self.sidebar_current] {
            *highlight = highlight.highlight_on(color, self.text);
        }
    }

    /// The same for everything else that has the sidebar's colour in a
    /// theme: the tabs, the path bar, the inspector and the other panels.
    pub fn set_panels(&mut self, color: Rgba) {
        self.panel = color;
        self.tab_bar = color;
        for highlight in [
            &mut self.panel_hover,
            &mut self.panel_current,
            &mut self.tab_hover,
            &mut self.tab_active,
        ] {
            *highlight = highlight.highlight_on(color, self.text);
        }
    }
}

/// The lowest contrast of any of `texts` on any of `grounds`.
#[cfg(test)]
pub(crate) fn lowest_contrast(texts: &[Rgba], grounds: &[Rgba]) -> f64 {
    texts
        .iter()
        .flat_map(|text| grounds.iter().map(|ground| text.contrast(*ground)))
        .fold(f64::INFINITY, f64::min)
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
        assert_eq!(c.panel, theme.palette.sidebar);
        assert_eq!(c.row_selected, theme.palette.selected);
        assert_eq!(c.row_selected_text, None);
        assert_eq!(c.scrollbar_thumb.a, 51);
        assert_eq!(c.error, Rgba::hex(0xef4444));
    }

    /// The lowest contrast of the text people read, headings and hints
    /// included, on anything it can stand on (#108).
    fn reading_contrast(c: &ThemeColors) -> f64 {
        let grounds = [c.background, c.sidebar, c.surface, c.hover];
        let texts = [
            c.text,
            c.text_muted,
            c.sidebar_heading,
            c.sidebar_text,
            c.tab_text,
            c.header_text,
            c.status_text,
        ];
        lowest_contrast(&texts, &grounds)
    }

    #[test]
    fn text_is_readable_in_the_default_themes() {
        for name in [presets::DEFAULT_LIGHT, presets::DEFAULT_DARK] {
            let c = presets::by_name(name).unwrap().colors();
            let contrast = reading_contrast(&c);
            assert!(contrast >= 4.5, "{name}: {contrast:.3}");
            // Kind, Date and Size of a selected file.
            let selected = c.text_muted.contrast(c.row_selected);
            assert!(selected >= 4.5, "{name}, selected: {selected:.3}");
        }
    }

    /// These palettes by others keep their colours, and their muted text
    /// stays below 4.5 somewhere. Every other theme, and every new one, has
    /// to reach it.
    #[test]
    fn only_themes_by_others_have_faint_text() {
        let faint: Vec<String> = presets::builtin()
            .into_iter()
            .filter(|theme| reading_contrast(&theme.colors()) < 4.5)
            .map(|theme| theme.name)
            .collect();
        let known = [
            "Catppuccin Frappé",
            "Catppuccin Latte",
            "Nord",
            "Tokyo Night",
            "Gruvbox Dark",
            "One Dark",
            "Solarized Dark",
            "Everforest",
            "Solarized Light",
            "Rosé Pine Dawn",
        ];
        assert_eq!(faint, known);
    }

    /// The folders after the current one in the path bar (spec 14) are dim
    /// to tell them from the way to it.
    #[test]
    fn dim_text_stands_out_from_muted_text() {
        for theme in presets::builtin() {
            let c = theme.colors();
            let step = c.text_muted.contrast(c.text_dim);
            assert!(step >= 1.4, "{}: {step:.3}", theme.name);
        }
    }

    #[test]
    fn a_picked_sidebar_changes_only_the_areas_in_its_colour() {
        let theme = presets::by_name("GitHub Light").unwrap();
        let white = Rgba::hex(0xffffff);
        let mut c = theme.colors();
        c.set_sidebar(white);
        // White is far enough from the highlights to keep them all.
        let only_sidebar = ThemeColors {
            sidebar: white,
            ..theme.colors()
        };
        assert_eq!(c, only_sidebar);

        c.set_panels(white);
        let everywhere = ThemeColors {
            panel: white,
            tab_bar: white,
            ..only_sidebar
        };
        assert_eq!(c, everywhere);
    }

    #[test]
    fn highlights_show_on_every_sidebar_colour_to_pick() {
        for theme in presets::builtin() {
            let p = &theme.palette;
            let own = [p.hover, p.surface, p.background];
            for color in crate::swatches::swatches().into_iter().chain(own) {
                let mut c = theme.colors();
                c.set_sidebar(color);
                c.set_panels(color);
                // A colour as dark as the text hides the text as well.
                if color.distance(c.text) < 80 {
                    continue;
                }
                for highlight in [
                    c.sidebar_hover,
                    c.sidebar_current,
                    c.panel_hover,
                    c.panel_current,
                    c.tab_hover,
                    c.tab_active,
                ] {
                    assert!(
                        highlight.distance(color) >= crate::color::VISIBLE_STEP,
                        "{} on {}: {}",
                        highlight.to_hex(),
                        color.to_hex(),
                        theme.name
                    );
                }
            }
        }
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
