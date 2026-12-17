//! Labels and notices of file operations (spec 20 "Shared concepts",
//! spec 40 F09). Pure.

use nf_core::format::format_size;
use nf_core::ops::journal::items;
use nf_core::ops::{Mode, ProgressSnapshot};

/// "“Report.pdf”".
pub fn quoted(name: &str) -> String {
    format!("“{name}”")
}

/// The status-bar flash after a copy or move job (F09):
/// "Copied 3 items", "Moved 1 item".
pub fn flash_label(mode: Mode, n: usize) -> String {
    match mode {
        Mode::Copy => format!("Copied {}", items(n)),
        Mode::Move => format!("Moved {}", items(n)),
    }
}

/// The job label: "Copying 12 items to Projects".
pub fn job_label(mode: Mode, n: usize, folder: &str) -> String {
    let verb = match mode {
        Mode::Copy => "Copying",
        Mode::Move => "Moving",
    };
    format!("{verb} {} to {folder}", items(n))
}

/// "Duplicating “Photos”" or "Duplicating 3 items".
pub fn duplicate_label(names: &[String]) -> String {
    match names {
        [one] => format!("Duplicating {}", quoted(one)),
        _ => format!("Duplicating {}", items(names.len())),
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
        "Preparing…".to_string()
    } else {
        format!("{} of {}", format_size(p.done), format_size(p.total))
    }
}

/// After Copy (⌘C): "Copied 3 items"; after Cut: "Cut 3 items — paste to move".
pub fn clipboard_notice(cut: bool, n: usize) -> String {
    if cut {
        format!("Cut {} — paste to move", items(n))
    } else {
        format!("Copied {}", items(n))
    }
}

/// "Moved “a.txt” to the Trash" / "Moved 3 items to the Trash".
pub fn trash_notice(names: &[String]) -> String {
    match names {
        [one] => format!("Moved {} to the Trash", quoted(one)),
        _ => format!("Moved {} to the Trash", items(names.len())),
    }
}

/// "1 item is already in the Trash" / "3 items are already in the Trash".
pub fn already_in_trash(n: usize) -> String {
    let verb = if n == 1 { "is" } else { "are" };
    format!("{} {verb} already in the Trash", items(n))
}

/// What Empty Trash says under its question; without the size when the
/// Trash was too big to measure quickly.
pub fn empty_trash_hint(n: usize, bytes: Option<u64>) -> String {
    let size = bytes.map_or(String::new(), |b| format!(" ({})", format_size(b)));
    format!("{}{size} will be deleted. This can't be undone.", items(n))
}

/// "Copied path" / "Copied 3 paths".
pub fn copy_path_notice(n: usize) -> String {
    if n == 1 {
        "Copied path".to_string()
    } else {
        format!("Copied {n} paths")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
