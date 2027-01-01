//! Tests of `file_ops_menu.rs`.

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
        comparing: false,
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
                MenuEntry::Submenu { label, .. } => MenuEntry::Header(format!("{label} ›").into()),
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

fn new_tab_action(entries: &[MenuEntry]) -> Option<(String, crate::actions::tabs::OpenInNewTab)> {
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

/// Move sits right below Copy: while comparing, a slip would take files out
/// of the master (#52).
#[test]
fn nothing_is_moved_to_the_other_pane_while_comparing() {
    let mut f = facts(&["/d/a", "/d/b"]);
    f.other_pane = Some(PathBuf::from("/e/Projects"));
    f.comparing = true;
    let menu = item_menu(&f, MenuExtras::default());
    let copy = command_of(&menu, "Copy to Other Pane");
    assert_eq!(copy, Some(Command::CopyToOtherPane));
    let l = labels(&menu);
    assert!(
        !l.iter()
            .any(|label| label.starts_with("Move to") && !label.ends_with("Trash")),
        "{l:?}"
    );
    f.comparing = false;
    let menu = item_menu(&f, MenuExtras::default());
    let moved = command_of(&menu, "Move to “Projects”");
    assert_eq!(moved, Some(Command::MoveToOtherPane));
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
