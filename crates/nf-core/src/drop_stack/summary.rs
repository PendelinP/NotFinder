//! What a delivery says when it is done (docs/specs/42-drop-stack.md
//! "Summary"). Pure.

use std::path::Path;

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

const STAYED: &str = "stayed on the Drop Stack";

impl Report {
    pub fn summary(&self, dest: &Path, home: &Path) -> Summary {
        let arrived = self.outcome.placed.len();
        let total = arrived + self.stayed.len();
        let verb = self.verb();
        let flash = (arrived > 0).then(|| format!("{verb} {}", items(arrived)));
        let problems = &self.outcome.problems;
        let problem = problems
            .first()
            .map(|first| sentence(with_more(first.clone(), problems.len())));
        let mut text = Vec::new();
        if !self.stayed.is_empty() {
            text.push(if arrived == 0 {
                format!("Nothing was {}.", verb.to_lowercase())
            } else {
                format!("{verb} {arrived} of {}.", items(total))
            });
            let stayed = self.by_reason();
            match stayed.as_slice() {
                [(Reason::Failed, files)] => {
                    text.extend(problem);
                    text.push(match files.len() {
                        1 => format!("It {STAYED}."),
                        n => format!("{} {STAYED}.", items(n)),
                    });
                }
                [(reason, files)] => {
                    text.push(one_reason(reason, files, dest, home));
                    text.extend(problem);
                }
                _ => {
                    text.push(several_reasons(&stayed, dest));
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
            flash,
            notice: (!text.is_empty()).then(|| text.join(" ")),
            is_error: !problems.is_empty() || !self.stayed.iter().all(|(_, r)| own_choice(r)),
        }
    }

    fn verb(&self) -> &'static str {
        let placed = &self.outcome.placed;
        let copies = placed
            .iter()
            .filter(|p| matches!(p.how, How::Copied(_)))
            .count();
        match (placed.len(), self.mode) {
            (0, Some(Mode::Copy)) => "Copied",
            (0, Some(Mode::Move)) => "Moved",
            (0, None) => "Delivered",
            (n, _) if copies == n => "Copied",
            _ if copies == 0 => "Moved",
            _ => "Delivered",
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
fn one_reason(reason: &Reason, files: &[&Path], dest: &Path, home: &Path) -> String {
    let dest = display_name(dest);
    if let [file] = files {
        let name = format!("“{}”", display_name(file));
        return match reason {
            Reason::Missing => {
                let folder = file.parent().unwrap_or(Path::new("/"));
                let folder = folder_label(folder, home);
                format!("{name} isn't in “{folder}” any more, so it {STAYED}.")
            }
            Reason::NotConnected(drive) => {
                format!("{name} is on “{drive}”, which isn't connected, so it {STAYED}.")
            }
            Reason::AlreadyThere => format!("{name} is already in “{dest}”, so it {STAYED}."),
            Reason::IntoItself => format!("{name} can't go into itself, so it {STAYED}."),
            Reason::Skipped => format!("{name} was skipped and {STAYED}."),
            Reason::Cancelled | Reason::Failed => format!("{name} {STAYED}."),
        };
    }
    let n = items(files.len());
    match reason {
        Reason::Missing => format!("{n} aren't in their folders any more, so they {STAYED}."),
        Reason::NotConnected(drive) => {
            format!("{n} are on “{drive}”, which isn't connected, so they {STAYED}.")
        }
        Reason::AlreadyThere => format!("{n} are already in “{dest}”, so they {STAYED}."),
        Reason::IntoItself => format!("{n} can't go into themselves, so they {STAYED}."),
        Reason::Skipped => format!("{n} were skipped and {STAYED}."),
        Reason::Cancelled | Reason::Failed => format!("{n} {STAYED}."),
    }
}

/// "4 items stayed on the Drop Stack: 3 are missing, 1 was skipped."
fn several_reasons(stayed: &Stayed, dest: &Path) -> String {
    let total: usize = stayed.iter().map(|(_, files)| files.len()).sum();
    let parts: Vec<String> = stayed
        .iter()
        .map(|(reason, files)| {
            let n = files.len();
            let (is, was) = if n == 1 {
                ("is", "was")
            } else {
                ("are", "were")
            };
            match reason {
                Reason::Missing => format!("{n} {is} missing"),
                Reason::NotConnected(drive) => {
                    format!("{n} {is} on “{drive}”, which isn't connected")
                }
                Reason::AlreadyThere => format!("{n} {is} already in “{}”", display_name(dest)),
                Reason::IntoItself => format!("{n} can't go into the folder"),
                Reason::Skipped => format!("{n} {was} skipped"),
                Reason::Cancelled => format!("{n} {was} not reached"),
                Reason::Failed => format!("{n} failed"),
            }
        })
        .collect();
    format!("{} {STAYED}: {}.", items(total), parts.join(", "))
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
        let dest = PathBuf::from(HOME).join("Documents/Taxes 2026");
        let summary = report.summary(&dest, Path::new(HOME));
        (summary.notice.unwrap_or_default(), summary.is_error)
    }

    #[test]
    fn all_arrived() {
        let summary = report(8, &[]).summary(Path::new("/d"), Path::new(HOME));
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
                "Moved 8 of 9 items. “a.jpg” is already in “Taxes 2026”, so it stayed on the \
                 Drop Stack."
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
        let summary = report.summary(Path::new("/d"), Path::new(HOME));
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
                "Moved 5 of 9 items. 4 items stayed on the Drop Stack: 2 are missing, 1 was \
                 skipped, 1 failed. Couldn't move “d”: permission denied."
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
}
