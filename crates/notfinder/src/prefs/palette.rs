//! General › Command Palette (docs/specs/34-settings.md §4.3).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PalettePrefs {
    /// ⌘P keeps its own query history; ↑/↓ recall it (spec 30 §11).
    pub history: bool,
    /// Opacity of the palette panel in percent (20–100).
    pub opacity: u8,
}

impl Default for PalettePrefs {
    fn default() -> Self {
        PalettePrefs {
            history: false,
            opacity: 92,
        }
    }
}

impl PalettePrefs {
    pub fn clamp(&mut self) {
        self.opacity = self.opacity.clamp(20, 100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_clamp() {
        let mut p = PalettePrefs::default();
        assert!(!p.history);
        assert_eq!(p.opacity, 92);
        p.opacity = 5;
        p.clamp();
        assert_eq!(p.opacity, 20);
    }
}
