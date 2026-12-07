//! Fixed (non-rebindable) keys (spec 35 §4). They are registered before
//! the rebindable actions, so a user binding on the same key wins.
//!
//! Add a fixed key for your area by adding a line to [`fixed_bindings`].

use gpui::Action;

use crate::actions::{app, navigation, selection, tabs};
use crate::prefs::Prefs;

pub struct FixedKey {
    pub keystroke: &'static str,
    /// GPUI key-context predicate; `None` applies everywhere.
    pub context: Option<&'static str>,
    pub action: Box<dyn Action>,
}

fn key(keystroke: &'static str, context: Option<&'static str>, action: impl Action) -> FixedKey {
    FixedKey {
        keystroke,
        context,
        action: Box::new(action),
    }
}

/// Context of the focused file list.
pub const LISTING: Option<&str> = Some("Listing");
/// Anywhere in a browser window except text fields.
pub const BROWSER: Option<&str> = Some("!TextInput");

pub fn fixed_bindings(prefs: &Prefs) -> Vec<FixedKey> {
    let mut keys = vec![
        // App level (always).
        key("cmd-q", None, app::Quit),
        key("cmd-,", None, app::OpenSettings),
        key("cmd-h", None, app::Hide),
        key("alt-cmd-h", None, app::HideOthers),
        key("cmd-m", None, app::Minimize),
        // Safari/Finder-style tab switching, in addition to ⌃⇥ / ⌃⇧⇥.
        key("cmd-}", BROWSER, tabs::NextTab),
        key("cmd-{", BROWSER, tabs::PreviousTab),
        // The file list.
        key("up", LISTING, selection::SelectPrevious),
        key("down", LISTING, selection::SelectNext),
        key("shift-up", LISTING, selection::ExtendPrevious),
        key("shift-down", LISTING, selection::ExtendNext),
        key("home", LISTING, selection::SelectFirst),
        key("end", LISTING, selection::SelectLast),
        key("shift-home", LISTING, selection::ExtendFirst),
        key("shift-end", LISTING, selection::ExtendLast),
        key("pageup", LISTING, selection::PageUp),
        key("pagedown", LISTING, selection::PageDown),
        key("shift-pageup", LISTING, selection::ExtendPageUp),
        key("shift-pagedown", LISTING, selection::ExtendPageDown),
        key("escape", LISTING, selection::ClearSelection),
        key("backspace", LISTING, navigation::GoToParent),
    ];
    if prefs.explorer.return_opens_items {
        keys.push(key("enter", LISTING, navigation::Open));
    } else {
        keys.push(key("enter", LISTING, crate::actions::file_ops::Rename));
    }
    keys
}
