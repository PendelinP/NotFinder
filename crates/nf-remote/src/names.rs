//! Names for new and downloaded items. Pure.

use nf_i18n::tr;

/// "untitled folder", then "untitled folder 2", "untitled folder 3", … the
/// first one `taken` doesn't know. `None` past 999 (spec 24).
pub fn untitled_name(base: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    (1..=999)
        .map(|n| numbered(base, n))
        .find(|name| !taken(name))
}

fn numbered(base: &str, n: u32) -> String {
    if n == 1 {
        base.to_string()
    } else {
        format!("{base} {n}")
    }
}

/// The keep-both name for a copy placed next to an existing item: the name
/// itself, then "photo 2.jpg", "photo 3.jpg", … (a folder or a name without
/// extension gets the number at the end: "Photos 2"). Never fails; the
/// number grows until `taken` says no.
pub fn keep_both_name(name: &str, is_dir: bool, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = split_extension(name, is_dir);
    (2u64..)
        .map(|n| match ext {
            Some(ext) => format!("{stem} {n}.{ext}"),
            None => format!("{stem} {n}"),
        })
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_string())
}

/// `("photo", Some("jpg"))`; dot-files and folders have no extension.
fn split_extension(name: &str, is_dir: bool) -> (&str, Option<&str>) {
    if is_dir {
        return (name, None);
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => (&name[..dot], Some(&name[dot + 1..])),
        _ => (name, None),
    }
}

/// Why `name` can't be used for an item, if it can't.
pub fn name_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some(tr("A name can't be empty."))
    } else if name == "." || name == ".." {
        Some(tr("“.” and “..” can't be used as names."))
    } else if name.contains('/') {
        Some(tr("A name can't contain “/”."))
    } else if name.chars().any(|c| c == '\n' || c == '\r' || c == '\0') {
        Some(tr("A name can't contain line breaks."))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untitled_names_count_up() {
        let taken = ["untitled folder", "untitled folder 2"];
        assert_eq!(
            untitled_name("untitled folder", |n| taken.contains(&n)).as_deref(),
            Some("untitled folder 3")
        );
        assert_eq!(
            untitled_name("untitled file", |_| false).as_deref(),
            Some("untitled file")
        );
        assert_eq!(untitled_name("x", |_| true), None);
    }

    #[test]
    fn keep_both_names() {
        let taken = ["photo.jpg", "photo 2.jpg", "Photos", ".zshrc", "a.tar.gz"];
        let t = |n: &str| taken.contains(&n);
        assert_eq!(keep_both_name("new.jpg", false, t), "new.jpg");
        assert_eq!(keep_both_name("photo.jpg", false, t), "photo 3.jpg");
        assert_eq!(keep_both_name("Photos", true, t), "Photos 2");
        assert_eq!(keep_both_name(".zshrc", false, t), ".zshrc 2");
        assert_eq!(keep_both_name("a.tar.gz", false, t), "a.tar 2.gz");
        // A folder with a dot keeps its whole name.
        assert_eq!(keep_both_name("photo.jpg", true, t), "photo.jpg 2");
    }

    #[test]
    fn name_problems() {
        assert!(name_problem("").is_some());
        assert!(name_problem("..").is_some());
        assert!(name_problem("a/b").is_some());
        assert!(name_problem("a\nb").is_some());
        assert!(name_problem(" ok name ").is_none());
    }
}
