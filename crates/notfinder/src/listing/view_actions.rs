//! Workspace-wide commands of the listing views (Group by Kind, Show
//! Package Contents, the toolbar's Sort and view menus) and the menus they
//! build as plain `ui::MenuEntry` data, shown with the shared menu widget
//! (`Workspace::show_menu`) (spec 12 "Sorting", spec 10 "Pane
//! toolbar", spec 40 F23). Registered from `workspace/actions.rs`.

use gpui::{prelude::*, Context, Div, Stateful, Window};
use nf_core::{Entry, SortKey, SortSpec};

use super::ViewMode;
use crate::actions::listing::{ShowPackageContents, ShowSortMenu, ShowViewMenu, ToggleGroupByKind};
use crate::actions::view;
use crate::pane::TabLocation;
use crate::ui::{MenuEntry, MenuItem};
use crate::workspace::Workspace;

/// The sort keys a location offers: Recents adds Date Last Opened
/// (spec 40 F27).
pub fn sort_keys(location: &TabLocation) -> Vec<SortKey> {
    let mut keys = SortKey::ALL.to_vec();
    if matches!(location, TabLocation::Recents) {
        keys.push(SortKey::DateLastOpened);
    }
    keys
}

/// The Sort By menu: the `keys` (the current one marked • or ▲/▼;
/// choosing it again flips the direction), then Group by Kind.
pub fn sort_menu(sort: SortSpec, grouped: bool, keys: &[SortKey]) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = keys
        .iter()
        .map(|&key| {
            let item = match key {
                SortKey::None => MenuItem::new(key.label(), view::SortByNone),
                SortKey::Name => MenuItem::new(key.label(), view::SortByName),
                SortKey::Kind => MenuItem::new(key.label(), view::SortByKind),
                SortKey::DateModified => MenuItem::new(key.label(), view::SortByDateModified),
                SortKey::DateCreated => MenuItem::new(key.label(), view::SortByDateCreated),
                SortKey::Size => MenuItem::new(key.label(), view::SortBySize),
                SortKey::DateLastOpened => MenuItem::new(key.label(), view::SortByDateLastOpened),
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
        MenuItem::new("Group by Kind", ToggleGroupByKind)
            .checked(grouped)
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
                ViewMode::List => MenuItem::new("as List", view::ViewAsList),
                ViewMode::Icons => MenuItem::new("as Icons", view::ViewAsIcons),
                ViewMode::Columns => MenuItem::new("as Columns", view::ViewAsColumns),
                ViewMode::Gallery => MenuItem::new("as Gallery", view::ViewAsGallery),
            };
            item.checked(mode == current).into()
        })
        .collect()
}

/// Item-menu entries for a package ("Show Package Contents", F23); empty
/// for anything else. The context-menu module adds these to the item menu.
pub fn package_menu(entry: &Entry) -> Vec<MenuEntry> {
    if !entry.is_package {
        return Vec::new();
    }
    vec![MenuItem::new(
        "Show Package Contents",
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
            let grouped = crate::prefs::prefs(cx).listing.group_by_kind;
            let entries = sort_menu(listing.sort(), grouped, &sort_keys(listing.location()));
            ws.show_menu(entries, action.position, window, cx);
        }))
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
        let entries = sort_menu(sort, true, &SortKey::ALL);
        assert_eq!(entries.len(), 8);
        assert!(matches!(entries[6], MenuEntry::Separator));
        let items = labels_and_marks(&entries);
        assert_eq!(items[0], ("None".into(), None, false));
        assert_eq!(items[5], ("Size".into(), Some("▼".into()), false));
        assert_eq!(items[6], ("Group by Kind".into(), None, true));
        let none = labels_and_marks(&sort_menu(SortSpec::default(), false, &SortKey::ALL));
        assert_eq!(none[0].1.as_deref(), Some("•"));
        assert!(!none[6].2);
    }

    #[test]
    fn recents_offers_date_last_opened() {
        let folder = crate::pane::TabLocation::local("/tmp");
        assert!(!sort_keys(&folder).contains(&SortKey::DateLastOpened));
        let keys = sort_keys(&crate::pane::TabLocation::Recents);
        assert_eq!(keys.last(), Some(&SortKey::DateLastOpened));
        let sort = SortSpec {
            key: SortKey::DateLastOpened,
            direction: SortDirection::Descending,
        };
        let items = labels_and_marks(&sort_menu(sort, false, &keys));
        assert_eq!(
            items[6],
            ("Date Last Opened".into(), Some("▼".into()), false)
        );
    }

    #[test]
    fn view_menu_checks_the_current_view() {
        let items = labels_and_marks(&view_menu(ViewMode::Columns));
        let checked: Vec<_> = items.iter().filter(|i| i.2).map(|i| i.0.as_str()).collect();
        assert_eq!(checked, vec!["as Columns"]);
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn package_contents_only_for_packages() {
        let mut app = Entry::synthetic("Tool.app", true);
        assert!(package_menu(&app).is_empty());
        app.is_package = true;
        assert_eq!(package_menu(&app).len(), 1);
    }
}
