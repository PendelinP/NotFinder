//! Everything on Settings › Customization, as stored in `theme.json`:
//! the theme colours, the picked sidebar colour, the List view's row colours,
//! the menu style, the Dock icon, the icon pack and "Match macOS appearance".
//!
//! The file is one JSON object. The theme's keys (`name`, `palette`,
//! `row_selected`, `row_selected_text`) sit at the top level so older files
//! keep loading; the other parts have their own keys. Each part loads on
//! its own: a broken theme falls back to the default preset without losing
//! the menu style, and so on.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

use crate::app_icon::AppIcon;
use crate::appearance::MatchAppearance;
use crate::list_rows::RowColors;
use crate::menu::MenuStyle;
use crate::roles::ThemeColors;
use crate::sidebar::SidebarColor;
use crate::theme::Theme;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Customization {
    pub theme: Theme,
    /// The sidebar's colour, on top of the theme (spec 33 §3).
    pub sidebar_color: SidebarColor,
    /// The colours of alternate rows in List view (spec 40 F39).
    pub row_colors: RowColors,
    pub menu: MenuStyle,
    pub app_icon: AppIcon,
    /// Folder of images that replace macOS icons; `None` uses macOS icons.
    pub icon_pack: Option<PathBuf>,
    pub match_appearance: MatchAppearance,
}

#[derive(Serialize)]
struct Stored<'a> {
    #[serde(flatten)]
    theme: &'a Theme,
    sidebar_color: &'a SidebarColor,
    row_colors: &'a RowColors,
    menu: &'a MenuStyle,
    app_icon: &'a AppIcon,
    icon_pack: &'a Option<PathBuf>,
    match_appearance: &'a MatchAppearance,
}

impl Customization {
    /// Replace the theme; a menu that follows the theme follows it.
    pub fn set_theme(&mut self, theme: Theme) {
        self.menu.follow(&theme);
        self.theme = theme;
    }

    /// The named UI roles: the theme's, with the picked sidebar colour.
    pub fn colors(&self) -> ThemeColors {
        let mut colors = self.theme.colors();
        if let Some(color) = self.sidebar_color.picked(&self.theme) {
            colors.set_sidebar(color);
            if !self.sidebar_color.only_sidebar {
                colors.set_panels(color);
            }
        }
        colors
    }

    /// "Reset Customization to Default" (spec 33 §8).
    pub fn reset(&mut self) {
        *self = Customization::default();
    }

    /// Parse `theme.json`. Returns the customisation and, if some part was
    /// unreadable and fell back to its default, a description for the log.
    pub fn from_json(text: &str) -> (Self, Option<String>) {
        let value: Value = match serde_json::from_str(text) {
            Ok(value) => value,
            Err(e) => return (Customization::default(), Some(format!("not JSON: {e}"))),
        };
        let mut problem = None;
        let theme = match serde_json::from_value::<Theme>(value.clone()) {
            Ok(mut theme) => {
                crate::presets::upgrade_text(&mut theme);
                // A file from before F15 that holds an unmodified preset
                // gets that preset's own selected-row colours.
                if value.get("row_selected").is_none() {
                    if let Some(preset) = crate::presets::builtin()
                        .into_iter()
                        .find(|p| p.palette == theme.palette)
                    {
                        theme.row_selected = preset.row_selected;
                        theme.row_selected_text = preset.row_selected_text;
                    }
                }
                theme
            }
            Err(e) => {
                problem = Some(format!("theme colours unreadable ({e}); using the default"));
                Theme::default()
            }
        };
        let menu = MenuStyle::from_value(value.get("menu"), &theme);
        let icon_pack = value
            .get("icon_pack")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let custom = Customization {
            sidebar_color: SidebarColor::from_value(value.get("sidebar_color")),
            row_colors: RowColors::from_value(value.get("row_colors")),
            menu,
            app_icon: AppIcon::from_value(value.get("app_icon")),
            icon_pack,
            match_appearance: MatchAppearance::from_value(value.get("match_appearance")),
            theme,
        };
        (custom, problem)
    }

    pub fn to_json(&self) -> String {
        let stored = Stored {
            theme: &self.theme,
            sidebar_color: &self.sidebar_color,
            row_colors: &self.row_colors,
            menu: &self.menu,
            app_icon: &self.app_icon,
            icon_pack: &self.icon_pack,
            match_appearance: &self.match_appearance,
        };
        serde_json::to_string_pretty(&stored).unwrap_or_else(|_| "{}".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgba;
    use crate::presets;

    #[test]
    fn roundtrip() {
        let mut c = Customization::default();
        c.set_theme(presets::by_name("Finder Light").unwrap());
        c.sidebar_color.light = Some(Rgba::hex(0xffffff));
        c.sidebar_color.only_sidebar = true;
        c.row_colors.light.alternate = Some(Rgba::hex(0xe0f0ff));
        c.menu.set_background(Rgba::hex(0x101010));
        c.menu.step_font_size(2);
        c.app_icon = AppIcon::color(Rgba::hex(0x336699));
        c.icon_pack = Some(PathBuf::from("/tmp/pack"));
        c.match_appearance.enabled = true;
        c.match_appearance.assign("Sky");
        let (back, problem) = Customization::from_json(&c.to_json());
        assert_eq!(problem, None);
        assert_eq!(back, c);
    }

    #[test]
    fn a_picked_sidebar_colour_survives_a_change_of_the_theme() {
        let white = Rgba::hex(0xffffff);
        let mut c = Customization::default();
        c.sidebar_color.light = Some(white);

        // The default theme is dark and keeps its own sidebar.
        assert_eq!(c.colors(), c.theme.colors());
        for name in ["GitHub Light", "Mint"] {
            c.set_theme(presets::by_name(name).unwrap());
            assert_eq!(c.colors().sidebar, white, "{name}");
            // The preset itself stays as it is, and stays the selected one.
            assert_eq!(presets::matching(&c.theme), Some(name));
        }
    }

    /// #107: a white folder tree next to grey tabs and a grey path bar.
    #[test]
    fn a_picked_colour_can_be_for_the_sidebar_alone() {
        let white = Rgba::hex(0xffffff);
        let github = presets::by_name("GitHub Light").unwrap();
        let grey = github.palette.sidebar;
        let mut c = Customization::default();
        c.set_theme(github);
        c.sidebar_color.light = Some(white);
        let all = c.colors();
        assert_eq!([all.sidebar, all.panel, all.tab_bar], [white; 3]);

        c.sidebar_color.only_sidebar = true;
        let only = c.colors();
        assert_eq!(only.sidebar, white);
        assert_eq!([only.panel, only.tab_bar], [grey; 2]);

        // Without a picked colour there is nothing to keep apart.
        c.sidebar_color.light = None;
        assert_eq!(c.colors(), c.theme.colors());
    }

    /// A highlight gets a shade of its own only where it would vanish.
    #[test]
    fn the_panels_keep_their_highlights_when_only_the_sidebar_is_picked() {
        let theme = presets::by_name("GitHub Light").unwrap();
        let mut c = Customization::default();
        c.set_theme(theme.clone());
        c.sidebar_color.light = Some(theme.palette.hover);
        c.sidebar_color.only_sidebar = true;
        let (shown, own) = (c.colors(), theme.colors());
        assert_ne!(shown.sidebar_hover, own.sidebar_hover);
        assert_eq!(shown.panel_hover, own.panel_hover);
        assert_eq!(shown.panel_current, own.panel_current);
        assert_eq!(shown.tab_hover, own.tab_hover);
        assert_eq!(shown.tab_active, own.tab_active);
    }

    #[test]
    fn old_theme_files_load() {
        let json = r##"{ "name": "Nord", "appearance": "dark", "palette": {
            "background": "#2e3440", "sidebar": "#242933", "surface": "#454e60",
            "hover": "#3b4353", "selected": "#576279", "border": "#404859",
            "strong_border": "#5c6880", "text": "#e5e9f0", "muted_text": "#a0a3a8",
            "dim_text": "#727478", "accent": "#88c0d0" } }"##;
        let (c, problem) = Customization::from_json(json);
        assert_eq!(problem, None);
        assert_eq!(c.theme.name, "Nord");
        assert_eq!(c.sidebar_color, SidebarColor::default());
        assert_eq!(c.row_colors, RowColors::default());
        assert_eq!(c.menu, MenuStyle::for_theme(&c.theme));
        assert_eq!(c.app_icon, AppIcon::default());
        assert_eq!(c.icon_pack, None);
    }

    #[test]
    fn pre_f15_files_of_hand_tuned_presets_keep_their_selection() {
        let old = serde_json::json!({
            "name": "NotFinder Dark",
            "palette": presets::default_theme().palette,
        });
        let (c, _) = Customization::from_json(&old.to_string());
        assert_eq!(c.theme, presets::default_theme());
        // A customised palette matches no preset: Explorer blue (F16).
        let mut palette = presets::default_theme().palette;
        palette.text = Rgba::hex(0xeeeeee);
        let custom = serde_json::json!({ "palette": palette });
        let (c, _) = Customization::from_json(&custom.to_string());
        assert_eq!(c.theme.row_selected, None);
        assert_eq!(c.theme.effective_row_selected(), Rgba::hex(0x264f78));
    }

    #[test]
    fn saved_light_presets_load_with_their_new_text_colours() {
        let github = presets::by_name("GitHub Light").unwrap();
        let mut palette = github.palette;
        palette.muted_text = Rgba::hex(0x2e353d);
        palette.dim_text = Rgba::hex(0x39414b);
        let saved = serde_json::json!({ "name": "GitHub Light", "palette": palette });
        let (c, problem) = Customization::from_json(&saved.to_string());
        assert_eq!(problem, None);
        assert_eq!(c.theme, github);
        assert_eq!(presets::matching(&c.theme), Some("GitHub Light"));
    }

    #[test]
    fn broken_parts_fall_back_independently() {
        let json = r##"{ "name": "X", "palette": { "background": "#000000" },
            "sidebar_color": { "light": "#ffffff" }, "menu": { "opacity": 50 },
            "icon_pack": "/icons" }"##;
        let (c, problem) = Customization::from_json(json);
        assert!(problem.is_some());
        assert_eq!(c.theme, Theme::default());
        assert_eq!(c.sidebar_color.light, Some(Rgba::hex(0xffffff)));
        assert_eq!(c.menu.opacity, 50);
        assert_eq!(c.icon_pack, Some(PathBuf::from("/icons")));

        let (c, problem) = Customization::from_json("{ nope");
        assert!(problem.is_some());
        assert_eq!(c, Customization::default());
    }

    #[test]
    fn reset_restores_everything() {
        let mut c = Customization::default();
        c.set_theme(presets::by_name("Mint").unwrap());
        c.sidebar_color.dark = Some(Rgba::hex(0x101010));
        c.row_colors.dark.plain = Some(Rgba::hex(0x101010));
        c.icon_pack = Some(PathBuf::from("/x"));
        c.reset();
        assert_eq!(c, Customization::default());
        assert_eq!(c.theme.name, presets::DEFAULT);
    }
}
