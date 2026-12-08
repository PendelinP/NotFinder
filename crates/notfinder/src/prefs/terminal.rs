//! General › Terminal mode (docs/specs/16-terminal-mode.md).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalPrefs {
    /// Show the command bar at the bottom of the window.
    pub enabled: bool,
    /// Show the scrollback above the prompt ("Terminal history").
    pub history: bool,
}
