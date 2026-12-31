//! Finder-style names for new and copied items (spec 20 "Unique names",
//! spec 40 F08): `photo.jpg` → `photo 2.jpg`, `report.pdf` →
//! `report copy.pdf` → `report copy 2.pdf`, `x alias`, `x symlink`, and the
//! hidden staging / temporary names the engine uses. Pure.

use std::sync::atomic::{AtomicU64, Ordering};

use nf_i18n::tf;

/// Give up looking for a free name after this many attempts.
pub const MAX_ATTEMPTS: usize = 10_000;

/// Prefix of the hidden items a copy is written to before it is published.
pub const STAGING_PREFIX: &str = ".nf-staging-";
/// Prefix of the hidden names used while renaming (case-only changes,
/// batch renames, undo of renames).
pub const TEMP_PREFIX: &str = ".nf-rename-";
/// Keep staging names well below the 255-byte limit.
const STAGING_NAME_BUDGET: usize = 96;

/// Split `name` into stem and extension (with its dot) at the last dot.
/// A leading dot only (`.hidden`) or a trailing dot is not an extension.
/// Folders have no extension unless their suffix marks a package
/// (`Foo.app`), so `v1.2` numbers as `v1.2 2`.
pub fn split_name(name: &str, is_dir: bool) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => {
            let ext = &name[dot + 1..];
            if is_dir && !crate::kind::is_package_extension(ext) {
                (name, "")
            } else {
                (&name[..dot], &name[dot..])
            }
        }
        _ => (name, ""),
    }
}

/// A trailing " N" counter (N ≥ 2 without a leading zero): returns the
/// stem without it and N.
fn trailing_counter(stem: &str) -> Option<(&str, u64)> {
    let space = stem.rfind(' ')?;
    let digits = &stem[space + 1..];
    if space == 0
        || digits.is_empty()
        || digits.starts_with('0')
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    (n >= 2).then(|| (&stem[..space], n))
}

/// The numbered names after `name`: `a 2.txt`, `a 3.txt`, …; a name that
/// already ends in a counter continues from it (`a 2.txt` → `a 3.txt`).
pub fn numbered(name: &str, is_dir: bool) -> impl Iterator<Item = String> {
    let (stem, ext) = split_name(name, is_dir);
    let (base, start) = match trailing_counter(stem) {
        Some((base, n)) => (base.to_string(), n + 1),
        None => (stem.to_string(), 2),
    };
    let ext = ext.to_string();
    (start..)
        .take(MAX_ATTEMPTS)
        .map(move |n| format!("{base} {n}{ext}"))
}

/// `name` itself, then its numbered names.
pub fn candidates(name: &str, is_dir: bool) -> impl Iterator<Item = String> {
    std::iter::once(name.to_string()).chain(numbered(name, is_dir))
}

/// "report copy.pdf" for "report.pdf"; "photos copy" for a folder.
pub fn copy_name(name: &str, is_dir: bool) -> String {
    let (stem, ext) = split_name(name, is_dir);
    tf!("{stem} copy{ext}")
}

/// "x copy", "x copy 2", "x copy 3", … (Duplicate, and a copy pasted into
/// its own folder).
pub fn copy_candidates(name: &str, is_dir: bool) -> impl Iterator<Item = String> {
    let first = copy_name(name, is_dir);
    let rest = numbered(&first, is_dir);
    std::iter::once(first).chain(rest)
}

/// "<name> <suffix>", then numbered, treating the whole name as the stem
/// (`report.pdf alias`, `report.pdf alias 2`).
pub fn suffixed_candidates(name: &str, suffix: &str) -> impl Iterator<Item = String> {
    let first = format!("{name} {suffix}");
    let (base, start) = (first.clone(), 2u64);
    std::iter::once(first).chain(
        (start..)
            .take(MAX_ATTEMPTS)
            .map(move |n| format!("{base} {n}")),
    )
}

/// A name with whole-name numbering: `untitled folder`, `untitled folder 2`.
pub fn whole_candidates(name: &str) -> impl Iterator<Item = String> {
    candidates(name, true)
}

static SERIAL: AtomicU64 = AtomicU64::new(1);

fn next_serial() -> u64 {
    SERIAL.fetch_add(1, Ordering::Relaxed)
}

/// Cut `name` to at most `budget` bytes at a character boundary.
fn truncate_bytes(name: &str, budget: usize) -> &str {
    if name.len() <= budget {
        return name;
    }
    let mut end = budget;
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// A fresh hidden staging name for a copy of `name`: the NotFinder marker,
/// this process id, a serial number and the truncated original name.
pub fn staging_name(name: &str) -> String {
    format!(
        "{STAGING_PREFIX}{}-{}-{}",
        std::process::id(),
        next_serial(),
        truncate_bytes(name, STAGING_NAME_BUDGET)
    )
}

/// The process id recorded in a staging name, if `name` is one.
pub fn staging_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(STAGING_PREFIX)?;
    let pid = rest.split('-').next()?;
    pid.parse().ok()
}

/// A fresh hidden temporary name for a rename in progress.
pub fn temp_name() -> String {
    format!("{TEMP_PREFIX}{}-{}", std::process::id(), next_serial())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(iter: impl Iterator<Item = String>, n: usize) -> Vec<String> {
        iter.take(n).collect()
    }

    #[test]
    fn splits_at_the_last_dot() {
        assert_eq!(split_name("photo.jpg", false), ("photo", ".jpg"));
        assert_eq!(split_name("archive.tar.gz", false), ("archive.tar", ".gz"));
        assert_eq!(split_name(".hidden", false), (".hidden", ""));
        assert_eq!(split_name("README", false), ("README", ""));
        assert_eq!(split_name("trailing.", false), ("trailing.", ""));
        assert_eq!(split_name("v1.2", true), ("v1.2", ""));
        assert_eq!(split_name("Tool.app", true), ("Tool", ".app"));
        assert_eq!(split_name("Poster.pxd", true), ("Poster", ".pxd"));
    }

    #[test]
    fn finder_numbering() {
        assert_eq!(
            first(numbered("photo.jpg", false), 2),
            ["photo 2.jpg", "photo 3.jpg"]
        );
        assert_eq!(first(numbered("alpha 2.txt", false), 1), ["alpha 3.txt"]);
        assert_eq!(first(numbered("v 01.txt", false), 1), ["v 01 2.txt"]);
        assert_eq!(first(numbered("x copy", false), 1), ["x copy 2"]);
        assert_eq!(first(numbered(".hidden", false), 1), [".hidden 2"]);
        assert_eq!(first(numbered("a 1.txt", false), 1), ["a 1 2.txt"]);
        assert_eq!(first(numbered("folder.d", true), 1), ["folder.d 2"]);
        assert_eq!(
            first(candidates("n.txt", false), 3),
            ["n.txt", "n 2.txt", "n 3.txt"]
        );
    }

    #[test]
    fn numbering_gives_up() {
        assert_eq!(numbered("a", false).count(), MAX_ATTEMPTS);
    }

    #[test]
    fn copy_names() {
        assert_eq!(copy_name("report.txt", false), "report copy.txt");
        assert_eq!(copy_name("photos", true), "photos copy");
        assert_eq!(copy_name("archive.tar.gz", false), "archive.tar copy.gz");
        assert_eq!(copy_name(".env", false), ".env copy");
        assert_eq!(
            first(copy_candidates("report.pdf", false), 3),
            ["report copy.pdf", "report copy 2.pdf", "report copy 3.pdf"]
        );
    }

    #[test]
    fn suffixed_names() {
        assert_eq!(
            first(suffixed_candidates("report.pdf", "alias"), 3),
            [
                "report.pdf alias",
                "report.pdf alias 2",
                "report.pdf alias 3"
            ]
        );
        assert_eq!(
            first(whole_candidates("untitled folder"), 2),
            ["untitled folder", "untitled folder 2"]
        );
    }

    #[test]
    fn staging_names() {
        let long = "é".repeat(200);
        let name = staging_name(&long);
        assert!(name.starts_with(STAGING_PREFIX));
        assert!(name.len() < 140);
        assert_eq!(staging_pid(&name), Some(std::process::id()));
        assert_eq!(staging_pid("notes.txt"), None);
        assert_ne!(staging_name("a"), staging_name("a"));
        assert!(temp_name().starts_with(TEMP_PREFIX));
    }
}
