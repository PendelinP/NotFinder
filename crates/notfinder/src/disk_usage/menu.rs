//! The right-click menu of an item in the disk usage view (F28 "Menus").
//! File commands carry the item as their target, so the workspace's own
//! handlers run them (Open, Quick Look, Get Info, Copy Path, Move to
//! Trash); the view handles its own (zoom, new tab, enclosing folder).

use std::path::Path;

use nf_i18n::tr;

use crate::actions::disk_usage::{OpenUsageInNewTab, ShowInEnclosingFolder, ZoomInto};
use crate::actions::file_ops::{Command, FileCommand};
use crate::pane::UsagePlace;
use crate::ui::{MenuEntry, MenuItem};

fn file_command(command: Command, path: &Path) -> FileCommand {
    FileCommand {
        command,
        targets: vec![path.to_path_buf()],
        anchor: None,
    }
}

/// Folders: Show Disk Usage, Open in New Tab, Open Folder; files and
/// packages: Open, Quick Look. Then Show in Enclosing Folder, Reveal in
/// Finder, Get Info, Copy Path, and Move to Trash.
pub fn item_menu(place: &UsagePlace, path: &Path, folder: bool) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if folder {
        entries.push(MenuEntry::item(
            tr("Show Disk Usage"),
            ZoomInto {
                path: path.to_path_buf(),
            },
        ));
        entries.push(MenuEntry::item(
            tr("Open Disk Usage in New Tab"),
            OpenUsageInNewTab {
                path: path.to_path_buf(),
            },
        ));
        entries.push(MenuEntry::item(
            tr("Open Folder"),
            file_command(Command::Open, path),
        ));
    } else {
        entries.push(MenuEntry::item(
            tr("Open"),
            file_command(Command::Open, path),
        ));
        entries.push(MenuEntry::item(
            tr("Quick Look"),
            file_command(Command::QuickLook, path),
        ));
    }
    entries.push(MenuEntry::Separator);
    if path != place.root {
        entries.push(MenuEntry::item(
            tr("Show in Enclosing Folder"),
            ShowInEnclosingFolder {
                path: path.to_path_buf(),
            },
        ));
    }
    entries.push(MenuEntry::item(
        tr("Reveal in Finder"),
        file_command(Command::RevealInFinder, path),
    ));
    entries.push(MenuEntry::item(
        tr("Get Info"),
        file_command(Command::GetInfo, path),
    ));
    entries.push(MenuEntry::item(
        tr("Copy Path"),
        file_command(Command::CopyPath, path),
    ));
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Item(
        MenuItem::new(
            tr("Move to Trash"),
            file_command(Command::MoveToTrash, path),
        )
        .destructive(),
    ));
    entries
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
    fn folders_zoom_and_files_open() {
        let place = UsagePlace::of("/Users/me");
        let folder = labels(&item_menu(&place, Path::new("/Users/me/Library"), true));
        assert_eq!(folder[0], "Show Disk Usage");
        assert!(folder.contains(&"Open Folder".to_string()));
        let file = labels(&item_menu(&place, Path::new("/Users/me/a.mov"), false));
        assert_eq!(file[..2], ["Open".to_string(), "Quick Look".to_string()]);
        assert_eq!(file.last().unwrap(), "Move to Trash");
        assert!(file.contains(&"Show in Enclosing Folder".to_string()));
    }
}
