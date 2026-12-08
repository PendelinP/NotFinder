//! Help (spec 35 §2 "Help", §9).

use gpui::actions;

use crate::keymap::{Category, KeyAction};

actions!(
    help,
    [
        /// Show the keyboard shortcut reference (F1).
        ShowShortcuts,
    ]
);

pub fn key_actions() -> Vec<KeyAction> {
    vec![
        KeyAction::new::<ShowShortcuts>("help.shortcuts", "Keyboard shortcuts", Category::Help)
            .mac(&["f1"]),
    ]
}
