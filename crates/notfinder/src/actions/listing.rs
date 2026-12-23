//! Listing views (spec 12, spec 10 "Pane toolbar", spec 40 F23): grid and
//! column keys, Group by Kind, packages, and the toolbar's menus. The
//! handlers live in `listing/view_keys.rs` (keys of the focused list) and
//! `listing/view_actions.rs` (workspace-wide).
//!
//! None of these is rebindable: the arrows are fixed keys (spec 35 §4) and
//! the others are reached through menus.

use std::path::PathBuf;

use gpui::{actions, Action, Pixels, Point};

// Fixed keys of the file list (bound in `keymap/fixed.rs`): one cell in
// Icon view, previous / next column in Column view.
actions!(
    listing,
    [
        SelectLeft,
        SelectRight,
        ExtendLeft,
        ExtendRight,
        /// Toggle Group by Kind (Sort By menu), for every tab and pane.
        ToggleGroupByKind,
        /// Put the List view's columns back in their default order (the
        /// column header's menu, spec 40 F36).
        ResetColumnOrder,
    ]
);

/// Browse inside a package (app, `.rtfd`, …) as a folder. `path` names the
/// package (context menus); `None` uses the focused item.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct ShowPackageContents {
    pub path: Option<PathBuf>,
}

/// The toolbar's Sort button: show the Sort By menu at `position`.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct ShowSortMenu {
    pub position: Point<Pixels>,
}

/// The folded view button of a narrow pane: show the view menu at
/// `position`.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct ShowViewMenu {
    pub position: Point<Pixels>,
}

/// Right-click on the List view's column header: show the menu of
/// optional columns (spec 40 F30) and Reset Column Order (F36) at
/// `position`.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct ShowColumnsMenu {
    pub position: Point<Pixels>,
}

/// Show or hide the optional column with this id (`date_taken`, …) in
/// every List view.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct ToggleColumn {
    pub id: String,
}

/// Sort by a key that has no command of its own (the optional columns,
/// from the Sort By menu).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = listing, no_json)]
pub struct SortByKey {
    pub key: nf_core::SortKey,
}
