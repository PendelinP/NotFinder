//! File operations (spec 35 §2, spec 20). The file-operations module
//! implements the handlers; this file only declares the commands.

use gpui::actions;

use crate::keymap::{Category, KeyAction};

actions!(
    file,
    [
        /// Inline rename of the focused item.
        Rename,
    ]
);

pub fn key_actions() -> Vec<KeyAction> {
    use Category::FileOperations as C;
    vec![KeyAction::new::<Rename>("file.rename", "Rename", C).mac(&["f2"])]
}
