//! Workspace-wide commands of the listing views (Group by Kind, Show
//! Package Contents, the toolbar's Sort and view menus) and the menus they
//! build as plain `ui::MenuEntry` data, shown with the shared menu widget
//! (`Workspace::show_menu`) (spec 12 "Sorting", spec 10 "Pane
//! toolbar", spec 40 F23). Registered from `workspace/actions.rs`.

use gpui::{prelude::*, Context, Div, Stateful, Window};
use nf_core::{Entry, SortKey, SortSpec};
use nf_i18n::tr;

use super::columns::{self, Column, OPTIONAL_COLUMNS};
use super::{header_order, ViewMode};
use crate::actions::listing::{
    ResetColumnOrder, ShowColumnsMenu, ShowPackageContents, ShowSortMenu, ShowViewMenu, SortByKey,
    ToggleColumn, ToggleGroupByKind,
};
use crate::actions::view;
use crate::pane::TabLocation;
use crate::prefs::ListingPrefs;
use crate::ui::{MenuEntry, MenuItem};
use crate::workspace::Workspace;

/// The sort keys a location offers: Recents adds Date Last Opened
/// (spec 40 F27); the optional columns shown add theirs (spec 40 F30, F38).
pub fn sort_keys(location: &TabLocation, optional: &[Column]) -> Vec<SortKey> {
    let mut keys = SortKey::ALL.to_vec();
    if matches!(location, TabLocation::Recents) {
        keys.push(SortKey::DateLastOpened);
    }
    // Date Created and Date Added are always there.
    let shown = optional.iter().map(|c| c.sort_key());
    keys.extend(shown.filter(|key| !SortKey::ALL.contains(key)));
    keys
}

/// The header's menu: the optional columns, those shown checked, then Reset
/// Column Order, dimmed while the `order` saved is the default (spec 40
/// F36).
pub fn columns_menu(shown: &[Column], order: &[String]) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = OPTIONAL_COLUMNS
        .iter()
        .map(|&column| {
            let id = column.id().into();
            MenuItem::new(column.label(), ToggleColumn { id })
                .checked(shown.contains(&column))
                .into()
        })
        .collect();
    entries.push(MenuEntry::Separator);
    entries.push(
        MenuItem::new(tr("Reset Column Order"), ResetColumnOrder)
            .enabled(!header_order::is_default(order))
            .into(),
    );
    entries
}

/// The Sort By menu: the `keys` (the current one marked • or ▲/▼;
/// choosing it again flips the direction), then Keep Folders on Top and Group
/// by Kind, as `prefs` has them.
pub fn sort_menu(sort: SortSpec, prefs: &ListingPrefs, keys: &[SortKey]) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = keys
        .iter()
        .map(|&key| {
            let item = match key {
                SortKey::None => MenuItem::new(key.label(), view::SortByNone),
                SortKey::Name => MenuItem::new(key.label(), view::SortByName),
                SortKey::Kind => MenuItem::new(key.label(), view::SortByKind),
                SortKey::DateModified => MenuItem::new(key.label(), view::SortByDateModified),
                SortKey::DateCreated => MenuItem::new(key.label(), view::SortByDateCreated),
                SortKey::DateAdded => MenuItem::new(key.label(), view::SortByDateAdded),
                SortKey::Size => MenuItem::new(key.label(), view::SortBySize),
                SortKey::DateLastOpened => MenuItem::new(key.label(), view::SortByDateLastOpened),
                SortKey::DateTaken
                | SortKey::Dimensions
                | SortKey::Duration
                | SortKey::Pages
                | SortKey::Tags => MenuItem::new(key.label(), SortByKey { key }),
                // Search results only; not in `SortKey::ALL`.
                SortKey::Relevance | SortKey::FoundIn => {
                    MenuItem::new(key.label(), view::SortByNone)
                }
            };
            let item = match (key == sort.key, key) {
                (true, SortKey::None) => item.icon("•"),
                (true, _) => item.icon(sort.direction.arrow()),
                (false, _) => item,
            };
            item.into()
        })
        .collect();
    entries.push(MenuEntry::Separator);
    entries.push(
        MenuItem::new(tr("Keep Folders on Top"), view::ToggleFoldersFirst)
            .checked(prefs.folders_first)
            .into(),
    );
    entries.push(
        MenuItem::new(tr("Group by Kind"), ToggleGroupByKind)
            .checked(prefs.group_by_kind)
            .into(),
    );
    entries
}

/// The folded view menu of a narrow pane: the four views, the current one
/// checked.
pub fn view_menu(current: ViewMode) -> Vec<MenuEntry> {
    ViewMode::ALL
        .iter()
        .map(|&mode| {
            let item = match mode {
                ViewMode::List => MenuItem::new(tr("as List"), view::ViewAsList),
                ViewMode::Icons => MenuItem::new(tr("as Icons"), view::ViewAsIcons),
                ViewMode::Columns => MenuItem::new(tr("as Columns"), view::ViewAsColumns),
                ViewMode::Gallery => MenuItem::new(tr("as Gallery"), view::ViewAsGallery),
            };
            item.checked(mode == current).into()
        })
        .collect()
}

/// The background and path bar menus' entry for a folder on this Mac:
/// "Remember / Forget This Folder's View" (spec 40 F41); empty elsewhere.
/// `remembered`: the folder has its own view. `every`: every folder's view
/// is remembered (Settings), so there is nothing to pick.
pub fn folder_view_menu(location: &TabLocation, remembered: bool, every: bool) -> Vec<MenuEntry> {
    let label = match (remembered, every) {
        _ if location.local_path().is_none() => return Vec::new(),
        (true, _) => tr("Forget This Folder's View"),
        (false, false) => tr("Remember This Folder's View"),
        (false, true) => return Vec::new(),
    };
    vec![MenuItem::new(label, view::ToggleFolderView).into()]
}

/// Item-menu entries for a package ("Show Package Contents", F23); empty
/// for anything else. The context-menu module adds these to the item menu.
pub fn package_menu(entry: &Entry) -> Vec<MenuEntry> {
    if !entry.is_package {
        return Vec::new();
    }
    vec![MenuItem::new(
        tr("Show Package Contents"),
        ShowPackageContents {
            path: Some(entry.path.clone()),
        },
    )
    .into()]
}

pub(crate) fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|_, _: &ToggleGroupByKind, _, cx| {
            crate::prefs::update(cx, |p| p.listing.group_by_kind = !p.listing.group_by_kind);
        }))
        .on_action(cx.listener(|ws, _: &view::ToggleFolderView, _, cx| {
            if let Some(listing) = ws.active_listing(cx) {
                listing.update(cx, |l, cx| l.toggle_folder_view(cx));
            }
        }))
        .on_action(cx.listener(|ws, action: &ShowPackageContents, window, cx| {
            show_package_contents(ws, action, window, cx)
        }))
        .on_action(cx.listener(|ws, action: &ShowSortMenu, window, cx| {
            let Some(listing) = ws.active_listing(cx) else {
                return;
            };
            let listing = listing.read(cx);
            // Column view is always folders first by name.
            if listing.view_mode() == ViewMode::Columns {
                return;
            }
            let prefs = &crate::prefs::prefs(cx).listing;
            let optional = columns::optional_from_ids(&prefs.columns);
            let keys = sort_keys(listing.location(), &optional);
            let entries = sort_menu(listing.sort(), prefs, &keys);
            ws.show_menu(entries, action.position, window, cx);
        }))
        .on_action(cx.listener(|ws, action: &ShowColumnsMenu, window, cx| {
            let prefs = &crate::prefs::prefs(cx).listing;
            let optional = columns::optional_from_ids(&prefs.columns);
            let entries = columns_menu(&optional, &prefs.column_order);
            ws.show_menu(entries, action.position, window, cx);
        }))
        .on_action(cx.listener(|_, _: &ResetColumnOrder, _, cx| {
            crate::prefs::update(cx, |p| p.listing.column_order.clear());
        }))
        .on_action(cx.listener(|_, action: &ToggleColumn, _, cx| {
            let id = action.id.clone();
            crate::prefs::update(cx, move |p| p.listing.toggle_column(&id));
        }))
        .on_action(cx.listener(|ws, action: &SortByKey, _, cx| ws.sort_by(action.key, cx)))
        .on_action(cx.listener(|ws, action: &ShowViewMenu, window, cx| {
            let Some(listing) = ws.active_listing(cx) else {
                return;
            };
            let entries = view_menu(listing.read(cx).view_mode());
            ws.show_menu(entries, action.position, window, cx);
        }))
}

/// Browse inside a package as a folder: the named one, or the focused item.
fn show_package_contents(
    ws: &mut Workspace,
    action: &ShowPackageContents,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let path = match &action.path {
        Some(path) => Some(path.clone()),
        None => ws.active_listing(cx).and_then(|l| {
            l.read(cx)
                .focused_entry()
                .filter(|e| e.is_dir)
                .map(|e| e.path.clone())
        }),
    };
    let Some(path) = path else {
        return;
    };
    let tab = ws.active_tab(cx);
    tab.update(cx, |tab, cx| {
        tab.navigate(TabLocation::Local(path), None, cx)
    });
    ws.active_pane().read(cx).focus_active(window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::SortDirection;

    fn labels_and_marks(entries: &[MenuEntry]) -> Vec<(String, Option<String>, bool)> {
        entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(item) => Some((
                    item.label.to_string(),
                    item.icon.as_ref().map(|i| i.to_string()),
                    item.checked,
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sort_menu_marks_the_current_key() {
        let sort = SortSpec {
            key: SortKey::Size,
            direction: SortDirection::Descending,
        };
        // Issue #142: Keep Folders on Top was only in the menu bar.
        let mut prefs = ListingPrefs::default();
        prefs.folders_first = true;
        let entries = sort_menu(sort, &prefs, &SortKey::ALL);
        assert_eq!(entries.len(), 10);
        assert!(matches!(entries[7], MenuEntry::Separator));
        let items = labels_and_marks(&entries);
        assert_eq!(items[0], ("None".into(), None, false));
        assert_eq!(items[5], ("Date Added".into(), None, false));
        assert_eq!(items[6], ("Size".into(), Some("▼".into()), false));
        assert_eq!(items[7], ("Keep Folders on Top".into(), None, true));
        assert_eq!(items[8], ("Group by Kind".into(), None, false));
        let mut grouped = ListingPrefs::default();
        grouped.group_by_kind = true;
        let none = labels_and_marks(&sort_menu(SortSpec::default(), &grouped, &SortKey::ALL));
        assert_eq!(none[0].1.as_deref(), Some("•"));
        assert!(!none[7].2);
        assert!(none[8].2);
    }

    #[test]
    fn recents_offers_date_last_opened() {
        let folder = crate::pane::TabLocation::local("/tmp");
        assert!(!sort_keys(&folder, &[]).contains(&SortKey::DateLastOpened));
        let keys = sort_keys(&crate::pane::TabLocation::Recents, &[]);
        assert_eq!(keys.last(), Some(&SortKey::DateLastOpened));
        let sort = SortSpec {
            key: SortKey::DateLastOpened,
            direction: SortDirection::Descending,
        };
        let items = labels_and_marks(&sort_menu(sort, &ListingPrefs::default(), &keys));
        assert_eq!(
            items[7],
            ("Date Last Opened".into(), Some("▼".into()), false)
        );
    }

    #[test]
    fn metadata_columns_add_their_sort_keys_and_menu() {
        let folder = crate::pane::TabLocation::local("/tmp");
        let shown = [
            Column::DateCreated,
            Column::DateAdded,
            Column::Duration,
            Column::Tags,
        ];
        let keys = sort_keys(&folder, &shown);
        // Date Created and Date Added are always offered; the others while their column shows.
        assert_eq!(
            &keys[SortKey::ALL.len()..],
            &[SortKey::Duration, SortKey::Tags]
        );
        let items = labels_and_marks(&sort_menu(
            SortSpec::default(),
            &ListingPrefs::default(),
            &keys,
        ));
        assert_eq!(items[7].0, "Duration");
        let menu = labels_and_marks(&columns_menu(&[Column::Pages], &[]));
        let labels: Vec<_> = menu.iter().map(|i| i.0.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Date Created",
                "Date Added",
                "Date Taken",
                "Dimensions",
                "Duration",
                "Pages",
                "Tags",
                "Reset Column Order"
            ]
        );
        let checked: Vec<_> = menu.iter().filter(|i| i.2).map(|i| i.0.as_str()).collect();
        assert_eq!(checked, ["Pages"]);
    }

    #[test]
    fn the_column_order_can_be_reset_once_it_changed() {
        let can_reset = |order: &[String]| match columns_menu(&[], order).pop() {
            Some(MenuEntry::Item(item)) => item.enabled,
            _ => panic!("the menu ends with Reset Column Order"),
        };
        assert!(!can_reset(&[]));
        assert!(can_reset(&["size".into(), "name".into()]));
        // Dragged back by hand: nothing to reset.
        assert!(!can_reset(&["name".into(), "kind".into()]));
    }

    #[test]
    fn view_menu_checks_the_current_view() {
        let items = labels_and_marks(&view_menu(ViewMode::Columns));
        let checked: Vec<_> = items.iter().filter(|i| i.2).map(|i| i.0.as_str()).collect();
        assert_eq!(checked, vec!["as Columns"]);
        // Finder's order, the same as ⌘1–⌘4.
        let labels: Vec<_> = items.iter().map(|i| i.0.as_str()).collect();
        assert_eq!(labels, ["as Icons", "as List", "as Columns", "as Gallery"]);
    }

    #[test]
    fn only_folders_on_this_mac_have_their_own_view() {
        let here = TabLocation::local("/tmp");
        assert_eq!(folder_view_menu(&here, false, false).len(), 1);
        for elsewhere in [TabLocation::Recents, TabLocation::Trash] {
            assert!(folder_view_menu(&elsewhere, false, false).is_empty());
        }
    }

    #[test]
    fn with_every_view_remembered_there_is_only_forget() {
        let here = TabLocation::local("/tmp");
        assert!(folder_view_menu(&here, false, true).is_empty());
        assert_eq!(folder_view_menu(&here, true, true).len(), 1);
    }

    #[test]
    fn package_contents_only_for_packages() {
        let mut app = Entry::synthetic("Tool.app", true);
        assert!(package_menu(&app).is_empty());
        app.is_package = true;
        assert_eq!(package_menu(&app).len(), 1);
    }
}
