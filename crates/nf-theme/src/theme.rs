//! A named theme: the 11-colour palette plus the selected-row colours of
//! docs/specs/40-extended-features.md F15/F16.

use serde::{Deserialize, Serialize};

use crate::color::Rgba;
use crate::palette::Palette;
use crate::roles::ThemeColors;

/// Whether a theme is a dark or a light design. Always derived from the
/// background's perceived brightness ([`Rgba::is_dark`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

impl Appearance {
    pub fn of(background: Rgba) -> Self {
        if background.is_dark() {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }
}

/// Windows Explorer's selection blue on light backgrounds (F16).
pub const EXPLORER_SELECTION_LIGHT: Rgba = Rgba::hex(0xcce8ff);
/// Windows Explorer's selection blue on dark backgrounds (F16).
pub const EXPLORER_SELECTION_DARK: Rgba = Rgba::hex(0x264f78);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    /// Preset name, or "Custom" after the user edited a color.
    #[serde(default = "custom_name")]
    pub name: String,
    pub palette: Palette,
    /// Background of selected items in the file views (F15). `None` selects
    /// in Explorer blue, chosen by the background's brightness (F16).
    #[serde(default)]
    pub row_selected: Option<Rgba>,
    /// Text of selected rows (F15); `None` keeps the normal text colours.
    #[serde(default)]
    pub row_selected_text: Option<Rgba>,
}

fn custom_name() -> String {
    "Custom".to_string()
}

impl Default for Theme {
    fn default() -> Self {
        crate::presets::default_theme()
    }
}

impl Theme {
    /// A theme from a palette with no selected-row colours of its own.
    pub fn new(name: impl Into<String>, palette: Palette) -> Self {
        Theme {
            name: name.into(),
            palette,
            row_selected: None,
            row_selected_text: None,
        }
    }

    pub fn appearance(&self) -> Appearance {
        Appearance::of(self.palette.background)
    }

    pub fn is_dark(&self) -> bool {
        self.appearance() == Appearance::Dark
    }

    /// The selected-row background, with the F16 fallback applied.
    pub fn effective_row_selected(&self) -> Rgba {
        self.row_selected.unwrap_or(if self.is_dark() {
            EXPLORER_SELECTION_DARK
        } else {
            EXPLORER_SELECTION_LIGHT
        })
    }

    /// Whether the colours equal `other`'s exactly (all palette roles and
    /// the selected-row colours); names are ignored.
    pub fn same_colors(&self, other: &Theme) -> bool {
        self.palette == other.palette
            && self.row_selected == other.row_selected
            && self.row_selected_text == other.row_selected_text
    }

    /// The named UI roles derived from the palette.
    pub fn colors(&self) -> ThemeColors {
        ThemeColors::derive(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn roundtrip() {
        let theme = Theme::default();
        let json = serde_json::to_string_pretty(&theme).unwrap();
        let back: Theme = serde_json::from_str(&json).unwrap();
        assert_eq!(back, theme);
    }

    #[test]
    fn unknown_fields_are_ignored_and_name_defaults() {
        let mut value = serde_json::to_value(Theme::default()).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.remove("name");
        obj.insert("future_field".into(), 1.into());
        let theme: Theme = serde_json::from_value(value).unwrap();
        assert_eq!(theme.name, "Custom");
    }

    #[test]
    fn missing_palette_is_an_error() {
        assert!(serde_json::from_str::<Theme>(r#"{ "name": "X" }"#).is_err());
    }

    #[test]
    fn old_format_gets_explorer_blue() {
        // A theme file from before F15: no row colours, an "appearance" key.
        let mut dark = serde_json::to_value(presets::by_name("Nord").unwrap()).unwrap();
        let obj = dark.as_object_mut().unwrap();
        obj.remove("row_selected");
        obj.remove("row_selected_text");
        obj.insert("appearance".into(), "light".into());
        let theme: Theme = serde_json::from_value(dark).unwrap();
        assert_eq!(theme.effective_row_selected(), Rgba::hex(0x264f78));
        assert_eq!(theme.row_selected_text, None);

        let mut light = Theme::new("Old", presets::by_name("GitHub Light").unwrap().palette);
        light.palette.background = Rgba::hex(0xffffff);
        let json = serde_json::json!({ "name": "Old", "palette": light.palette });
        let theme: Theme = serde_json::from_value(json).unwrap();
        assert_eq!(theme.effective_row_selected(), Rgba::hex(0xcce8ff));
        assert_eq!(theme.row_selected_text, None);
    }

    #[test]
    fn appearance_follows_the_background() {
        let mut theme = Theme::default();
        assert!(theme.is_dark());
        theme.palette.background = Rgba::hex(0xf0f0f0);
        assert_eq!(theme.appearance(), Appearance::Light);
    }
}
