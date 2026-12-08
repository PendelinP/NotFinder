//! Window chrome: the path bar, title strip and terminal bar (specs 14,
//! 16, 40 F20).

use gpui::actions;

use crate::keymap::{Category, KeyAction};

actions!(
    chrome,
    [
        /// Copy the active tab's folder path as plain text.
        CopyFolderPath,
        /// Show the active tab's folder in Finder.
        RevealFolderInFinder,
        /// Show or hide the terminal bar (Settings › General › Terminal mode).
        ToggleTerminalBar,
        /// Give the terminal bar the keyboard (shows it if it is off).
        FocusTerminalBar,
    ]
);

pub fn key_actions() -> Vec<KeyAction> {
    use Category::View as C;
    vec![
        KeyAction::new::<CopyFolderPath>("path.copy", "Copy folder path", C),
        KeyAction::new::<RevealFolderInFinder>("path.reveal", "Reveal folder in Finder", C),
        KeyAction::new::<ToggleTerminalBar>("terminal.toggle", "Show / hide terminal bar", C),
        KeyAction::new::<FocusTerminalBar>("terminal.focus", "Focus terminal bar", C),
    ]
}
