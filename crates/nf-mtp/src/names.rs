//! Pure rules about paths and names on a phone.
//!
//! A phone path is `/`, then the storage's name (e.g. "Internal shared
//! storage"), then the folders and files below it, separated by `/`.

use mtp_rs::StorageType;
use nf_i18n::tr;

use crate::error::PhoneError;

/// MTP names hold at most this many UTF-16 code units.
const MAX_NAME_UNITS: usize = 254;

/// Split a phone path into its components. Empty components and `.` are
/// skipped, `..` goes up one level (never above `/`).
pub(crate) fn components(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    parts
}

/// The canonical form of a path made of `parts`: `/a/b`, or `/` for none.
pub(crate) fn join_all<S: AsRef<str>>(parts: &[S]) -> String {
    if parts.is_empty() {
        return "/".to_owned();
    }
    let mut out = String::new();
    for part in parts {
        out.push('/');
        out.push_str(part.as_ref());
    }
    out
}

/// Check that `name` can be created on a phone.
pub(crate) fn validate_name(name: &str) -> Result<(), PhoneError> {
    let reason = if name.trim().is_empty() {
        Some(tr("names can't be empty"))
    } else if name == "." || name == ".." {
        Some(tr("this name is reserved"))
    } else if name.contains('/') {
        Some(tr("names can't contain \u{201c}/\u{201d}"))
    } else if name.contains('\0') {
        Some(tr("names can't contain control characters"))
    } else if name.encode_utf16().count() > MAX_NAME_UNITS {
        Some(tr("it is too long"))
    } else {
        None
    };
    match reason {
        Some(reason) => Err(PhoneError::InvalidName {
            name: name.to_owned(),
            reason: reason.to_owned(),
        }),
        None => Ok(()),
    }
}

/// Whether two names refer to the same item. Android's shared storage ignores
/// letter case, so "IMG.JPG" and "img.jpg" collide.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

/// Find `name` among `items`: an exact match first, otherwise the single item
/// whose name differs only in letter case.
pub(crate) fn find_by_name<'a, T>(
    items: &'a [T],
    name: &str,
    name_of: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    if let Some(exact) = items.iter().find(|i| name_of(i) == name) {
        return Some(exact);
    }
    let mut matches = items.iter().filter(|i| same_name(name_of(i), name));
    match (matches.next(), matches.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// The folder names for a phone's storages, in the device's order.
///
/// Each storage is named by its description ("Internal shared storage",
/// "SD card"). A missing description falls back to the storage type, `/`
/// can't appear in a name, and duplicates get " (2)", " (3)", ... so every
/// name is unique.
pub(crate) fn storage_names(storages: &[(String, StorageType)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::with_capacity(storages.len());
    for (description, kind) in storages {
        let cleaned = description
            .replace('/', "-")
            .replace('\0', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let base = if cleaned.is_empty() {
            match kind {
                StorageType::RemovableRam | StorageType::RemovableRom => "SD card",
                StorageType::FixedRam | StorageType::FixedRom => "Internal storage",
                _ => "Storage",
            }
            .to_owned()
        } else {
            cleaned
        };
        let mut name = base.clone();
        let mut n = 2;
        while names.iter().any(|taken| same_name(taken, &name)) {
            name = format!("{base} ({n})");
            n += 1;
        }
        names.push(name);
    }
    names
}

/// The title-strip URL for `path` on the phone named `device`, e.g.
/// `mtp://Pixel 8/Internal shared storage/DCIM`.
pub(crate) fn display_url(device: &str, path: &str) -> String {
    format!("mtp://{device}{}", join_all(&components(path)))
}

/// Whether a local item should be left out when a folder is uploaded:
/// Finder's `.DS_Store` files mean nothing on a phone.
pub(crate) fn skip_on_upload(name: &str) -> bool {
    name == ".DS_Store"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_split_into_components() {
        assert!(components("/").is_empty());
        assert!(components("").is_empty());
        assert_eq!(
            components("/Internal shared storage/DCIM"),
            ["Internal shared storage", "DCIM"]
        );
        assert_eq!(components("//a///b/"), ["a", "b"]);
        assert_eq!(components("/a/./b/../c"), ["a", "c"]);
        assert_eq!(components("/../a"), ["a"]);
    }

    #[test]
    fn canonical_paths() {
        assert_eq!(join_all::<&str>(&[]), "/");
        assert_eq!(join_all(&["a", "b c"]), "/a/b c");
        assert_eq!(join_all(&components("a//b/")), "/a/b");
    }

    #[test]
    fn names_are_validated() {
        assert!(validate_name("Holiday 2024").is_ok());
        assert!(validate_name(".nomedia").is_ok());
        assert!(validate_name("Ärger 😀.txt").is_ok());
        for bad in ["", "   ", ".", "..", "a/b", "a\0b"] {
            assert!(
                matches!(validate_name(bad), Err(PhoneError::InvalidName { .. })),
                "{bad:?} should be rejected"
            );
        }
        assert!(validate_name(&"x".repeat(254)).is_ok());
        assert!(validate_name(&"x".repeat(255)).is_err());
        // An emoji takes two UTF-16 units.
        assert!(validate_name(&"😀".repeat(128)).is_err());
    }

    #[test]
    fn names_compare_without_case() {
        assert!(same_name("IMG_1.JPG", "img_1.jpg"));
        assert!(same_name("Ärger", "ärger"));
        assert!(!same_name("a.jpg", "a (2).jpg"));
    }

    #[test]
    fn lookup_prefers_exact_then_unique_case_insensitive() {
        let items = ["DCIM", "Music", "music", "Download"];
        fn id<'a>(s: &'a &str) -> &'a str {
            s
        }
        assert_eq!(find_by_name(&items, "Music", id), Some(&"Music"));
        assert_eq!(find_by_name(&items, "dcim", id), Some(&"DCIM"));
        // Two case variants: ambiguous, so no guess.
        assert_eq!(find_by_name(&items, "MUSIC", id), None);
        assert_eq!(find_by_name(&items, "Movies", id), None);
    }

    #[test]
    fn storages_get_unique_folder_names() {
        let names = storage_names(&[
            ("Internal shared storage".into(), StorageType::FixedRam),
            ("SD card".into(), StorageType::RemovableRam),
        ]);
        assert_eq!(names, ["Internal shared storage", "SD card"]);

        let names = storage_names(&[
            ("".into(), StorageType::FixedRam),
            ("  ".into(), StorageType::RemovableRam),
            ("".into(), StorageType::Undefined),
            ("Card/USB".into(), StorageType::RemovableRam),
        ]);
        assert_eq!(
            names,
            ["Internal storage", "SD card", "Storage", "Card-USB"]
        );

        let names = storage_names(&[
            ("Phone".into(), StorageType::FixedRam),
            ("phone".into(), StorageType::FixedRam),
            ("Phone".into(), StorageType::FixedRam),
        ]);
        assert_eq!(names, ["Phone", "phone (2)", "Phone (3)"]);
    }

    #[test]
    fn display_urls() {
        assert_eq!(
            display_url("Pixel 8", "/Internal shared storage/DCIM"),
            "mtp://Pixel 8/Internal shared storage/DCIM"
        );
        assert_eq!(display_url("Pixel 8", "/"), "mtp://Pixel 8/");
        assert_eq!(display_url("Pixel 8", "/SD card/"), "mtp://Pixel 8/SD card");
    }

    #[test]
    fn finder_metadata_is_not_uploaded() {
        assert!(skip_on_upload(".DS_Store"));
        assert!(!skip_on_upload(".nomedia"));
        assert!(!skip_on_upload("photo.jpg"));
    }
}
