//! The colour the user picked for the sidebar (docs/specs/33-themes.md §3).
//!
//! It lies on top of the theme, like the colours of the list rows
//! ([`crate::list_rows`]): until the user picks one, the theme's own colour
//! shows. It is kept for light and dark themes separately, so switching
//! between the two ("Match macOS appearance") never puts a white sidebar
//! behind light text, and it is still there after switching back.
//!
//! The tabs, the path bar and the inspector share the sidebar's colour unless
//! the user wants it for the sidebar alone.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::color::Rgba;
use crate::theme::Theme;

/// The picked colours; `None` follows the theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarColor {
    pub light: Option<Rgba>,
    pub dark: Option<Rgba>,
    /// Everything else that is usually in the sidebar's colour keeps the
    /// theme's (#107).
    pub only_sidebar: bool,
}

impl SidebarColor {
    /// The colour picked for themes as light or dark as `theme`.
    pub fn picked(&self, theme: &Theme) -> Option<Rgba> {
        if theme.is_dark() {
            self.dark
        } else {
            self.light
        }
    }

    pub fn picked_mut(&mut self, theme: &Theme) -> &mut Option<Rgba> {
        if theme.is_dark() {
            &mut self.dark
        } else {
            &mut self.light
        }
    }

    /// The colour the sidebar has with `theme`.
    pub fn shown(&self, theme: &Theme) -> Rgba {
        self.picked(theme).unwrap_or(theme.palette.sidebar)
    }

    /// Read stored colours. An unreadable one follows the theme, and without
    /// a readable `only_sidebar` a colour is for all areas, as it was before
    /// there was a choice.
    pub fn from_value(value: Option<&Value>) -> Self {
        let color = |kind: &str| {
            value?
                .get(kind)?
                .as_str()
                .and_then(|s| Rgba::parse(s).ok())
                .map(Rgba::opaque)
        };
        SidebarColor {
            light: color("light"),
            dark: color("dark"),
            only_sidebar: value
                .and_then(|v| v.get("only_sidebar"))
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;
    use serde_json::json;

    fn preset(name: &str) -> Theme {
        presets::by_name(name).unwrap()
    }

    #[test]
    fn the_theme_shows_until_a_colour_is_picked() {
        for theme in presets::builtin() {
            let shown = SidebarColor::default().shown(&theme);
            assert_eq!(shown, theme.palette.sidebar, "{}", theme.name);
        }
    }

    #[test]
    fn a_picked_colour_belongs_to_light_or_dark_themes() {
        let white = Rgba::hex(0xffffff);
        let mut color = SidebarColor::default();
        *color.picked_mut(&preset("GitHub Light")) = Some(white);

        // Another light theme keeps it, a dark one never gets it.
        assert_eq!(color.shown(&preset("Mint")), white);
        let nord = preset("Nord");
        assert_eq!(color.picked(&nord), None);
        assert_eq!(color.shown(&nord), nord.palette.sidebar);
    }

    #[test]
    fn stored_colours_load_one_by_one() {
        let color = SidebarColor {
            light: Some(Rgba::hex(0xffffff)),
            dark: None,
            only_sidebar: true,
        };
        let stored = serde_json::to_value(color).unwrap();
        assert_eq!(SidebarColor::from_value(Some(&stored)), color);

        assert_eq!(SidebarColor::from_value(None), SidebarColor::default());
        let broken = json!({ "light": 7, "dark": "#112233" });
        let loaded = SidebarColor::from_value(Some(&broken));
        assert_eq!(loaded.light, None);
        assert_eq!(loaded.dark, Some(Rgba::hex(0x112233)));
    }

    /// Nothing changes for a colour picked before there was a choice.
    #[test]
    fn a_colour_is_for_all_areas_unless_stored_otherwise() {
        for stored in [
            json!({ "light": "#ffffff", "dark": null }),
            json!({ "light": "#ffffff", "only_sidebar": "yes" }),
            json!({ "light": "#ffffff", "only_sidebar": false }),
        ] {
            let loaded = SidebarColor::from_value(Some(&stored));
            assert_eq!(loaded.light, Some(Rgba::hex(0xffffff)), "{stored}");
            assert!(!loaded.only_sidebar, "{stored}");
        }
    }
}
