//! What the palette lists: one [`Row`] per result, command or message.

use std::ops::Range;
use std::path::PathBuf;

use nf_i18n::tr;

/// Built-in commands (spec 30 §4.1, §13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// "Copy current directory": the active tab's folder path.
    CopyCurrentDirectory,
    /// "Settings": open NotFinder settings.
    Settings,
    /// "Disk Usage": the home folder's disk usage (spec 40 F28).
    DiskUsage,
    /// "Find Duplicates": the home folder's duplicates (spec 40 F29).
    Duplicates,
    /// "Trash": what is in the Trash (spec 40 F33).
    Trash,
    /// "Find Files": a Find Files tab on the current folder (spec 40 F32).
    FindFiles,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    Folder,
    File,
    Command(Command),
    /// "Path not found": inert.
    NotFound,
}

/// What the ⌘K panel offers (spec 30 §9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    /// Open folder / Open file (as activation).
    Open,
    /// Show in enclosing folder (files).
    ShowInFolder,
    /// Open in new tab (folders) / Open folder in new tab (files).
    OpenInNewTab,
    RevealInFinder,
    CopyPath,
}

impl RowAction {
    pub fn label(self, kind: &RowKind) -> &'static str {
        match (self, kind) {
            (RowAction::Open, RowKind::Folder) => tr("Open folder"),
            (RowAction::Open, _) => tr("Open file"),
            (RowAction::ShowInFolder, _) => tr("Show in enclosing folder"),
            (RowAction::OpenInNewTab, RowKind::Folder) => tr("Open in new tab"),
            (RowAction::OpenInNewTab, _) => tr("Open folder in new tab"),
            (RowAction::RevealInFinder, _) => tr("Reveal in Finder"),
            (RowAction::CopyPath, _) => tr("Copy path"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
    /// The item (files and folders).
    pub path: Option<PathBuf>,
    /// Matched characters of the title (byte ranges).
    pub title_highlights: Vec<Range<usize>>,
    /// Matched characters of the subtitle (byte ranges).
    pub subtitle_highlights: Vec<Range<usize>>,
}

/// Whether a folder called `name` is a package by its extension.
pub fn is_package_name(name: &str) -> bool {
    nf_core::entry::extension_of(name).is_some_and(|e| nf_core::kind::is_package_extension(&e))
}

impl Row {
    /// A file or folder hit. Packages (apps, `.rtfd`, …) are files: they
    /// open instead of being entered (spec 40 F23); the extension decides,
    /// so building rows needs no system call.
    pub fn item(path: PathBuf, title: String, subtitle: String, is_dir: bool) -> Row {
        Row {
            kind: if is_dir && !is_package_name(&title) {
                RowKind::Folder
            } else {
                RowKind::File
            },
            title,
            subtitle,
            path: Some(path),
            title_highlights: Vec::new(),
            subtitle_highlights: Vec::new(),
        }
    }

    pub fn command(command: Command, subtitle: String) -> Row {
        let title = match command {
            Command::CopyCurrentDirectory => tr("Copy current directory"),
            Command::Settings => tr("Settings"),
            Command::DiskUsage => tr("Disk Usage"),
            Command::Duplicates => tr("Find Duplicates"),
            Command::Trash => tr(nf_core::trash::TRASH_LABEL),
            Command::FindFiles => tr("Find Files…"),
        };
        Row {
            kind: RowKind::Command(command),
            title: title.to_string(),
            subtitle,
            path: None,
            title_highlights: Vec::new(),
            subtitle_highlights: Vec::new(),
        }
    }

    pub fn not_found(base: &std::path::Path) -> Row {
        Row {
            kind: RowKind::NotFound,
            title: tr("Path not found").to_string(),
            subtitle: base.display().to_string(),
            path: None,
            title_highlights: Vec::new(),
            subtitle_highlights: Vec::new(),
        }
    }

    pub fn is_file(&self) -> bool {
        self.kind == RowKind::File
    }

    /// The ⌘K actions of this row (none for commands).
    pub fn actions(&self) -> Vec<RowAction> {
        match self.kind {
            RowKind::Folder => vec![
                RowAction::Open,
                RowAction::OpenInNewTab,
                RowAction::RevealInFinder,
                RowAction::CopyPath,
            ],
            RowKind::File => vec![
                RowAction::Open,
                RowAction::ShowInFolder,
                RowAction::OpenInNewTab,
                RowAction::RevealInFinder,
                RowAction::CopyPath,
            ],
            _ => Vec::new(),
        }
    }

    /// What Enter does, for the footer.
    pub fn enter_label(&self) -> &'static str {
        match self.kind {
            RowKind::Folder => tr("Open folder"),
            RowKind::File => tr("Open file"),
            RowKind::Command(_) => tr("Run"),
            RowKind::NotFound => tr("Open"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_per_kind() {
        let folder = Row::item("/a".into(), "a".into(), "/a".into(), true);
        let file = Row::item("/a.txt".into(), "a.txt".into(), "/a.txt".into(), false);
        let command = Row::command(Command::Settings, String::new());
        assert_eq!(folder.actions().len(), 4);
        assert_eq!(file.actions()[1], RowAction::ShowInFolder);
        assert!(command.actions().is_empty());
        assert_eq!(
            RowAction::OpenInNewTab.label(&file.kind),
            "Open folder in new tab"
        );
        assert_eq!(folder.enter_label(), "Open folder");
        assert_eq!(command.enter_label(), "Run");
    }

    #[test]
    fn packages_are_files() {
        let app = Row::item("/A/Tool.app".into(), "Tool.app".into(), "/A".into(), true);
        assert_eq!(app.kind, RowKind::File);
        let dotted = Row::item(
            "/A/release.v2".into(),
            "release.v2".into(),
            "/A".into(),
            true,
        );
        assert_eq!(dotted.kind, RowKind::Folder);
    }
}
