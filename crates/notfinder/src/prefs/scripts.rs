//! General › Script Actions (docs/specs/26-scripts-and-image-tools.md).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptsPrefs {
    /// "Run script actions": matching scripts from the Scripts folder show
    /// in the item menu. Off by default.
    pub enabled: bool,
}
