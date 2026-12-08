//! The file-area context menus on local tabs (spec 21): the item menu and
//! the background menu, built once when the menu opens and shown with the
//! shared menu widget (`ui::menu`).
//!
//! Other areas add their entries through [`MenuExtras`] (cloud, bookmarks,
//! groups). Entries for features not built yet (Quick Look, Get Info, Show
//! Package Contents, scripts, Quick Actions, Services) are marked "SPOT"
//! below: add them when their actions exist.

use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, Pixels, Point, Window};

use super::overlays::Placement;
use super::Workspace;
use crate::actions::file_ops::{Command, FileCommand};
use crate::pane::Pane;
use crate::ui::menu::ContextMenu;
use crate::ui::{MenuEntry, MenuItem};
use nf_macos::open_with::AppChoice;

/// Everything the menus depend on, gathered when the menu opens.
pub struct MenuFacts {
    pub targets: Vec<PathBuf>,
    /// The single target is a folder (not a package).
    pub single_folder: bool,
    /// The single target is an archive Extract Here understands.
    pub single_archive: bool,
    /// The pane's folder.
    pub folder: PathBuf,
    /// Files on the pasteboard.
    pub pasteboard_files: usize,
    /// Apps for Open With (single target), already sorted.
    pub open_with: Vec<AppChoice>,
    /// The other pane's folder in split view.
    pub other_pane: Option<PathBuf>,
    /// "Return opens items" is on (no ↩ hint on Rename).
    pub return_opens_items: bool,
    /// Where the menu opens (for Share).
    pub anchor: (f32, f32),
}

/// Entries other areas contribute, built when the menu opens.
#[derive(Default)]
pub struct MenuExtras {
    /// Cloud entries for a single target (spec 23): Sync Now, Download,
    /// Free Up Space; or the background menu's "Sync Now with …".
    pub cloud: Vec<MenuEntry>,
    /// Sidebar entries for a single target: Add to Bookmarks / Remove
    /// Bookmark, Add to Group ›.
    pub sidebar: Vec<MenuEntry>,
    /// Search entries for the background menu (spec 40 F14, F22): Save
    /// Search / Forget This Saved Search, Show / Hide Files in Subfolders.
    pub search: Vec<MenuEntry>,
}

fn n_items(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        one.to_string()
    } else {
        many.replace("{n}", &n.to_string())
    }
}

fn command(facts: &MenuFacts, command: Command) -> FileCommand {
    FileCommand {
        command,
        targets: facts.targets.clone(),
        anchor: Some(facts.anchor),
    }
}

fn item(label: impl Into<gpui::SharedString>, facts: &MenuFacts, cmd: Command) -> MenuEntry {
    MenuEntry::Item(MenuItem::new(label, command(facts, cmd)))
}

/// Finder label colours in menu order: (name, label number, colour).
const TAGS: [(&str, u8, u32); 7] = [
    ("Red", 6, 0xFF3B30),
    ("Orange", 7, 0xFF9500),
    ("Yellow", 5, 0xFFCC00),
    ("Green", 2, 0x34C759),
    ("Blue", 4, 0x007AFF),
    ("Purple", 3, 0xAF52DE),
    ("Gray", 1, 0x8E8E93),
];

fn folder_label(path: &std::path::Path) -> String {
    nf_core::entry::display_name(path)
}

/// The item menu (spec 21 "Item menu on a local tab").
pub fn item_menu(facts: &MenuFacts, extras: MenuExtras) -> Vec<MenuEntry> {
    let n = facts.targets.len();
    let single = n == 1;
    let mut out = Vec::new();

    // Group 1: open / look.
    out.push(item(
        n_items(n, "Open", "Open {n} Items"),
        facts,
        Command::Open,
    ));
    if single {
        let apps: Vec<MenuEntry> = if facts.open_with.is_empty() {
            vec![MenuEntry::Item(
                MenuItem::new("No applications", gpui::NoAction).enabled(false),
            )]
        } else {
            facts
                .open_with
                .iter()
                .map(|app| {
                    let label = if app.is_default {
                        format!("{} (default)", app.name)
                    } else {
                        app.name.clone()
                    };
                    item(label, facts, Command::OpenWith(app.path.clone()))
                })
                .collect()
        };
        out.push(MenuEntry::submenu("Open With", apps));
    }
    // SPOT (PREVIEW): "Quick Look" / "Quick Look N Items", hint = Quick Look key.
    out.push(MenuEntry::Separator);

    // Group 2: cloud, type-specific, scripts.
    out.extend(extras.cloud);
    if single && facts.single_archive {
        out.push(item("Extract Here", facts, Command::ExtractHere));
    }
    // SPOT (VIEWS/PREVIEW): "Show Package Contents" for app bundles.
    // SPOT (later): user scripts.
    out.push(MenuEntry::Separator);

    // Group 3: clipboard.
    out.push(item(
        n_items(n, "Copy", "Copy {n} Items"),
        facts,
        Command::Copy,
    ));
    out.push(item(
        n_items(n, "Copy Path", "Copy Paths"),
        facts,
        Command::CopyPath,
    ));
    if single && facts.single_folder && facts.pasteboard_files > 0 {
        out.push(item(
            n_items(
                facts.pasteboard_files,
                "Paste 1 Item Into Folder",
                "Paste {n} Items Into Folder",
            ),
            facts,
            Command::PasteInto(facts.targets[0].clone()),
        ));
    }
    out.push(MenuEntry::Separator);

    // Group 4: file operations.
    if single {
        let mut rename = MenuItem::new("Rename", command(facts, Command::Rename));
        if !facts.return_opens_items {
            rename = rename.hint("↩");
        }
        out.push(MenuEntry::Item(rename));
    }
    out.push(item(
        n_items(n, "Duplicate", "Duplicate {n} Items"),
        facts,
        Command::Duplicate,
    ));
    if single {
        out.push(item("Make Alias", facts, Command::MakeAlias));
    }
    let symlinks = match (&facts.other_pane, n) {
        (Some(_), 1) => "Make Symlink in Other Pane".to_string(),
        (Some(_), _) => format!("Make {n} Symlinks in Other Pane"),
        (None, 1) => "Make Symlink".to_string(),
        (None, _) => format!("Make {n} Symlinks"),
    };
    out.push(item(symlinks, facts, Command::MakeSymlinks));
    out.push(item(
        n_items(n, "Compress", "Compress {n} Items"),
        facts,
        Command::Compress,
    ));
    out.push(item("Share…", facts, Command::Share));
    if single {
        // SPOT (PREVIEW): "Get Info" (spec 29).
    } else {
        out.push(item(
            format!("Rename {n} Items…"),
            facts,
            Command::BatchRename,
        ));
    }
    if let Some(other) = &facts.other_pane {
        let name = folder_label(other);
        out.push(item(
            format!("Copy to “{name}”"),
            facts,
            Command::CopyToOtherPane,
        ));
        out.push(item(
            format!("Move to “{name}”"),
            facts,
            Command::MoveToOtherPane,
        ));
    }
    if single {
        out.push(item("Reveal in Finder", facts, Command::RevealInFinder));
        out.extend(extras.sidebar);
    }
    out.push(MenuEntry::Separator);

    // Group 5: tags and actions.
    let mut tags = vec![item("None", facts, Command::Tag(0))];
    tags.extend(TAGS.iter().map(|(name, label, rgb)| {
        MenuEntry::Item(MenuItem::new(*name, command(facts, Command::Tag(*label))).dot(*rgb))
    }));
    out.push(MenuEntry::submenu("Tags", tags));
    // SPOT (later): Quick Actions ›, Services ›.
    out.push(MenuEntry::Separator);

    // Group 6: destructive.
    out.push(MenuEntry::Item(
        MenuItem::new(
            n_items(n, "Move to Trash", "Move {n} Items to Trash"),
            command(facts, Command::MoveToTrash),
        )
        .destructive()
        .hint("⌦"),
    ));
    out.push(MenuEntry::Separator);

    // Group 7: always last.
    out.extend(new_items(facts));
    out
}

fn new_items(facts: &MenuFacts) -> [MenuEntry; 2] {
    [
        item("New Folder", facts, Command::NewFolder),
        item("New File", facts, Command::NewFile),
    ]
}

/// The background menu (spec 21 "Background menu on a local tab").
pub fn background_menu(facts: &MenuFacts, extras: MenuExtras) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    if facts.pasteboard_files > 0 {
        out.push(item(
            n_items(facts.pasteboard_files, "Paste 1 Item", "Paste {n} Items"),
            facts,
            Command::PasteInto(facts.folder.clone()),
        ));
        out.push(MenuEntry::Separator);
    }
    if !extras.cloud.is_empty() {
        out.extend(extras.cloud);
        out.push(MenuEntry::Separator);
    }
    out.extend(new_items(facts));
    if !extras.search.is_empty() {
        out.push(MenuEntry::Separator);
        out.extend(extras.search);
    }
    out
}

impl Workspace {
    /// A right-click in `pane` (spec 21): cancel any rename, work out the
    /// targets, gather what the menu needs off the main thread, then show
    /// it at the pointer.
    pub(super) fn show_file_menu(
        &mut self,
        pane: &Entity<Pane>,
        position: Point<Pixels>,
        item: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(listing) = pane.read(cx).active_listing(cx) else {
            return;
        };
        if matches!(
            listing.read(cx).location(),
            crate::pane::TabLocation::Remote(_)
        ) {
            return crate::remote::show_menu(self, pane, position, item, window, cx);
        }
        listing.update(cx, |l, cx| l.cancel_rename(cx));
        let (folder, targets, menu_target, single_folder) = {
            let l = listing.read(cx);
            let Some(folder) = l.location().local_path().map(|p| p.to_path_buf()) else {
                return; // Remote tabs have their own menu (above).
            };
            match item.and_then(|ix| l.entry(ix).map(|e| (ix, e))) {
                Some((ix, entry)) if l.selection().is_selected(ix) => {
                    let mut paths: Vec<PathBuf> = l
                        .selected_entries()
                        .iter()
                        .map(|e| e.path.clone())
                        .collect();
                    paths.sort();
                    let single_folder = paths.len() == 1 && entry.is_navigable_dir();
                    (folder, paths, None, single_folder)
                }
                Some((ix, entry)) => (
                    folder,
                    vec![entry.path.clone()],
                    Some(ix),
                    entry.is_navigable_dir(),
                ),
                None => (folder, Vec::new(), None, false),
            }
        };
        listing.update(cx, |l, cx| l.set_menu_target(menu_target, cx));
        let facts_base = MenuFacts {
            single_archive: targets.len() == 1
                && nf_core::ops::archive::archive_kind(&nf_core::entry::display_name(&targets[0]))
                    .is_some(),
            targets,
            single_folder,
            folder,
            pasteboard_files: 0,
            open_with: Vec::new(),
            other_pane: self.other_pane_folder(cx),
            return_opens_items: crate::prefs::prefs(cx).explorer.return_opens_items,
            anchor: (f32::from(position.x), f32::from(position.y)),
        };
        let lookup_target = (facts_base.targets.len() == 1).then(|| facts_base.targets[0].clone());
        let gather = cx.background_executor().spawn(async move {
            let apps = lookup_target
                .map(|path| {
                    nf_macos::open_with::apps_for(&path, || {
                        nf_core::text_sniff::looks_like_text(&path)
                    })
                })
                .unwrap_or_default();
            (apps, nf_macos::pasteboard::read_files().len())
        });
        cx.spawn_in(window, async move |this, cx| {
            let (open_with, pasteboard_files) = gather.await;
            this.update_in(cx, |ws, window, cx| {
                let facts = MenuFacts {
                    open_with,
                    pasteboard_files,
                    ..facts_base
                };
                let entries = if facts.targets.is_empty() {
                    let extras = MenuExtras {
                        cloud: crate::cloud::background_entries(&facts.folder, cx),
                        sidebar: Vec::new(),
                        search: crate::search::menu::background_menu_entries(listing.read(cx), cx),
                    };
                    background_menu(&facts, extras)
                } else {
                    let extras = match facts.targets.as_slice() {
                        [one] => MenuExtras {
                            cloud: crate::cloud::menu_entries(one, single_folder, cx),
                            sidebar: crate::sidebar::menus::item_entries(one, cx),
                            search: Vec::new(),
                        },
                        _ => MenuExtras::default(),
                    };
                    item_menu(&facts, extras)
                };
                let clear = listing.downgrade();
                let menu = cx.new(|cx| {
                    ContextMenu::new(entries, position, cx).on_dismiss(move |cx| {
                        clear.update(cx, |l, cx| l.set_menu_target(None, cx)).ok();
                    })
                });
                ws.show_overlay(menu, Placement::At(Point::default()), window, cx);
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(targets: &[&str]) -> MenuFacts {
        MenuFacts {
            targets: targets.iter().map(PathBuf::from).collect(),
            single_folder: false,
            single_archive: false,
            folder: PathBuf::from("/d"),
            pasteboard_files: 0,
            open_with: Vec::new(),
            other_pane: None,
            return_opens_items: false,
            anchor: (0., 0.),
        }
    }

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        crate::ui::menu_model::tidy(
            entries
                .iter()
                .map(|e| match e {
                    MenuEntry::Item(i) => MenuEntry::Header(i.label.clone()),
                    MenuEntry::Submenu { label, .. } => {
                        MenuEntry::Header(format!("{label} ›").into())
                    }
                    MenuEntry::Separator => MenuEntry::Separator,
                    MenuEntry::Header(h) => MenuEntry::Header(h.clone()),
                })
                .collect(),
        )
        .iter()
        .map(|e| match e {
            MenuEntry::Header(h) => h.to_string(),
            _ => "—".to_string(),
        })
        .collect()
    }

    #[test]
    fn single_item_menu() {
        let l = labels(&item_menu(&facts(&["/d/a.txt"]), MenuExtras::default()));
        assert_eq!(
            l,
            [
                "Open",
                "Open With ›",
                "—",
                "Copy",
                "Copy Path",
                "—",
                "Rename",
                "Duplicate",
                "Make Alias",
                "Make Symlink",
                "Compress",
                "Share…",
                "Reveal in Finder",
                "—",
                "Tags ›",
                "—",
                "Move to Trash",
                "—",
                "New Folder",
                "New File"
            ]
        );
    }

    #[test]
    fn multi_item_menu_in_split_view() {
        let mut f = facts(&["/d/a", "/d/b", "/d/c"]);
        f.other_pane = Some(PathBuf::from("/e/Projects"));
        let l = labels(&item_menu(&f, MenuExtras::default()));
        for expected in [
            "Open 3 Items",
            "Copy 3 Items",
            "Copy Paths",
            "Duplicate 3 Items",
            "Make 3 Symlinks in Other Pane",
            "Compress 3 Items",
            "Rename 3 Items…",
            "Copy to “Projects”",
            "Move to “Projects”",
            "Move 3 Items to Trash",
        ] {
            assert!(
                l.contains(&expected.to_string()),
                "missing {expected}: {l:?}"
            );
        }
        assert!(!l.contains(&"Rename".to_string()));
        assert!(!l.contains(&"Open With ›".to_string()));
    }

    #[test]
    fn background_menu_offers_paste() {
        let mut f = facts(&[]);
        assert_eq!(
            labels(&background_menu(&f, MenuExtras::default())),
            ["New Folder", "New File"]
        );
        f.pasteboard_files = 2;
        assert_eq!(
            labels(&background_menu(&f, MenuExtras::default())),
            ["Paste 2 Items", "—", "New Folder", "New File"]
        );
    }

    #[test]
    fn paste_into_a_folder() {
        let mut f = facts(&["/d/folder"]);
        f.single_folder = true;
        f.pasteboard_files = 1;
        assert!(labels(&item_menu(&f, MenuExtras::default()))
            .contains(&"Paste 1 Item Into Folder".to_string()));
    }
}
