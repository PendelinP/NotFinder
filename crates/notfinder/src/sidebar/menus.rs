//! Sidebar menu contents as data (spec 21 "Sidebar menus", spec 13,
//! spec 40 F25). The shared menu widget renders them and dispatches the
//! chosen action (handlers in `sidebar/actions.rs`).
//!
//! * [`entries`]: the menu for a right-clicked sidebar target; the sidebar
//!   emits `SidebarEvent::ContextMenu` only when it isn't empty.
//! * [`item_entries`]: what the listing's item menu adds for one file or
//!   folder: Add to Bookmarks / Remove Bookmark and Add to Group ›.

use std::path::{Path, PathBuf};

use gpui::App;

use super::store::{self, Groups};
use super::SidebarTarget;
use crate::actions::sidebar as act;
use crate::ui::{MenuEntry, MenuItem};

/// The right-click menu for `target`.
pub fn entries(target: &SidebarTarget, cx: &App) -> Vec<MenuEntry> {
    match target {
        SidebarTarget::EmptySpace => {
            empty_space_entries(crate::prefs::prefs(cx).sidebar.groups_enabled)
        }
        SidebarTarget::Favorite { id, path } => favorite_entries(id, path),
        SidebarTarget::Recents => recents_entries(),
        SidebarTarget::DiskUsage => disk_usage_entries(),
        SidebarTarget::Bookmark(path) => {
            let marks = &store::store(cx).bookmarks;
            match marks.position(path) {
                Some(index) => bookmark_entries(path, index, marks.paths.len()),
                None => Vec::new(),
            }
        }
        SidebarTarget::GroupHeader(name) => group_header_entries(name),
        SidebarTarget::GroupMember { group, path } => vec![MenuEntry::item(
            "Remove from Group",
            act::RemoveFromGroup {
                group: group.clone(),
                path: path.clone(),
            },
        )],
        SidebarTarget::Volume { name, path } => volume_entries(name, path),
        SidebarTarget::Extra(id) => super::extra::extra_menu(cx, id),
    }
}

pub fn empty_space_entries(groups_enabled: bool) -> Vec<MenuEntry> {
    if groups_enabled {
        vec![MenuEntry::item("New Group", act::NewGroup)]
    } else {
        Vec::new()
    }
}

pub fn favorite_entries(id: &str, path: &Path) -> Vec<MenuEntry> {
    vec![
        MenuEntry::item(
            "Open",
            act::OpenSidebarLocation {
                path: path.to_path_buf(),
            },
        ),
        MenuEntry::item("Remove from Favorites", act::HideFavorite { id: id.into() }),
    ]
}

/// The Disk Usage row (F28): Open, Remove from Favorites.
pub fn disk_usage_entries() -> Vec<MenuEntry> {
    vec![
        MenuEntry::item("Open", crate::actions::navigation::GoDiskUsage),
        MenuEntry::item(
            "Remove from Favorites",
            act::HideFavorite {
                id: super::DISK_USAGE_ID.into(),
            },
        ),
    ]
}

/// The Recents row (F27): Open, Remove from Favorites.
pub fn recents_entries() -> Vec<MenuEntry> {
    vec![
        MenuEntry::item("Open", crate::actions::navigation::GoRecents),
        MenuEntry::item(
            "Remove from Favorites",
            act::HideFavorite {
                id: super::RECENTS_ID.into(),
            },
        ),
    ]
}

/// Move Up (unless first), Move Down (unless last), a separator when
/// there is more than one bookmark, Remove Bookmark.
pub fn bookmark_entries(path: &Path, index: usize, len: usize) -> Vec<MenuEntry> {
    let path = path.to_path_buf();
    let mut out = Vec::new();
    if index > 0 {
        out.push(MenuEntry::item(
            "Move Up",
            act::MoveBookmark {
                path: path.clone(),
                delta: -1,
            },
        ));
    }
    if index + 1 < len {
        out.push(MenuEntry::item(
            "Move Down",
            act::MoveBookmark {
                path: path.clone(),
                delta: 1,
            },
        ));
    }
    if len > 1 {
        out.push(MenuEntry::Separator);
    }
    out.push(MenuEntry::item(
        "Remove Bookmark",
        act::RemoveBookmark { path },
    ));
    out
}

pub fn group_header_entries(name: &str) -> Vec<MenuEntry> {
    vec![
        MenuEntry::item("New Group", act::NewGroup),
        MenuEntry::Separator,
        MenuEntry::item("Delete Group", act::DeleteGroup { name: name.into() }),
    ]
}

/// A volume: Open, Show Disk Usage (spec 40 F28), Find Duplicates (F29),
/// and Eject unless it is the startup disk.
pub fn volume_entries(name: &str, path: &Path) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::item(
            "Open",
            act::OpenSidebarLocation {
                path: path.to_path_buf(),
            },
        ),
        MenuEntry::item(
            "Show Disk Usage",
            crate::actions::disk_usage::ShowDiskUsage {
                path: path.to_path_buf(),
            },
        ),
        MenuEntry::item(
            "Find Duplicates",
            crate::actions::duplicates::FindDuplicates {
                path: path.to_path_buf(),
            },
        ),
    ];
    if path != Path::new("/") {
        entries.push(MenuEntry::Separator);
        entries.push(
            MenuItem::new(
                "Eject",
                act::EjectVolume {
                    name: name.into(),
                    path: path.to_path_buf(),
                },
            )
            .destructive()
            .into(),
        );
    }
    entries
}

/// The sidebar part of the listing's item menu for a single local item
/// (spec 21 group 4): Add to Bookmarks or Remove Bookmark, and, with
/// groups on and at least one group, Add to Group › with a check mark on
/// the groups that already contain it.
pub fn item_entries(path: &Path, cx: &App) -> Vec<MenuEntry> {
    let store = store::store(cx);
    let groups = crate::prefs::prefs(cx)
        .sidebar
        .groups_enabled
        .then_some(&store.groups);
    item_entries_for(path, store.bookmarks.contains(path), groups)
}

pub fn item_entries_for(path: &Path, bookmarked: bool, groups: Option<&Groups>) -> Vec<MenuEntry> {
    let path: PathBuf = path.to_path_buf();
    let mut out = vec![if bookmarked {
        MenuEntry::item(
            "Remove Bookmark",
            act::RemoveBookmark { path: path.clone() },
        )
    } else {
        MenuEntry::item("Add to Bookmarks", act::AddBookmark { path: path.clone() })
    }];
    if let Some(groups) = groups.filter(|g| !g.groups.is_empty()) {
        let rows = groups
            .groups
            .iter()
            .map(|group| {
                MenuItem::new(
                    group.name.clone(),
                    act::AddToGroup {
                        group: group.name.clone(),
                        path: path.clone(),
                    },
                )
                .checked(groups.contains(&group.name, &path))
                .into()
            })
            .collect();
        out.push(MenuEntry::submenu("Add to Group", rows));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => {
                    format!("{}{}", item.label, if item.checked { " ✓" } else { "" })
                }
                MenuEntry::Separator => "—".into(),
                MenuEntry::Header(text) => text.to_string(),
                MenuEntry::Submenu { label, entries } => {
                    format!("{label} › [{}]", labels(entries).join(", "))
                }
            })
            .collect()
    }

    #[test]
    fn bookmark_menus() {
        let p = Path::new("/a");
        assert_eq!(labels(&bookmark_entries(p, 0, 1)), vec!["Remove Bookmark"]);
        assert_eq!(
            labels(&bookmark_entries(p, 0, 3)),
            vec!["Move Down", "—", "Remove Bookmark"]
        );
        assert_eq!(
            labels(&bookmark_entries(p, 1, 3)),
            vec!["Move Up", "Move Down", "—", "Remove Bookmark"]
        );
        assert_eq!(
            labels(&bookmark_entries(p, 2, 3)),
            vec!["Move Up", "—", "Remove Bookmark"]
        );
    }

    #[test]
    fn other_menus() {
        assert!(empty_space_entries(false).is_empty());
        assert_eq!(labels(&empty_space_entries(true)), vec!["New Group"]);
        assert_eq!(
            labels(&group_header_entries("Work")),
            vec!["New Group", "—", "Delete Group"]
        );
        assert_eq!(
            labels(&volume_entries("USB", Path::new("/Volumes/USB"))),
            vec!["Open", "Show Disk Usage", "Find Duplicates", "—", "Eject"]
        );
        assert_eq!(
            labels(&volume_entries("Macintosh HD", Path::new("/"))),
            vec!["Open", "Show Disk Usage", "Find Duplicates"]
        );
        assert_eq!(
            labels(&disk_usage_entries()),
            vec!["Open", "Remove from Favorites"]
        );
        assert_eq!(
            labels(&recents_entries()),
            vec!["Open", "Remove from Favorites"]
        );
        assert_eq!(
            labels(&favorite_entries("music", Path::new("/Users/me/Music"))),
            vec!["Open", "Remove from Favorites"]
        );
    }

    #[test]
    fn item_menu() {
        let p = Path::new("/a");
        assert_eq!(
            labels(&item_entries_for(p, false, None)),
            vec!["Add to Bookmarks"]
        );
        assert_eq!(
            labels(&item_entries_for(p, true, None)),
            vec!["Remove Bookmark"]
        );
        let mut groups = Groups::default();
        assert_eq!(item_entries_for(p, false, Some(&groups)).len(), 1);
        groups.create("Work");
        groups.create("Home");
        groups.add_member("Home", p.to_path_buf());
        assert_eq!(
            labels(&item_entries_for(p, false, Some(&groups))),
            vec!["Add to Bookmarks", "Add to Group › [Work, Home ✓]"]
        );
    }
}
