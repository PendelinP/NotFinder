//! The file-area context menus on local tabs, flat view and search results
//! (spec 21, spec 40 F19, F22): the item menu and the background menu,
//! built once when the menu opens and shown with the shared menu widget
//! (`ui::menu`).
//!
//! Other areas add their entries through [`MenuExtras`] (cloud, bookmarks,
//! groups, Show Package Contents, script actions, Quick Actions and
//! Services). Remote tabs have their own menus (`remote::show_menu`), as
//! have items in the Trash (`trash_menu.rs`).

use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, Pixels, Point, Window};
use nf_i18n::{tf, tr};

use super::overlays::Placement;
use super::Workspace;
use crate::actions::file_ops::{self as fa, Command, FileCommand};
use crate::listing::view_actions::folder_view_menu;
use crate::pane::{Pane, TabLocation};
use crate::tags::TagFacts;
use crate::ui::menu::ContextMenu;
use crate::ui::{MenuEntry, MenuItem};
use nf_core::tags::MAX_OWN_TAGS;
use nf_macos::open_with::AppChoice;

/// Everything the menus depend on, gathered when the menu opens.
pub struct MenuFacts {
    pub targets: Vec<PathBuf>,
    /// The single target is a folder (not a package).
    pub single_folder: bool,
    /// The single target is an archive Extract Here understands.
    pub single_archive: bool,
    /// The pane's folder; `None` in a search-results tab, where paste and
    /// new items are refused with a notice (spec 40 F19).
    pub folder: Option<PathBuf>,
    /// The current Quick Look, Get Info and Add to Drop Stack keys, shown
    /// as hints.
    pub quick_look_key: Option<String>,
    pub get_info_key: Option<String>,
    pub drop_stack_key: Option<String>,
    /// Files on the pasteboard.
    pub pasteboard_files: usize,
    /// Apps for Open With (single target), already sorted.
    pub open_with: Vec<AppChoice>,
    /// The other pane's folder in split view.
    pub other_pane: Option<PathBuf>,
    /// "Return opens items" is on (no ↩ hint on Rename).
    pub return_opens_items: bool,
    /// The tags to choose from and those the targets have.
    pub tags: TagFacts,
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
    /// Type-specific entries of the views for a single target: Show
    /// Package Contents (spec 40 F23); or the background menu's Remember /
    /// Forget This Folder's View (F41).
    pub views: Vec<MenuEntry>,
    /// The user's script actions that apply to the targets (spec 26).
    pub scripts: Vec<MenuEntry>,
    /// Quick Actions › and Services › for a single target (spec 26).
    pub actions: Vec<MenuEntry>,
}

pub(super) fn n_items(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        one.to_string()
    } else {
        many.replace("{n}", &n.to_string())
    }
}

pub(super) fn command(facts: &MenuFacts, command: Command) -> FileCommand {
    FileCommand {
        command,
        targets: facts.targets.clone(),
        anchor: Some(facts.anchor),
    }
}

pub(super) fn item(
    label: impl Into<gpui::SharedString>,
    facts: &MenuFacts,
    cmd: Command,
) -> MenuEntry {
    MenuEntry::Item(MenuItem::new(label, command(facts, cmd)))
}

pub(super) fn folder_label(path: &std::path::Path) -> String {
    nf_core::entry::display_name(path)
}

/// "Open in New Tab" for a single folder; for a single file listed away
/// from its folder (search results, Recents, flat view), "Open Enclosing
/// Folder in New Tab", which selects the file there.
pub(super) fn open_in_new_tab(facts: &MenuFacts) -> Option<MenuEntry> {
    let [target] = facts.targets.as_slice() else {
        return None;
    };
    if facts.single_folder {
        let action = crate::actions::tabs::OpenInNewTab {
            path: target.clone(),
            reveal: None,
        };
        return Some(MenuEntry::item(tr("Open in New Tab"), action));
    }
    let parent = target.parent()?;
    if facts.folder.as_deref() == Some(parent) {
        return None;
    }
    let action = crate::actions::tabs::OpenInNewTab {
        path: parent.to_path_buf(),
        reveal: target.file_name().map(|n| n.to_string_lossy().into_owned()),
    };
    Some(MenuEntry::item(
        tr("Open Enclosing Folder in New Tab"),
        action,
    ))
}

/// "Open in New Window" for a single folder.
pub(super) fn open_in_new_window(facts: &MenuFacts) -> Option<MenuEntry> {
    let [target] = facts.targets.as_slice() else {
        return None;
    };
    facts.single_folder.then(|| {
        let location = TabLocation::Local(target.clone());
        MenuEntry::item(
            tr("Open in New Window"),
            crate::actions::tabs::OpenInNewWindow { location },
        )
    })
}

/// The first group of the item menus: Open, `new_tab` (Open in New Tab),
/// Open in New Window, Open With ›, Quick Look.
pub(super) fn open_entries(facts: &MenuFacts, new_tab: Option<MenuEntry>) -> Vec<MenuEntry> {
    let n = facts.targets.len();
    let mut out = vec![item(
        n_items(n, tr("Open"), tr("Open {n} Items")),
        facts,
        Command::Open,
    )];
    out.extend(new_tab);
    out.extend(open_in_new_window(facts));
    if n == 1 {
        let apps: Vec<MenuEntry> = if facts.open_with.is_empty() {
            vec![MenuEntry::Item(
                MenuItem::new(tr("No applications"), gpui::NoAction).enabled(false),
            )]
        } else {
            facts
                .open_with
                .iter()
                .map(|app| {
                    let label = if app.is_default {
                        tf!("{} (default)", app.name)
                    } else {
                        app.name.clone()
                    };
                    item(label, facts, Command::OpenWith(app.path.clone()))
                })
                .collect()
        };
        out.push(MenuEntry::submenu(tr("Open With"), apps));
    }
    let mut quick_look = MenuItem::new(
        n_items(n, tr("Quick Look"), tr("Quick Look {n} Items")),
        command(facts, Command::QuickLook),
    );
    if let Some(key) = &facts.quick_look_key {
        quick_look = quick_look.hint(key.clone());
    }
    out.push(MenuEntry::Item(quick_look));
    out
}

/// The item menu (spec 21 "Item menu on a local tab").
pub fn item_menu(facts: &MenuFacts, extras: MenuExtras) -> Vec<MenuEntry> {
    let n = facts.targets.len();
    let single = n == 1;

    // Group 1: open / look.
    let mut out = open_entries(facts, open_in_new_tab(facts));
    out.push(MenuEntry::Separator);

    // Group 2: cloud, type-specific, scripts.
    out.extend(extras.cloud);
    if single && facts.single_archive {
        out.push(item(tr("Extract Here"), facts, Command::ExtractHere));
    }
    out.extend(extras.views);
    if single && facts.single_folder {
        out.push(MenuEntry::item(
            tr("Show Disk Usage"),
            crate::actions::disk_usage::ShowDiskUsage {
                path: facts.targets[0].clone(),
            },
        ));
        out.push(MenuEntry::item(
            tr("Find Duplicates"),
            crate::actions::duplicates::FindDuplicates {
                path: facts.targets[0].clone(),
            },
        ));
    }
    out.extend(extras.scripts);
    out.push(MenuEntry::Separator);

    // Group 3: clipboard.
    out.push(item(
        n_items(n, tr("Copy"), tr("Copy {n} Items")),
        facts,
        Command::Copy,
    ));
    let mut stack = MenuItem::new(
        n_items(
            n,
            tr("Add to Drop Stack"),
            tr("Add {n} Items to Drop Stack"),
        ),
        command(facts, Command::AddToDropStack),
    );
    if let Some(key) = &facts.drop_stack_key {
        stack = stack.hint(key.clone());
    }
    out.push(MenuEntry::Item(stack));
    out.push(item(
        n_items(n, tr("Copy Path"), tr("Copy Paths")),
        facts,
        Command::CopyPath,
    ));
    if single && facts.single_folder && facts.pasteboard_files > 0 {
        out.push(item(
            n_items(
                facts.pasteboard_files,
                tr("Paste 1 Item Into Folder"),
                tr("Paste {n} Items Into Folder"),
            ),
            facts,
            Command::PasteInto(facts.targets[0].clone()),
        ));
    }
    out.push(MenuEntry::Separator);

    // Group 4: file operations.
    if single {
        let mut rename = MenuItem::new(tr("Rename"), command(facts, Command::Rename));
        if !facts.return_opens_items {
            rename = rename.hint("↩");
        }
        out.push(MenuEntry::Item(rename));
    }
    out.push(item(
        n_items(n, tr("Duplicate"), tr("Duplicate {n} Items")),
        facts,
        Command::Duplicate,
    ));
    if single {
        out.push(item(tr("Make Alias"), facts, Command::MakeAlias));
    }
    let symlinks = match (&facts.other_pane, n) {
        (Some(_), 1) => tr("Make Symlink in Other Pane").to_string(),
        (Some(_), _) => tf!("Make {n} Symlinks in Other Pane"),
        (None, 1) => tr("Make Symlink").to_string(),
        (None, _) => tf!("Make {n} Symlinks"),
    };
    out.push(item(symlinks, facts, Command::MakeSymlinks));
    out.push(item(
        n_items(n, tr("Compress"), tr("Compress {n} Items")),
        facts,
        Command::Compress,
    ));
    out.push(item(tr("Share…"), facts, Command::Share));
    if single {
        let mut info = MenuItem::new(tr("Get Info"), command(facts, Command::GetInfo));
        if let Some(key) = &facts.get_info_key {
            info = info.hint(key.clone());
        }
        out.push(MenuEntry::Item(info));
    } else {
        out.push(item(tf!("Rename {n} Items…"), facts, Command::BatchRename));
    }
    if let Some(other) = &facts.other_pane {
        let name = folder_label(other);
        out.push(item(
            tf!("Copy to “{name}”"),
            facts,
            Command::CopyToOtherPane,
        ));
        out.push(item(
            tf!("Move to “{name}”"),
            facts,
            Command::MoveToOtherPane,
        ));
    }
    if single {
        out.push(item(tr("Reveal in Finder"), facts, Command::RevealInFinder));
        out.extend(extras.sidebar);
    }
    out.push(MenuEntry::Separator);

    // Group 5: tags and actions.
    out.push(super::file_ops_tags::menu(facts));
    out.extend(extras.actions);
    out.push(MenuEntry::Separator);

    // Group 6: destructive.
    out.push(MenuEntry::Item(
        MenuItem::new(
            n_items(n, tr("Move to Trash"), tr("Move {n} Items to Trash")),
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

/// New Folder / New File. Without a folder (search results) they run the
/// keyboard commands, which refuse with the results notice.
fn new_items(facts: &MenuFacts) -> [MenuEntry; 2] {
    match facts.folder {
        Some(_) => [
            item(tr("New Folder"), facts, Command::NewFolder),
            item(tr("New File"), facts, Command::NewFile),
        ],
        None => [
            MenuEntry::item(tr("New Folder"), fa::NewFolder),
            MenuEntry::item(tr("New File"), fa::NewFile),
        ],
    }
}

/// The background menu (spec 21 "Background menu on a local tab").
pub fn background_menu(facts: &MenuFacts, extras: MenuExtras) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    if facts.pasteboard_files > 0 {
        let label = n_items(
            facts.pasteboard_files,
            tr("Paste 1 Item"),
            tr("Paste {n} Items"),
        );
        out.push(match &facts.folder {
            Some(folder) => item(label, facts, Command::PasteInto(folder.clone())),
            // Search results: ⌘V's command, refused with its notice.
            None => MenuEntry::item(label, fa::PasteFiles),
        });
        out.push(MenuEntry::Separator);
    }
    if !extras.cloud.is_empty() {
        out.extend(extras.cloud);
        out.push(MenuEntry::Separator);
    }
    out.extend(new_items(facts));
    if !extras.search.is_empty() || !extras.views.is_empty() {
        out.push(MenuEntry::Separator);
        out.extend(extras.search);
        out.extend(extras.views);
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
        let (folder, targets, menu_target, single) = {
            let l = listing.read(cx);
            // Column view: new items and pastes go to the focused column.
            let folder = match l.location() {
                TabLocation::Local(path) => Some(l.target_folder().unwrap_or(path.clone())),
                // Results, Recents and the Trash aren't a folder: paste and
                // new items are refused.
                TabLocation::SearchResults(_) | TabLocation::Recents | TabLocation::Trash => None,
                _ => return, // Remote tabs have their own menu (above).
            };
            match item.and_then(|ix| l.context_item(ix).map(|i| (ix, i))) {
                Some((_, (entry, true, _))) => {
                    let mut paths: Vec<PathBuf> = l
                        .selected_entries()
                        .iter()
                        .map(|e| e.path.clone())
                        .collect();
                    paths.sort();
                    let single = (paths.len() == 1).then(|| entry.clone());
                    (folder, paths, None, single)
                }
                Some((ix, (entry, false, deep))) => (
                    folder,
                    vec![entry.path.clone()],
                    (!deep).then_some(ix),
                    Some(entry.clone()),
                ),
                None => (folder, Vec::new(), None, None),
            }
        };
        let single_folder = single.as_ref().is_some_and(|e| e.is_navigable_dir());
        listing.update(cx, |l, cx| l.set_menu_target(menu_target, cx));
        let facts_base = MenuFacts {
            single_archive: targets.len() == 1
                && nf_core::ops::archive::archive_kind(&nf_core::entry::display_name(&targets[0]))
                    .is_some(),
            targets,
            single_folder,
            folder,
            quick_look_key: crate::keymap::display_binding("preview.quicklook", cx),
            get_info_key: crate::keymap::display_binding("file.info", cx),
            drop_stack_key: crate::keymap::display_binding("stack.add", cx),
            pasteboard_files: 0,
            open_with: Vec::new(),
            other_pane: self.other_pane_folder(cx),
            return_opens_items: crate::keymap::return_opens_items(cx),
            tags: TagFacts::default(),
            anchor: (f32::from(position.x), f32::from(position.y)),
        };
        let lookup_target = (facts_base.targets.len() == 1).then(|| facts_base.targets[0].clone());
        let tag_targets = facts_base.targets.clone();
        let tags_in_use = crate::tags::in_use(cx);
        let gather = cx.background_executor().spawn(async move {
            let apps = lookup_target
                .map(|path| {
                    nf_macos::open_with::apps_for(&path, || {
                        nf_core::text_sniff::looks_like_text(&path)
                    })
                })
                .unwrap_or_default();
            let tags = crate::tags::gather(&tag_targets, &tags_in_use, MAX_OWN_TAGS);
            (apps, nf_macos::pasteboard::read_files().len(), tags)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (open_with, pasteboard_files, tags) = gather.await;
            this.update_in(cx, |ws, window, cx| {
                let facts = MenuFacts {
                    open_with,
                    pasteboard_files,
                    tags,
                    ..facts_base
                };
                // The Trash has menus of its own (trash_menu.rs, F33).
                let entries = if facts.targets.is_empty() && listing.read(cx).is_trash() {
                    let has_items = listing.read(cx).trash_summary().is_some();
                    super::trash_menu::background_menu(has_items, cx)
                } else if super::trash_menu::is_for(&facts.targets) {
                    super::trash_menu::item_menu(&facts, cx)
                } else if facts.targets.is_empty() {
                    let shown = listing.read(cx);
                    let every = crate::prefs::prefs(cx).listing.remember_views;
                    let views = folder_view_menu(shown.location(), shown.has_folder_view(), every);
                    let search = crate::search::menu::background_menu_entries(shown, cx);
                    let extras = MenuExtras {
                        cloud: facts
                            .folder
                            .as_ref()
                            .map(|folder| crate::cloud::background_entries(folder, cx))
                            .unwrap_or_default(),
                        search,
                        views,
                        ..Default::default()
                    };
                    background_menu(&facts, extras)
                } else {
                    let mut extras = match (facts.targets.as_slice(), &single) {
                        ([one], Some(entry)) => MenuExtras {
                            cloud: crate::cloud::menu_entries(one, single_folder, cx),
                            sidebar: crate::sidebar::menus::item_entries(one, cx),
                            views: crate::listing::view_actions::package_menu(entry),
                            ..Default::default()
                        },
                        _ => MenuExtras::default(),
                    };
                    if let Some(first) = facts.targets.first() {
                        let only = facts.targets.len() == 1;
                        let folder = facts
                            .folder
                            .clone()
                            .or_else(|| first.parent().map(|p| p.to_path_buf()));
                        if let Some(folder) = folder {
                            extras.scripts = crate::scripts::menu_entries(
                                first,
                                only && single_folder,
                                &facts.targets,
                                &folder,
                                cx,
                            );
                        }
                        if only {
                            extras.actions =
                                crate::image_tools::menu_entries(first, single_folder, cx);
                        }
                    }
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
pub(super) mod tests {
    use super::*;

    pub fn facts(targets: &[&str]) -> MenuFacts {
        MenuFacts {
            targets: targets.iter().map(PathBuf::from).collect(),
            single_folder: false,
            single_archive: false,
            folder: Some(PathBuf::from("/d")),
            quick_look_key: Some("⌘Y".into()),
            get_info_key: Some("⌘I".into()),
            drop_stack_key: Some("⌘S".into()),
            pasteboard_files: 0,
            open_with: Vec::new(),
            other_pane: None,
            return_opens_items: false,
            tags: TagFacts::default(),
            anchor: (0., 0.),
        }
    }

    fn command_of(entries: &[MenuEntry], label: &str) -> Option<Command> {
        entries.iter().find_map(|e| match e {
            MenuEntry::Item(i) if i.label == label => i
                .action
                .as_any()
                .downcast_ref::<FileCommand>()
                .map(|c| c.command.clone()),
            _ => None,
        })
    }

    pub fn labels(entries: &[MenuEntry]) -> Vec<String> {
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
                "Quick Look",
                "—",
                "Copy",
                "Add to Drop Stack",
                "Copy Path",
                "—",
                "Rename",
                "Duplicate",
                "Make Alias",
                "Make Symlink",
                "Compress",
                "Share…",
                "Get Info",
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

    fn new_tab_action(
        entries: &[MenuEntry],
    ) -> Option<(String, crate::actions::tabs::OpenInNewTab)> {
        entries.iter().find_map(|e| match e {
            MenuEntry::Item(i) => i
                .action
                .as_any()
                .downcast_ref::<crate::actions::tabs::OpenInNewTab>()
                .map(|a| (i.label.to_string(), a.clone())),
            _ => None,
        })
    }

    #[test]
    fn folder_opens_in_new_tab() {
        let mut f = facts(&["/d/Projects"]);
        f.single_folder = true;
        let menu = item_menu(&f, MenuExtras::default());
        assert_eq!(
            labels(&menu)[..3],
            ["Open", "Open in New Tab", "Open in New Window"]
        );
        let (_, action) = new_tab_action(&menu).unwrap();
        assert_eq!(action.path, PathBuf::from("/d/Projects"));
        assert_eq!(action.reveal, None);
    }

    #[test]
    fn file_away_from_its_folder_opens_the_folder_in_new_tab() {
        let mut f = facts(&["/e/notes/a.txt"]);
        f.folder = None; // a search-results tab
        let (label, action) = new_tab_action(&item_menu(&f, MenuExtras::default())).unwrap();
        assert_eq!(label, "Open Enclosing Folder in New Tab");
        assert_eq!(action.path, PathBuf::from("/e/notes"));
        assert_eq!(action.reveal.as_deref(), Some("a.txt"));
    }

    #[test]
    fn no_new_tab_entry_for_a_file_in_its_own_folder_or_many_items() {
        assert!(new_tab_action(&item_menu(&facts(&["/d/a.txt"]), MenuExtras::default())).is_none());
        let mut f = facts(&["/d/a", "/d/b"]);
        f.single_folder = true;
        assert!(new_tab_action(&item_menu(&f, MenuExtras::default())).is_none());
    }

    #[test]
    fn multi_item_menu_in_split_view() {
        let mut f = facts(&["/d/a", "/d/b", "/d/c"]);
        f.other_pane = Some(PathBuf::from("/e/Projects"));
        let l = labels(&item_menu(&f, MenuExtras::default()));
        for expected in [
            "Open 3 Items",
            "Quick Look 3 Items",
            "Copy 3 Items",
            "Add 3 Items to Drop Stack",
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
        assert!(!l.contains(&"Get Info".to_string()));
    }

    #[test]
    fn quick_look_and_get_info_act_on_the_targets() {
        let entries = item_menu(&facts(&["/d/a.txt"]), MenuExtras::default());
        assert_eq!(command_of(&entries, "Quick Look"), Some(Command::QuickLook));
        assert_eq!(command_of(&entries, "Get Info"), Some(Command::GetInfo));
        let hint = entries.iter().find_map(|e| match e {
            MenuEntry::Item(i) if i.label == "Quick Look" => i.hint.clone(),
            _ => None,
        });
        assert_eq!(hint.map(|h| h.to_string()).as_deref(), Some("⌘Y"));
    }

    #[test]
    fn scripts_and_quick_actions_land_in_their_groups() {
        let extras = MenuExtras {
            scripts: vec![MenuEntry::item("Run Me", gpui::NoAction)],
            actions: vec![MenuEntry::submenu("Quick Actions", Vec::new())],
            ..Default::default()
        };
        let l = labels(&item_menu(&facts(&["/d/a.png"]), extras));
        let at = |label: &str| l.iter().position(|s| s == label).unwrap();
        assert!(
            at("Quick Look") < at("Run Me") && at("Run Me") < at("Copy"),
            "{l:?}"
        );
        assert!(at("Tags ›") < at("Quick Actions ›"), "{l:?}");
        assert!(at("Quick Actions ›") < at("Move to Trash"), "{l:?}");
    }

    #[test]
    fn package_contents_from_the_views() {
        let mut app = nf_core::Entry::synthetic("Tool.app", true);
        app.is_package = true;
        let extras = MenuExtras {
            views: crate::listing::view_actions::package_menu(&app),
            ..Default::default()
        };
        let l = labels(&item_menu(&facts(&["/d/Tool.app"]), extras));
        let at = l.iter().position(|s| s == "Show Package Contents");
        assert!(at.is_some_and(|i| l[i - 1] == "—"), "{l:?}");
    }

    #[test]
    fn results_refuse_paste_and_new_items() {
        // In a results tab, paste and new items run the keyboard commands,
        // which refuse with the results notice.
        let mut f = facts(&[]);
        f.folder = None;
        f.pasteboard_files = 1;
        let entries = background_menu(&f, MenuExtras::default());
        assert_eq!(
            labels(&entries),
            ["Paste 1 Item", "—", "New Folder", "New File"]
        );
        for label in ["Paste 1 Item", "New Folder", "New File"] {
            assert_eq!(command_of(&entries, label), None, "{label}");
        }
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
    fn background_menu_ends_with_the_folders_view() {
        let here = TabLocation::local("/d");
        let menu = |remembered, search| {
            let extras = MenuExtras {
                views: folder_view_menu(&here, remembered, false),
                search,
                ..Default::default()
            };
            labels(&background_menu(&facts(&[]), extras))
        };
        assert_eq!(
            menu(false, Vec::new()),
            ["New Folder", "New File", "—", "Remember This Folder's View"]
        );
        let flat = vec![MenuEntry::item("Show Files in Subfolders", gpui::NoAction)];
        assert_eq!(
            menu(true, flat)[2..],
            ["—", "Show Files in Subfolders", "Forget This Folder's View"]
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
