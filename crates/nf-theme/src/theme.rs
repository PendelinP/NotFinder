//! A named theme: a palette plus whether it is a dark or light design.

use serde::{Deserialize, Serialize};

use crate::palette::Palette;
use crate::roles::ThemeColors;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    /// Preset name, or "Custom" after the user edited a color.
    #[serde(default = "custom_name")]
    pub name: String,
    #[serde(default)]
    pub appearance: Appearance,
    pub palette: Palette,
}

fn custom_name() -> String {
    "Custom".to_string()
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

    /// The named UI roles derived from the palette.
    pub fn colors(&self) -> ThemeColors {
        ThemeColors::derive(&self.palette, self.appearance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
