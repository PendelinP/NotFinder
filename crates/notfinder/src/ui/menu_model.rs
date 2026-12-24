//! The data model for right-click and dropdown menus.
//!
//! Every area builds its menus as plain data (`Vec<MenuEntry>`) in its own
//! module, for example `fn favorite_menu(path) -> Vec<MenuEntry>`. One shared
//! menu view (owned by the context-menu module) renders any `Vec<MenuEntry>`,
//! shows each item's current shortcut from the keymap, and dispatches the
//! chosen item's action. This keeps menu contents next to the feature they
//! belong to, and the menu widget in one place.

use gpui::{Action, SharedString};

/// One row of a menu.
pub enum MenuEntry {
    Item(MenuItem),
    /// A thin divider line.
    Separator,
    /// A non-clickable caption, e.g. "Open With".
    #[allow(dead_code)] // no menu has captions yet
    Header(SharedString),
    /// A row that opens a flyout with more entries.
    Submenu {
        label: SharedString,
        entries: Vec<MenuEntry>,
    },
}

/// A clickable row that dispatches `action` to the focused element when
/// chosen.
pub struct MenuItem {
    pub label: SharedString,
    pub action: Box<dyn Action>,
    pub enabled: bool,
    /// Shows a check mark (toggles such as "Show Hidden Files").
    pub checked: bool,
    /// Drawn in the theme's danger colour (Delete Immediately, Eject).
    pub destructive: bool,
    /// Optional small icon glyph drawn before the label.
    pub icon: Option<SharedString>,
    /// A right-aligned dim hint for a fixed key ("↩", "⌫"). Without one,
    /// the menu shows the action's current shortcut, if it has one.
    pub hint: Option<SharedString>,
    /// A colour dot before the label (tags).
    pub dot: Option<Dot>,
}

/// The dot of a tag in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// Filled, 0xRRGGBB.
    Color(u32),
    /// Only an outline: a tag without a colour.
    Hollow,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>, action: impl Action) -> Self {
        Self {
            label: label.into(),
            action: Box::new(action),
            enabled: true,
            checked: false,
            destructive: false,
            icon: None,
            hint: None,
            dot: None,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    #[allow(dead_code)] // no menu has icons yet
    pub fn icon(mut self, glyph: impl Into<SharedString>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn dot(mut self, dot: Dot) -> Self {
        self.dot = Some(dot);
        self
    }
}

impl MenuEntry {
    pub fn item(label: impl Into<SharedString>, action: impl Action) -> Self {
        MenuEntry::Item(MenuItem::new(label, action))
    }

    pub fn submenu(label: impl Into<SharedString>, entries: Vec<MenuEntry>) -> Self {
        MenuEntry::Submenu {
            label: label.into(),
            entries,
        }
    }
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        MenuEntry::Item(item)
    }
}

/// Drop leading, trailing and doubled separators (left behind when optional
/// items are filtered out).
pub fn tidy(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut out: Vec<MenuEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        let is_sep = matches!(entry, MenuEntry::Separator);
        if is_sep && matches!(out.last(), None | Some(MenuEntry::Separator)) {
            continue;
        }
        out.push(entry);
    }
    while matches!(out.last(), Some(MenuEntry::Separator)) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    gpui::actions!(menu_model_test, [Noop]);

    #[test]
    fn tidy_removes_stray_separators() {
        let entries = vec![
            MenuEntry::Separator,
            MenuEntry::item("Open", Noop),
            MenuEntry::Separator,
            MenuEntry::Separator,
            MenuEntry::item("Copy", Noop),
            MenuEntry::Separator,
        ];
        let tidied = tidy(entries);
        assert_eq!(tidied.len(), 3);
        assert!(matches!(tidied[1], MenuEntry::Separator));
    }
}
