//! Paste planning (spec 40 F08 and F10): what happens to each source of a
//! paste, drop or other-pane copy/move into folder D.
//!
//! | Source                    | Copy                 | Move             |
//! | :--                       | :--                  | :--              |
//! | is D, or an ancestor of D | left out             | left out         |
//! | already sits in D         | "name copy" (F08)    | nothing happens  |
//! | name free in D            | its own name         | its own name     |
//! | name taken in D           | asked (F10)          | asked (F10)      |

use std::path::{Path, PathBuf};

use super::transfer::{Item, Mode, NamePolicy, Request};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// The destination itself or one of its ancestors: silently left out.
    LeftOut,
    /// A copy into the folder it already sits in: named "name copy".
    BesideOriginal,
    /// A move into the folder it already sits in: nothing to do.
    AlreadyThere,
    /// The name is free in the destination.
    Free,
    /// An item with this name exists in the destination: ask.
    Taken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub source: PathBuf,
    pub name: String,
    pub disposition: Disposition,
}

/// The answer to one "name taken" question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Replace,
    KeepBoth,
    Skip,
}

/// What the file system says about one source, for [`plan_with`].
pub struct SourceFacts {
    /// The source with its parent folder resolved (symlinks, `..`).
    pub resolved: PathBuf,
    /// An item with the source's name exists in the destination.
    pub name_taken: bool,
}

/// Plan sources against `dest` (reads the file system: call it off the UI
/// thread). Sources are kept in the given order.
pub fn plan(sources: &[PathBuf], dest: &Path, mode: Mode) -> Vec<Planned> {
    let dest_resolved = std::fs::canonicalize(dest).unwrap_or(dest.to_path_buf());
    plan_with(sources, &dest_resolved, mode, |source, name| {
        let resolved = source
            .parent()
            .and_then(|p| std::fs::canonicalize(p).ok())
            .map(|p| p.join(name))
            .unwrap_or(source.to_path_buf());
        SourceFacts {
            resolved,
            name_taken: super::sys::exists(&dest.join(name)),
        }
    })
}

/// The pure part of [`plan`]: `facts` answers for each source.
pub fn plan_with(
    sources: &[PathBuf],
    dest_resolved: &Path,
    mode: Mode,
    facts: impl Fn(&Path, &str) -> SourceFacts,
) -> Vec<Planned> {
    sources
        .iter()
        .filter_map(|source| {
            let name = source.file_name()?.to_string_lossy().into_owned();
            let f = facts(source, &name);
            let disposition = if dest_resolved.starts_with(&f.resolved) {
                Disposition::LeftOut
            } else if f.resolved.parent() == Some(dest_resolved) {
                match mode {
                    Mode::Copy => Disposition::BesideOriginal,
                    Mode::Move => Disposition::AlreadyThere,
                }
            } else if f.name_taken {
                Disposition::Taken
            } else {
                Disposition::Free
            };
            Some(Planned {
                source: source.clone(),
                name,
                disposition,
            })
        })
        .collect()
}

/// How many questions a plan asks.
pub fn questions(planned: &[Planned]) -> usize {
    planned
        .iter()
        .filter(|p| p.disposition == Disposition::Taken)
        .count()
}

/// The transfer for a plan, with one answer per taken name, in order.
/// Missing answers count as Skip.
pub fn build_request(planned: &[Planned], answers: &[Answer], dest: &Path, mode: Mode) -> Request {
    let mut answers = answers.iter();
    let items = planned
        .iter()
        .filter_map(|p| {
            let policy = match p.disposition {
                Disposition::LeftOut | Disposition::AlreadyThere => return None,
                Disposition::BesideOriginal => NamePolicy::CopyName,
                Disposition::Free => NamePolicy::Own,
                Disposition::Taken => match answers.next().copied().unwrap_or(Answer::Skip) {
                    Answer::Replace => NamePolicy::Replace,
                    Answer::KeepBoth => NamePolicy::KeepBoth,
                    Answer::Skip => return None,
                },
            };
            Some(Item {
                source: p.source.clone(),
                policy,
            })
        })
        .collect();
    Request {
        items,
        dest: dest.to_path_buf(),
        mode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn dispositions(planned: &[Planned]) -> Vec<(&str, Disposition)> {
        planned
            .iter()
            .map(|p| (p.name.as_str(), p.disposition))
            .collect()
    }

    #[test]
    fn sorts_sources_into_groups() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let (src, dst) = (root.join("src"), root.join("dst"));
        fs::create_dir_all(dst.join("inner")).unwrap();
        fs::create_dir_all(&src).unwrap();
        for n in ["free.txt", "taken.txt"] {
            fs::write(src.join(n), "").unwrap();
        }
        fs::write(dst.join("taken.txt"), "").unwrap();
        fs::write(dst.join("here.txt"), "").unwrap();
        let sources = vec![
            src.join("free.txt"),
            src.join("taken.txt"),
            dst.join("here.txt"),
            dst.clone(),
            root.clone(),
        ];
        let copy = plan(&sources, &dst, Mode::Copy);
        assert_eq!(
            dispositions(&copy)[..4],
            [
                ("free.txt", Disposition::Free),
                ("taken.txt", Disposition::Taken),
                ("here.txt", Disposition::BesideOriginal),
                ("dst", Disposition::LeftOut),
            ]
        );
        assert_eq!(copy[4].disposition, Disposition::LeftOut);
        let moves = plan(&sources, &dst, Mode::Move);
        assert_eq!(moves[2].disposition, Disposition::AlreadyThere);
        assert_eq!(questions(&moves), 1);
    }

    #[test]
    fn answers_become_policies() {
        let planned = vec![
            Planned {
                source: "/a/x".into(),
                name: "x".into(),
                disposition: Disposition::Taken,
            },
            Planned {
                source: "/a/y".into(),
                name: "y".into(),
                disposition: Disposition::Free,
            },
            Planned {
                source: "/a/z".into(),
                name: "z".into(),
                disposition: Disposition::Taken,
            },
            Planned {
                source: "/d/w".into(),
                name: "w".into(),
                disposition: Disposition::BesideOriginal,
            },
        ];
        let req = build_request(
            &planned,
            &[Answer::Replace, Answer::Skip],
            Path::new("/d"),
            Mode::Copy,
        );
        let policies: Vec<_> = req.items.iter().map(|i| i.policy).collect();
        assert_eq!(
            policies,
            [NamePolicy::Replace, NamePolicy::Own, NamePolicy::CopyName]
        );
        let all_keep = build_request(
            &planned,
            &[Answer::KeepBoth, Answer::KeepBoth],
            Path::new("/d"),
            Mode::Copy,
        );
        assert_eq!(all_keep.items.len(), 4);
        assert_eq!(all_keep.items[2].policy, NamePolicy::KeepBoth);
    }
}
