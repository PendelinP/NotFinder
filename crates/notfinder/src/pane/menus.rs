//! Menu contents of the pane chrome, as data (`ui::MenuEntry`): the tab
//! context menu (spec 11) and the path bar menu (spec 14). The shared menu
//! view renders them and dispatches the chosen action; the handlers live
//! in `workspace/panes.rs`.

use gpui::EntityId;
use nf_i18n::tr;

use super::location::TabLocation;
use crate::actions::chrome::{CopyFolderPath, RevealFolderInFinder};
use crate::actions::tabs::{CloseOtherTabsAt, CloseTabAt, DuplicateTabAt, NewTab, NewTabIn};
use crate::ui::menu_model::{tidy, MenuEntry};

/// Right-click on a tab chip: New Tab, Duplicate Tab, Close Tab and (with
/// more than one tab) Close Other Tabs.
pub fn tab_menu(pane: EntityId, index: usize, tab_count: usize) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::item(tr("New Tab"), NewTabIn { pane }),
        MenuEntry::item(tr("Duplicate Tab"), DuplicateTabAt { pane, index }),
        MenuEntry::Separator,
        MenuEntry::item(tr("Close Tab"), CloseTabAt { pane, index }),
    ];
    if tab_count > 1 {
        entries.push(MenuEntry::item(
            tr("Close Other Tabs"),
            CloseOtherTabsAt { pane, index },
        ));
    }
    tidy(entries)
}

/// Right-click on the path bar: New Tab, Copy Path and, for folders on
/// this Mac, Reveal in Finder. Acts on the active tab.
pub fn path_bar_menu(location: &TabLocation) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::item(tr("New Tab"), NewTab),
        MenuEntry::item(tr("Copy Path"), CopyFolderPath),
    ];
    if location.local_path().is_some() {
        entries.push(MenuEntry::item(
            tr("Reveal in Finder"),
            RevealFolderInFinder,
        ));
    }
    entries
}

/// Actions for the current folder (click on its breadcrumb segment), used
/// until the command palette offers its folder actions.
pub fn folder_actions_menu(location: &TabLocation) -> Vec<MenuEntry> {
    let mut entries = vec![MenuEntry::item(tr("Copy Path"), CopyFolderPath)];
    if location.local_path().is_some() {
        entries.push(MenuEntry::item(
            tr("Reveal in Finder"),
            RevealFolderInFinder,
        ));
    }
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::item(tr("Open in New Tab"), NewTab));
    tidy(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.label.to_string(),
                MenuEntry::Separator => "-".into(),
                MenuEntry::Header(h) => h.to_string(),
                MenuEntry::Submenu { label, .. } => label.to_string(),
            })
            .collect()
    }

    fn some_entity_id() -> EntityId {
        EntityId::from(7u64)
    }

    #[test]
    fn tab_menu_hides_close_others_for_a_single_tab() {
        let pane = some_entity_id();
        assert_eq!(
            labels(&tab_menu(pane, 0, 1)),
            ["New Tab", "Duplicate Tab", "-", "Close Tab"]
        );
        assert_eq!(
            labels(&tab_menu(pane, 1, 3)),
            [
                "New Tab",
                "Duplicate Tab",
                "-",
                "Close Tab",
                "Close Other Tabs"
            ]
        );
    }

    #[test]
    fn path_bar_menu_reveals_only_local_folders() {
        assert_eq!(
            labels(&path_bar_menu(&TabLocation::local("/tmp"))),
            ["New Tab", "Copy Path", "Reveal in Finder"]
        );
        assert_eq!(
            labels(&folder_actions_menu(&TabLocation::local("/tmp"))),
            ["Copy Path", "Reveal in Finder", "-", "Open in New Tab"]
        );
    }
}
