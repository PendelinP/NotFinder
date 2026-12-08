//! "Match macOS appearance" (docs/specs/40-extended-features.md F24): one
//! preset for light mode and one for dark mode.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::presets;
use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchAppearance {
    pub enabled: bool,
    /// Preset used while macOS is in light mode.
    pub light: String,
    /// Preset used while macOS is in dark mode.
    pub dark: String,
}

impl Default for MatchAppearance {
    fn default() -> Self {
        MatchAppearance {
            enabled: true,
            light: presets::DEFAULT_LIGHT.to_string(),
            dark: presets::DEFAULT_DARK.to_string(),
        }
    }
}

impl MatchAppearance {
    /// Assign a preset to light or dark mode by its background brightness.
    /// Unknown names change nothing and return `false`.
    pub fn assign(&mut self, preset: &str) -> bool {
        let Some(theme) = presets::by_name(preset) else {
            return false;
        };
        if theme.is_dark() {
            self.dark = theme.name;
        } else {
            self.light = theme.name;
        }
        true
    }

    /// The preset for the system appearance, if it (still) exists.
    pub fn preset_for(&self, system_is_dark: bool) -> Option<Theme> {
        presets::by_name(if system_is_dark {
            &self.dark
        } else {
            &self.light
        })
    }

    /// Read stored values; missing or broken keys keep their defaults.
    pub fn from_value(value: Option<&Value>) -> Self {
        let mut out = MatchAppearance::default();
        let Some(obj) = value.and_then(Value::as_object) else {
            return out;
        };
        if let Some(enabled) = obj.get("enabled").and_then(Value::as_bool) {
            out.enabled = enabled;
        }
        if let Some(light) = obj.get("light").and_then(Value::as_str) {
            out.light = light.to_string();
        }
        if let Some(dark) = obj.get("dark").and_then(Value::as_str) {
            out.dark = dark.to_string();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults() {
        let m = MatchAppearance::default();
        assert!(m.enabled);
        assert_eq!(m.preset_for(false).unwrap().name, "GitHub Light");
        assert_eq!(m.preset_for(true).unwrap().name, "NotFinder Dark");
    }

    #[test]
    fn assigning_by_brightness() {
        let mut m = MatchAppearance::default();
        assert!(m.assign("Nord"));
        assert!(m.assign("Mint"));
        assert_eq!(m.light, "Mint");
        assert_eq!(m.dark, "Nord");
        assert!(!m.assign("No Such Theme"));
        assert_eq!((m.light.as_str(), m.dark.as_str()), ("Mint", "Nord"));
    }

    #[test]
    fn missing_presets_switch_nothing() {
        let m = MatchAppearance {
            enabled: true,
            light: "Gone".into(),
            dark: "Nord".into(),
        };
        assert!(m.preset_for(false).is_none());
        assert!(m.preset_for(true).is_some());
    }

    #[test]
    fn loading() {
        let m = MatchAppearance {
            enabled: true,
            light: "Sky".into(),
            dark: "Dracula".into(),
        };
        let value = serde_json::to_value(&m).unwrap();
        assert_eq!(MatchAppearance::from_value(Some(&value)), m);
        let only_enabled = MatchAppearance::from_value(Some(&json!({ "enabled": true })));
        assert!(only_enabled.enabled);
        assert_eq!(only_enabled.light, "GitHub Light");
        // A file that turned it off stays off although the default is on.
        let turned_off = MatchAppearance::from_value(Some(&json!({ "enabled": false })));
        assert!(!turned_off.enabled);
        assert_eq!(
            MatchAppearance::from_value(Some(&json!("garbage"))),
            MatchAppearance::default()
        );
    }
}
