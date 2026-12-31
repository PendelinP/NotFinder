//! Labels and notices of file operations (spec 20 "Shared concepts",
//! spec 40 F09). Pure.

use std::path::PathBuf;

use nf_core::format::format_size;
use nf_core::ops::journal::items;
use nf_core::ops::{Mode, ProgressSnapshot};
use nf_core::tags::TagChange;
use nf_i18n::{quoted, tf, tr};

/// The status-bar flash after a copy or move job (F09):
/// "Copied 3 items", "Moved 1 item".
pub fn flash_label(mode: Mode, n: usize) -> String {
    match mode {
        Mode::Copy => tf!("Copied {}", items(n)),
        Mode::Move => tf!("Moved {}", items(n)),
    }
}

/// The job label: "Copying 12 items to Projects".
pub fn job_label(mode: Mode, n: usize, folder: &str) -> String {
    match mode {
        Mode::Copy => tf!("Copying {} to {folder}", items(n)),
        Mode::Move => tf!("Moving {} to {folder}", items(n)),
    }
}

/// "Duplicating “Photos”" or "Duplicating 3 items".
pub fn duplicate_label(names: &[String]) -> String {
    match names {
        [one] => tf!("Duplicating {}", quoted(one)),
        _ => tf!("Duplicating {}", items(names.len())),
    }
}

/// The first problem, then "(+N more)".
pub fn problems_text(problems: &[String]) -> Option<String> {
    let first = problems.first()?.clone();
    Some(nf_core::ops::undo::with_more(first, problems.len()))
}

/// The progress panel's detail line: "1.2 MB of 3.4 MB" or "Preparing…".
pub fn progress_detail(p: &ProgressSnapshot) -> String {
    if p.total == 0 && !p.total_known {
        tr("Preparing…").to_string()
    } else {
        tf!("{} of {}", format_size(p.done), format_size(p.total))
    }
}

/// After Copy (⌘C): "Copied 3 items"; after Cut: "Cut 3 items — paste to move".
pub fn clipboard_notice(cut: bool, n: usize) -> String {
    if cut {
        tf!("Cut {} — paste to move", items(n))
    } else {
        tf!("Copied {}", items(n))
    }
}

/// "Moved “a.txt” to the Trash" / "Moved 3 items to the Trash".
pub fn trash_notice(names: &[String]) -> String {
    match names {
        [one] => tf!("Moved {} to the Trash", quoted(one)),
        _ => tf!("Moved {} to the Trash", items(names.len())),
    }
}

/// "1 item is already in the Trash" / "3 items are already in the Trash".
pub fn already_in_trash(n: usize) -> String {
    if n == 1 {
        tf!("{} is already in the Trash", items(n))
    } else {
        tf!("{} are already in the Trash", items(n))
    }
}

/// Why Delete Immediately leaves `drives` alone: "“USB” is a drive, so it
/// can't be deleted. Eject it instead."
pub fn drives_stay(drives: &[PathBuf]) -> String {
    match drives {
        [one] => tf!(
            "“{}” is a drive, so it can't be deleted. Eject it instead.",
            nf_core::entry::display_name(one)
        ),
        _ => tf!(
            "{} are drives, so they can't be deleted. Eject them instead.",
            items(drives.len())
        ),
    }
}

/// What Empty Trash says under its question; without the size when the
/// Trash was too big to measure quickly.
pub fn empty_trash_hint(n: usize, bytes: Option<u64>) -> String {
    let size = bytes.map_or(String::new(), |b| format!(" ({})", format_size(b)));
    tf!("{}{size} will be deleted. This can't be undone.", items(n))
}

/// "Copied path" / "Copied 3 paths".
pub fn copy_path_notice(n: usize) -> String {
    if n == 1 {
        tr("Copied path").to_string()
    } else {
        tf!("Copied {n} paths")
    }
}

/// The status-bar flash after the tags of `n` items changed: "Added the
/// tag “Red”", "Removed all tags from 3 items".
pub fn tag_flash(change: &TagChange, n: usize) -> String {
    if n == 0 {
        return tr("No tags changed").to_string();
    }
    let one = n == 1;
    match change {
        TagChange::Edit { .. } if one => tr("Changed the tags").to_string(),
        TagChange::Edit { .. } => tf!("Changed the tags of {}", items(n)),
        TagChange::Add(tag) if one => tf!("Added the tag {}", quoted(&tag.name)),
        TagChange::Add(tag) => tf!("Added the tag {} to {}", quoted(&tag.name), items(n)),
        TagChange::Remove(name) if one => tf!("Removed the tag {}", quoted(name)),
        TagChange::Remove(name) => tf!("Removed the tag {} from {}", quoted(name), items(n)),
        TagChange::RemoveAll if one => tr("Removed all tags").to_string(),
        TagChange::RemoveAll => tf!("Removed all tags from {}", items(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_flashes() {
        let add = TagChange::Add(nf_core::tags::Tag::new("Red", 6));
        assert_eq!(tag_flash(&add, 1), "Added the tag “Red”");
        assert_eq!(tag_flash(&add, 3), "Added the tag “Red” to 3 items");
        assert_eq!(tag_flash(&add, 0), "No tags changed");
        let remove = TagChange::Remove("Work".into());
        assert_eq!(tag_flash(&remove, 2), "Removed the tag “Work” from 2 items");
        assert_eq!(tag_flash(&TagChange::RemoveAll, 1), "Removed all tags");
        let edit = TagChange::Edit {
            add: vec![nf_core::tags::Tag::new("Red", 6)],
            remove: vec!["Work".into()],
        };
        assert_eq!(tag_flash(&edit, 1), "Changed the tags");
        assert_eq!(tag_flash(&edit, 3), "Changed the tags of 3 items");
    }

    #[test]
    fn labels() {
        assert_eq!(flash_label(Mode::Copy, 3), "Copied 3 items");
        assert_eq!(flash_label(Mode::Move, 1), "Moved 1 item");
        assert_eq!(
            job_label(Mode::Copy, 12, "Projects"),
            "Copying 12 items to Projects"
        );
        assert_eq!(duplicate_label(&["Photos".into()]), "Duplicating “Photos”");
        assert_eq!(clipboard_notice(true, 2), "Cut 2 items — paste to move");
        assert_eq!(
            trash_notice(&["a".into(), "b".into()]),
            "Moved 2 items to the Trash"
        );
        assert_eq!(copy_path_notice(1), "Copied path");
        assert_eq!(already_in_trash(1), "1 item is already in the Trash");
        assert_eq!(already_in_trash(3), "3 items are already in the Trash");
        assert_eq!(
            drives_stay(&["/Volumes/NF Drive".into()]),
            "“NF Drive” is a drive, so it can't be deleted. Eject it instead."
        );
        assert_eq!(
            drives_stay(&["/Volumes/USB".into(), "/Volumes/Backup".into()]),
            "2 items are drives, so they can't be deleted. Eject them instead."
        );
        assert_eq!(
            empty_trash_hint(6, Some(1_200_000)),
            "6 items (1.2 MB) will be deleted. This can't be undone."
        );
        assert_eq!(
            empty_trash_hint(1, None),
            "1 item will be deleted. This can't be undone."
        );
    }

    #[test]
    fn problems_and_progress() {
        assert_eq!(problems_text(&[]), None);
        assert_eq!(
            problems_text(&["a".into(), "b".into(), "c".into()]).unwrap(),
            "a (+2 more)"
        );
        let p = ProgressSnapshot {
            done: 1_200_000,
            total: 3_400_000,
            total_known: false,
        };
        assert_eq!(progress_detail(&p), "1.2 MB of 3.4 MB");
        assert_eq!(progress_detail(&ProgressSnapshot::default()), "Preparing…");
    }
}
