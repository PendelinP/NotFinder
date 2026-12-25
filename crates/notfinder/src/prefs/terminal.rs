//! General › Terminal mode (docs/specs/16-terminal-mode.md).

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalPrefs {
    /// Show the command bar at the bottom of the window.
    pub enabled: bool,
    /// Show the scrollback above the prompt ("Terminal history").
    pub history: bool,
    /// How tall the scrollback may get, in points: what the user dragged its
    /// top edge to. Shown smaller while the window has less room.
    #[serde(deserialize_with = "lenient_height")]
    pub history_height: f32,
}

impl Default for TerminalPrefs {
    fn default() -> Self {
        TerminalPrefs {
            enabled: false,
            history: false,
            history_height: Self::DEFAULT_HEIGHT,
        }
    }
}

/// Any JSON value: a number becomes the height, anything else the default,
/// so a broken height never throws away the rest of `prefs.json`.
fn lenient_height<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value
        .as_f64()
        .map(|h| h as f32)
        .unwrap_or(TerminalPrefs::DEFAULT_HEIGHT))
}

impl TerminalPrefs {
    pub const DEFAULT_HEIGHT: f32 = 140.0;
    /// About three lines.
    pub const MIN_HEIGHT: f32 = 60.0;
    /// Not a limit for the user, only for broken files: more than any screen.
    const MAX_HEIGHT: f32 = 10_000.0;

    /// Bring a stored height into range; not-a-number and infinite values
    /// give the default.
    pub fn clamp(&mut self) {
        self.history_height = if self.history_height.is_finite() {
            self.history_height
                .clamp(Self::MIN_HEIGHT, Self::MAX_HEIGHT)
        } else {
            Self::DEFAULT_HEIGHT
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(json: &str) -> TerminalPrefs {
        let mut p: TerminalPrefs = serde_json::from_str(json).unwrap();
        p.clamp();
        p
    }

    #[test]
    fn files_without_a_height_get_the_default() {
        let p = load(r#"{ "enabled": true, "history": true }"#);
        assert!(p.enabled && p.history);
        assert_eq!(p.history_height, 140.0);
        assert_eq!(load("{}"), TerminalPrefs::default());
    }

    #[test]
    fn the_height_round_trips() {
        let p = TerminalPrefs {
            history_height: 612.5,
            ..TerminalPrefs::default()
        };
        assert_eq!(load(&serde_json::to_string(&p).unwrap()), p);
    }

    #[test]
    fn a_broken_height_keeps_the_other_fields() {
        for broken in [r#""tall""#, "null", "[1]", "1e300"] {
            let p = load(&format!(
                r#"{{ "history_height": {broken}, "enabled": true }}"#
            ));
            assert_eq!(p.history_height, 140.0, "{broken}");
            assert!(p.enabled, "{broken}");
        }
    }

    #[test]
    fn heights_out_of_range_are_clamped() {
        assert_eq!(load(r#"{ "history_height": -5 }"#).history_height, 60.0);
        assert_eq!(load(r#"{ "history_height": 0 }"#).history_height, 60.0);
        assert_eq!(
            load(r#"{ "history_height": 1e9 }"#).history_height,
            10_000.0
        );
        // Taller than any laptop screen is fine: there is no limit to feel.
        assert_eq!(load(r#"{ "history_height": 2500 }"#).history_height, 2500.0);
    }
}
