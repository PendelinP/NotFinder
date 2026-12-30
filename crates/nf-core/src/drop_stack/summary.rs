//! What a delivery says when it is done (docs/specs/43-drop-stack.md
//! "Summary"). Pure.

use std::path::Path;

use nf_i18n::{tf, tr};

use super::delivery::{Reason, Report};
use super::folder_label;
use crate::entry::display_name;
use crate::ops::journal::items;
use crate::ops::transfer::{How, Mode};
use crate::ops::undo::with_more;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// For the status bar: "Moved 8 items".
    pub flash: Option<String>,
    /// For a notice, when something stayed or went wrong.
    pub notice: Option<String>,
    /// Whether the notice is about more than the user's own choice.
    pub is_error: bool,
}

/// A reason and the files it kept, in the order the reasons came up.
type Stayed<'a> = Vec<(&'a Reason, Vec<&'a Path>)>;

/// What a delivery did with its files.
#[derive(Clone, Copy)]
enum Did {
    Move,
    Copy,
    /// Some were moved, others copied.
    Both,
}

impl Did {
    /// "Moved 8 items".
    fn all(self, n: usize) -> String {
        match self {
            Did::Move => tf!("Moved {}", items(n)),
            Did::Copy => tf!("Copied {}", items(n)),
            Did::Both => tf!("Delivered {}", items(n)),
        }
    }

    /// "Moved 8 of 9 items.", or "Nothing was moved."
    fn some(self, arrived: usize, total: usize) -> String {
        match (self, arrived) {
            (Did::Move, 0) => tr("Nothing was moved.").into(),
            (Did::Copy, 0) => tr("Nothing was copied.").into(),
            (Did::Both, 0) => tr("Nothing was delivered.").into(),
            (Did::Move, _) => tf!("Moved {arrived} of {total} items."),
            (Did::Copy, _) => tf!("Copied {arrived} of {total} items."),
            (Did::Both, _) => tf!("Delivered {arrived} of {total} items."),
        }
    }
}

impl Report {
    pub fn summary(&self, home: &Path) -> Summary {
        let arrived = self.outcome.placed.len();
        let did = self.did();
        let problems = &self.outcome.problems;
        let problem = problems
            .first()
            .map(|first| sentence(with_more(first.clone(), problems.len())));
        let mut text = Vec::new();
        if !self.stayed.is_empty() {
            text.push(did.some(arrived, arrived + self.stayed.len()));
            let stayed = self.by_reason();
            match stayed.as_slice() {
                [(Reason::Failed, files)] => {
                    text.extend(problem);
                    text.push(match files.len() {
                        1 => tr("It stayed on the Drop Stack.").into(),
                        n => tf!("{} stayed on the Drop Stack.", items(n)),
                    });
                }
                [(reason, files)] => {
                    text.push(one_reason(reason, files, home));
                    text.extend(problem);
                }
                _ => {
                    text.push(several_reasons(&stayed));
                    text.extend(problem);
                }
            }
        } else {
            text.extend(problem);
        }
        let own_choice = |reason: &Reason| {
            matches!(
                reason,
                Reason::Skipped | Reason::Cancelled | Reason::AlreadyThere
            )
        };
        Summary {
            flash: (arrived > 0).then(|| did.all(arrived)),
            notice: (!text.is_empty()).then(|| text.join(" ")),
            is_error: !problems.is_empty() || !self.stayed.iter().all(|(_, r)| own_choice(r)),
        }
    }

    fn did(&self) -> Did {
        let placed = &self.outcome.placed;
        let copies = placed
            .iter()
            .filter(|p| matches!(p.how, How::Copied(_)))
            .count();
        match (placed.len(), self.mode) {
            (0, Some(Mode::Copy)) => Did::Copy,
            (0, Some(Mode::Move)) => Did::Move,
            (0, None) => Did::Both,
            (n, _) if copies == n => Did::Copy,
            _ if copies == 0 => Did::Move,
            _ => Did::Both,
        }
    }

    fn by_reason(&self) -> Stayed<'_> {
        let mut out: Stayed = Vec::new();
        for (path, reason) in &self.stayed {
            match out.iter_mut().find(|(r, _)| *r == reason) {
                Some((_, files)) => files.push(path),
                None => out.push((reason, vec![path])),
            }
        }
        out
    }
}

fn sentence(mut text: String) -> String {
    if !text.ends_with(['.', '!', '?', ')']) {
        text.push('.');
    }
    text
}

/// Why these files stayed, when all stayed for the same reason.
fn one_reason(reason: &Reason, files: &[&Path], home: &Path) -> String {
    if let [file] = files {
        let name = display_name(file);
        return match reason {
            Reason::Missing => {
                let folder = file.parent().unwrap_or(Path::new("/"));
                let folder = folder_label(folder, home);
                tf!("“{name}” isn't in “{folder}” any more, so it stayed on the Drop Stack.")
            }
            Reason::NotConnected(drive) => tf!(
                "“{name}” is on “{drive}”, which isn't connected, so it stayed on the Drop Stack."
            ),
            Reason::AlreadyThere => {
                tf!("“{name}” was already there and stayed on the Drop Stack.")
            }
            Reason::IntoItself => {
                tf!("“{name}” can't go into itself, so it stayed on the Drop Stack.")
            }
            Reason::Skipped => tf!("“{name}” was skipped and stayed on the Drop Stack."),
            Reason::Cancelled | Reason::Failed => tf!("“{name}” stayed on the Drop Stack."),
        };
    }
    let n = items(files.len());
    match reason {
        Reason::Missing => {
            tf!("{n} aren't in their folders any more, so they stayed on the Drop Stack.")
        }
        Reason::NotConnected(drive) => {
            tf!("{n} are on “{drive}”, which isn't connected, so they stayed on the Drop Stack.")
        }
        Reason::AlreadyThere => tf!("{n} were already there and stayed on the Drop Stack."),
        Reason::IntoItself => {
            tf!("{n} can't go into themselves, so they stayed on the Drop Stack.")
        }
        Reason::Skipped => tf!("{n} were skipped and stayed on the Drop Stack."),
        Reason::Cancelled | Reason::Failed => tf!("{n} stayed on the Drop Stack."),
    }
}

/// "Still on the Drop Stack: 3 missing, 1 skipped." Short, so that it fits a
/// notice.
fn several_reasons(stayed: &Stayed) -> String {
    let parts: Vec<String> = stayed
        .iter()
        .map(|(reason, files)| {
            let n = files.len();
            match reason {
                Reason::Missing => tf!("{n} missing"),
                Reason::NotConnected(drive) => tf!("{n} on “{drive}” (not connected)"),
                Reason::AlreadyThere => tf!("{n} already there"),
                Reason::IntoItself => tf!("{n} can't go into the folder"),
                Reason::Skipped => tf!("{n} skipped"),
                Reason::Cancelled => tf!("{n} not reached"),
                Reason::Failed => tf!("{n} failed"),
            }
        })
        .collect();
    tf!("Still on the Drop Stack: {}.", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::sys::Identity;
    use crate::ops::transfer::Placed;
    use std::path::PathBuf;

    const HOME: &str = "/Users/anna";

    fn report(moved: usize, stayed: &[(&str, Reason)]) -> Report {
        let mut report = Report {
            mode: Some(Mode::Move),
            ..Report::default()
        };
        report.outcome.placed = (0..moved)
            .map(|i| Placed {
                source: format!("/s/{i}").into(),
                dest: format!("/d/{i}").into(),
                how: How::Renamed(Identity { dev: 1, ino: 1 }),
            })
            .collect();
        report.stayed = stayed
            .iter()
            .map(|(path, reason)| (PathBuf::from(HOME).join(path), reason.clone()))
            .collect();
        report
    }

    fn told(report: &Report) -> (String, bool) {
        let summary = report.summary(Path::new(HOME));
        (summary.notice.unwrap_or_default(), summary.is_error)
    }

    #[test]
    fn all_arrived() {
        let summary = report(8, &[]).summary(Path::new(HOME));
        assert_eq!(summary.flash.as_deref(), Some("Moved 8 items"));
        assert_eq!((summary.notice, summary.is_error), (None, false));
    }

    #[test]
    fn one_file_stayed() {
        let one = |reason: Reason| told(&report(8, &[("Pictures/Receipts/a.jpg", reason)]));
        assert_eq!(
            one(Reason::Missing),
            (
                "Moved 8 of 9 items. “a.jpg” isn't in “Pictures › Receipts” any more, so it \
                 stayed on the Drop Stack."
                    .into(),
                true
            )
        );
        assert_eq!(
            one(Reason::NotConnected("Backup".into())).0,
            "Moved 8 of 9 items. “a.jpg” is on “Backup”, which isn't connected, so it stayed on \
             the Drop Stack."
        );
        assert_eq!(
            one(Reason::AlreadyThere),
            (
                "Moved 8 of 9 items. “a.jpg” was already there and stayed on the Drop Stack."
                    .into(),
                false
            )
        );
        assert_eq!(
            one(Reason::Skipped),
            (
                "Moved 8 of 9 items. “a.jpg” was skipped and stayed on the Drop Stack.".into(),
                false
            )
        );
    }

    #[test]
    fn nothing_arrived() {
        let report = report(0, &[("a", Reason::Missing), ("b", Reason::Missing)]);
        let summary = report.summary(Path::new(HOME));
        assert_eq!(summary.flash, None);
        assert_eq!(
            summary.notice.as_deref(),
            Some(
                "Nothing was moved. 2 items aren't in their folders any more, so they stayed on \
                 the Drop Stack."
            )
        );
    }

    #[test]
    fn several_reasons_are_counted() {
        let mut mixed = report(
            5,
            &[
                ("a", Reason::Missing),
                ("b", Reason::Skipped),
                ("c", Reason::Missing),
                ("d", Reason::Failed),
            ],
        );
        mixed.outcome.problems = vec!["Couldn't move “d”: permission denied".into()];
        assert_eq!(
            told(&mixed),
            (
                "Moved 5 of 9 items. Still on the Drop Stack: 2 missing, 1 skipped, 1 failed. \
                 Couldn't move “d”: permission denied."
                    .into(),
                true
            )
        );
    }

    #[test]
    fn failures_say_why() {
        let mut failed = report(1, &[("d", Reason::Failed)]);
        failed.outcome.problems = vec!["Couldn't move “d”: permission denied".into()];
        assert_eq!(
            told(&failed).0,
            "Moved 1 of 2 items. Couldn't move “d”: permission denied. It stayed on the Drop \
             Stack."
        );
        // A note about a file that did arrive.
        let mut noted = report(1, &[]);
        noted.outcome.problems = vec!["Left out 1 special file in “d”".into()];
        assert_eq!(
            told(&noted),
            ("Left out 1 special file in “d”.".into(), true)
        );
    }

    #[test]
    fn it_speaks_german() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            let one = report(8, &[("Pictures/Receipts/a.jpg", Reason::Missing)]);
            assert_eq!(
                told(&one).0,
                "8 von 9 Objekten verschoben. „a.jpg“ ist nicht mehr in „Pictures › Receipts“ \
                 und bleibt auf dem Drop Stack."
            );
            let skipped = report(0, &[("a", Reason::Skipped), ("b", Reason::Skipped)]);
            assert_eq!(
                told(&skipped).0,
                "Nichts wurde verschoben. 2 Objekte wurden übersprungen und bleiben auf dem \
                 Drop Stack."
            );
        });
    }
}
