//! Script actions (docs/specs/26-scripts-and-image-tools.md): the user's
//! own scripts from the Scripts folder, offered in the item menu
//! (`scripts::menu_entries`). Handlers: `scripts/mod.rs`. None has a
//! default shortcut; the data-free ones are meant for the command palette.

use std::path::PathBuf;

use gpui::{actions, Action};

use crate::keymap::{Category, KeyAction};

actions!(
    scripts,
    [
        /// Create the Scripts folder if needed (seeded with a README and two
        /// examples) and open it in a new tab.
        OpenScriptsFolder,
        /// Look at the Scripts folder again (new, changed or removed
        /// scripts).
        ReloadScripts,
        /// Stop every script action that is still running.
        StopScripts,
        /// Turn "Run script actions" on or off.
        ToggleScriptActions,
    ]
);

/// Run one script on the menu's targets (chosen from the item menu).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = scripts, no_json)]
pub struct RunScript {
    /// The script file in the Scripts folder.
    pub script: PathBuf,
    /// Its display name, for notices.
    pub name: String,
    /// Every target of the menu (the selection, or the right-clicked item).
    pub paths: Vec<PathBuf>,
    /// The pane's current folder: `NOTFINDER_DIR` and the working directory.
    pub folder: PathBuf,
}

/// Rebindable script commands (no default keys; Settings › Keybindings).
pub fn key_actions() -> Vec<KeyAction> {
    vec![
        KeyAction::new::<OpenScriptsFolder>(
            "scripts.open_folder",
            "Open Scripts folder",
            Category::FileOperations,
        ),
        KeyAction::new::<ReloadScripts>(
            "scripts.reload",
            "Reload scripts",
            Category::FileOperations,
        ),
        KeyAction::new::<StopScripts>(
            "scripts.stop",
            "Stop running scripts",
            Category::FileOperations,
        ),
        KeyAction::new::<ToggleScriptActions>(
            "scripts.toggle",
            "Turn script actions on or off",
            Category::FileOperations,
        ),
    ]
}
