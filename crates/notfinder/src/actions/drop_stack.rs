//! The Drop Stack (spec 43). Handlers: `workspace/drop_stack.rs`.

use std::path::PathBuf;

use gpui::{actions, Action};
use nf_core::drop_stack::Which;
use nf_core::ops::Mode;

use crate::keymap::{Category, KeyAction};

actions!(
    stack,
    [
        /// The selection (or focused item) onto the Drop Stack.
        AddToDropStack,
        /// Move everything on the stack into the current folder.
        MoveDropStackHere,
        /// Copy everything on the stack into the current folder.
        CopyDropStackHere,
        /// Move only the group whose turn it is into the current folder.
        MoveNextGroupHere,
        /// Copy only the group whose turn it is into the current folder.
        CopyNextGroupHere,
        /// Take everything off the stack. No file is touched.
        ClearDropStack,
    ]
);

/// Deliver a group or a file of it, from its menu.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = stack, no_json)]
pub struct DeliverFromDropStack {
    pub which: Which,
    pub dest: PathBuf,
    pub mode: Mode,
}

/// Take a group or a file off the stack. The files stay where they are.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = stack, no_json)]
pub struct RemoveFromDropStack {
    pub which: Which,
}

pub fn key_actions() -> Vec<KeyAction> {
    let c = Category::SelectionAndClipboard;
    vec![
        KeyAction::new::<AddToDropStack>("stack.add", "Add to Drop Stack", c).mac(&["cmd-s"]),
        KeyAction::new::<MoveDropStackHere>("stack.move_here", "Move Drop Stack here", c)
            .mac(&["cmd-shift-v"]),
        KeyAction::new::<CopyDropStackHere>("stack.copy_here", "Copy Drop Stack here", c),
        KeyAction::new::<MoveNextGroupHere>(
            "stack.move_next_here",
            "Move next Drop Stack group here",
            c,
        )
        .mac(&["cmd-ctrl-v"]),
        KeyAction::new::<CopyNextGroupHere>(
            "stack.copy_next_here",
            "Copy next Drop Stack group here",
            c,
        ),
        KeyAction::new::<ClearDropStack>("stack.clear", "Clear Drop Stack", c),
    ]
}
