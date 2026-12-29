//! Batch rename planning (spec 20 "Batch rename"): Replace Text, Add Text
//! and Number modes, with extensions protected and a live preview that
//! flags problems. Pure.

use nf_i18n::tr;

/// The three modes of the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchMode {
    /// Replace every occurrence of `find` (case-sensitive) in the name
    /// without its extension.
    Replace { find: String, with: String },
    /// Insert `text` after the stem (before the extension) or before the
    /// name.
    Add { text: String, before: bool },
    /// "<name> <n><.ext>", n counting up from `start` (blank or invalid = 1).
    Number { name: String, start: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchItem {
    pub name: String,
    pub is_dir: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchProblem {
    Empty,
    NotAllowed,
    Taken,
}

impl BatchProblem {
    pub fn message(self) -> &'static str {
        match self {
            BatchProblem::Empty => tr("can't be empty"),
            BatchProblem::NotAllowed => tr("“/” and “:” aren't allowed"),
            BatchProblem::Taken => tr("already taken"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRow {
    pub old: String,
    pub new: Result<String, BatchProblem>,
}

/// Stem and extension for batch renaming: files only, a leading dot
/// doesn't count, folders and dotfiles have no extension.
fn split(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir || name.starts_with('.') {
        return (name, "");
    }
    match name.rfind('.') {
        Some(dot) if dot + 1 < name.len() => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    }
}

fn new_name(item: &BatchItem, mode: &BatchMode, index: usize) -> String {
    let (stem, ext) = split(&item.name, item.is_dir);
    match mode {
        BatchMode::Replace { find, with } => {
            if find.is_empty() {
                item.name.clone()
            } else {
                format!("{}{ext}", stem.replace(find.as_str(), with))
            }
        }
        BatchMode::Add { text, before } => {
            if *before {
                format!("{text}{}", item.name)
            } else {
                format!("{stem}{text}{ext}")
            }
        }
        BatchMode::Number { name, start } => {
            if name.trim().is_empty() {
                item.name.clone()
            } else {
                let start: u64 = start.trim().parse().unwrap_or(1);
                format!("{} {}{ext}", name.trim(), start + index as u64)
            }
        }
    }
}

/// Preview rows for `items` (in listing order) in a folder that also
/// holds `others` (names not being renamed).
pub fn plan(items: &[BatchItem], mode: &BatchMode, others: &[String]) -> Vec<BatchRow> {
    let new_names: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(i, item)| new_name(item, mode, i))
        .collect();
    let lower: Vec<String> = new_names.iter().map(|n| n.to_lowercase()).collect();
    let others_lower: Vec<String> = others.iter().map(|n| n.to_lowercase()).collect();
    items
        .iter()
        .zip(&new_names)
        .enumerate()
        .map(|(i, (item, new))| {
            let problem = if new.trim().is_empty() {
                Some(BatchProblem::Empty)
            } else if new.contains('/') || new.contains(':') || new == "." || new == ".." {
                Some(BatchProblem::NotAllowed)
            } else if lower
                .iter()
                .enumerate()
                .any(|(j, n)| j != i && *n == lower[i])
                || others_lower.contains(&lower[i])
            {
                Some(BatchProblem::Taken)
            } else {
                None
            };
            BatchRow {
                old: item.name.clone(),
                new: match problem {
                    Some(p) => Err(p),
                    None => Ok(new.clone()),
                },
            }
        })
        .collect()
}

/// True if the rows can be applied (no problems).
pub fn is_valid(rows: &[BatchRow]) -> bool {
    rows.iter().all(|r| r.new.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[(&str, bool)]) -> Vec<BatchItem> {
        names
            .iter()
            .map(|(n, d)| BatchItem {
                name: n.to_string(),
                is_dir: *d,
            })
            .collect()
    }

    fn news(rows: &[BatchRow]) -> Vec<Result<&str, BatchProblem>> {
        rows.iter()
            .map(|r| r.new.as_deref().map_err(|e| *e))
            .collect()
    }

    #[test]
    fn replace_text_protects_extensions() {
        let rows = plan(
            &items(&[("txt notes.txt", false), ("txt", true), (".txt", false)]),
            &BatchMode::Replace {
                find: "txt".into(),
                with: "doc".into(),
            },
            &[],
        );
        assert_eq!(news(&rows), [Ok("doc notes.txt"), Ok("doc"), Ok(".doc")]);
        let unchanged = plan(
            &items(&[("a.txt", false)]),
            &BatchMode::Replace {
                find: String::new(),
                with: "x".into(),
            },
            &[],
        );
        assert_eq!(news(&unchanged), [Ok("a.txt")]);
    }

    #[test]
    fn add_text_before_or_after() {
        let after = plan(
            &items(&[("photo.jpg", false)]),
            &BatchMode::Add {
                text: "-final".into(),
                before: false,
            },
            &[],
        );
        assert_eq!(news(&after), [Ok("photo-final.jpg")]);
        let before = plan(
            &items(&[("photo.jpg", false)]),
            &BatchMode::Add {
                text: "2026 ".into(),
                before: true,
            },
            &[],
        );
        assert_eq!(news(&before), [Ok("2026 photo.jpg")]);
    }

    #[test]
    fn numbering() {
        let rows = plan(
            &items(&[("b.png", false), ("a.png", false), ("dir", true)]),
            &BatchMode::Number {
                name: "Trip".into(),
                start: "x".into(),
            },
            &[],
        );
        assert_eq!(
            news(&rows),
            [Ok("Trip 1.png"), Ok("Trip 2.png"), Ok("Trip 3")]
        );
        let from_five = plan(
            &items(&[("a.png", false)]),
            &BatchMode::Number {
                name: "Trip".into(),
                start: "5".into(),
            },
            &[],
        );
        assert_eq!(news(&from_five), [Ok("Trip 5.png")]);
    }

    #[test]
    fn problems() {
        let rows = plan(
            &items(&[("a.txt", false), ("b.txt", false), ("c.txt", false)]),
            &BatchMode::Replace {
                find: "c".into(),
                with: "kept".into(),
            },
            &["Kept.txt".to_string()],
        );
        assert_eq!(news(&rows)[2], Err(BatchProblem::Taken));
        let swaps = plan(
            &items(&[("a", false), ("b", false)]),
            &BatchMode::Add {
                text: "x/".into(),
                before: true,
            },
            &[],
        );
        assert_eq!(news(&swaps)[0], Err(BatchProblem::NotAllowed));
        let collide = plan(
            &items(&[("a1.txt", false), ("A2.txt", false)]),
            &BatchMode::Replace {
                find: "1".into(),
                with: "2".into(),
            },
            &[],
        );
        assert_eq!(news(&collide)[1], Err(BatchProblem::Taken));
        assert!(!is_valid(&collide));
        let empty = plan(
            &items(&[("abc", true)]),
            &BatchMode::Replace {
                find: "abc".into(),
                with: String::new(),
            },
            &[],
        );
        assert_eq!(news(&empty), [Err(BatchProblem::Empty)]);
    }

    #[test]
    fn case_only_changes_of_own_name_are_fine() {
        let rows = plan(
            &items(&[("readme", false)]),
            &BatchMode::Replace {
                find: "readme".into(),
                with: "README".into(),
            },
            &[],
        );
        assert_eq!(news(&rows), [Ok("README")]);
    }
}
