//! General › Developer (docs/specs/34-settings.md §4.8).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeveloperPrefs {
    /// "Frame rate meter": a live FPS readout in the explorer window.
    pub fps_meter: bool,
}
