//! The duplicates view's menus (F29): a copy's right-click menu and the
//! Select Duplicates menu. File commands carry their targets, so the
//! workspace's own handlers run them (Open, Quick Look, Get Info, Copy
//! Path, Move to Trash); the view handles its own (Keep This One, Show in
//! Enclosing Folder, Select Duplicates).

use std::path::{Path, PathBuf};

use nf_core::duplicates::Keep;
use nf_i18n::tr;

use crate::actions::duplicates::{KeepThisOne, SelectDuplicates, ShowCopyInFolder};
use crate::actions::file_ops::{Command, FileCommand};
use crate::ui::{MenuEntry, MenuItem};

fn file_command(command: Command, targets: &[PathBuf]) -> FileCommand {
    FileCommand {
        command,
        targets: targets.to_vec(),
        anchor: None,
    }
}

/// The menu of the copy at `path`; `targets` is what the file commands act
/// on (the selection, which holds `path`). Open, Quick Look; Keep This One;
/// Show in Enclosing Folder, Reveal in Finder, Get Info, Copy Path; Move to
/// Trash.
pub fn copy_menu(path: &Path, targets: &[PathBuf]) -> Vec<MenuEntry> {
    let one = [path.to_path_buf()];
    let many = targets.len() > 1;
    let pick = |single: &'static str, plural: &'static str| {
        if many {
            tr(plural).replace("{n}", &targets.len().to_string())
        } else {
            tr(single).to_string()
        }
    };
    vec![
        MenuEntry::item(
            pick("Open", "Open {n} Items"),
            file_command(Command::Open, targets),
        ),
        MenuEntry::item(
            pick("Quick Look", "Quick Look {n} Items"),
            file_command(Command::QuickLook, targets),
        ),
        MenuEntry::Separator,
        MenuEntry::item(
            tr("Keep This One"),
            KeepThisOne {
                path: path.to_path_buf(),
            },
        ),
        MenuEntry::Separator,
        MenuEntry::item(
            tr("Show in Enclosing Folder"),
            ShowCopyInFolder {
                path: path.to_path_buf(),
            },
        ),
        MenuEntry::item(
            tr("Reveal in Finder"),
            file_command(Command::RevealInFinder, targets),
        ),
        MenuEntry::item(tr("Get Info"), file_command(Command::GetInfo, &one)),
        MenuEntry::item(
            pick("Copy Path", "Copy Paths"),
            file_command(Command::CopyPath, targets),
        ),
        MenuEntry::Separator,
        MenuEntry::Item(
            MenuItem::new(
                pick("Move to Trash", "Move {n} Items to Trash"),
                file_command(Command::MoveToTrash, targets),
            )
            .destructive(),
        ),
    ]
}

/// Select Duplicates: which copy of each set stays.
pub fn select_menu() -> Vec<MenuEntry> {
    [
        ("Keep the Oldest", Keep::Oldest),
        ("Keep the Newest", Keep::Newest),
        ("Keep the Shortest Path", Keep::ShortestPath),
    ]
    .into_iter()
    .map(|(label, keep)| MenuEntry::item(tr(label), SelectDuplicates { keep }))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.label.to_string(),
                MenuEntry::Separator => "-".to_string(),
                _ => "?".to_string(),
            })
            .collect()
    }

    #[test]
    fn copy_menu_for_one_and_many() {
        let a = PathBuf::from("/u/a.jpg");
        let one = labels(&copy_menu(&a, std::slice::from_ref(&a)));
        assert_eq!(
            one,
            [
                "Open",
                "Quick Look",
                "-",
                "Keep This One",
                "-",
                "Show in Enclosing Folder",
                "Reveal in Finder",
                "Get Info",
                "Copy Path",
                "-",
                "Move to Trash"
            ]
        );
        let many = labels(&copy_menu(&a, &[a.clone(), PathBuf::from("/u/b.jpg")]));
        assert_eq!(many[0], "Open 2 Items");
        assert_eq!(many.last().unwrap(), "Move 2 Items to Trash");
    }

    #[test]
    fn select_menu_offers_three_rules() {
        assert_eq!(
            labels(&select_menu()),
            [
                "Keep the Oldest",
                "Keep the Newest",
                "Keep the Shortest Path"
            ]
        );
    }

    #[test]
    fn german() {
        let a = PathBuf::from("/u/a.jpg");
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            let one = labels(&copy_menu(&a, std::slice::from_ref(&a)));
            assert_eq!(one[0], "Öffnen");
            assert_eq!(one[3], "Diese behalten");
            let two = labels(&copy_menu(&a, &[a.clone(), PathBuf::from("/u/b.jpg")]));
            assert_eq!(two[0], "2 Objekte öffnen");
            assert_eq!(two.last().unwrap(), "2 Objekte in den Papierkorb legen");
            assert_eq!(labels(&select_menu())[0], "Die älteste behalten");
        });
    }
}
