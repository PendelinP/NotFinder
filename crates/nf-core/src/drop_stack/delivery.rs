//! Delivering files of the Drop Stack into a folder. [`plan`] sorts out
//! what can go, what has to be asked and what stays; [`settle`] applies the
//! answers; [`run`] does it with the transfer engine and reports, file by
//! file, what arrived. Only what arrived leaves the stack.
//!
//! Nothing is replaced without a question. Two files of the stack may have
//! the same name, so a name also counts as taken when an earlier file of
//! the same delivery is about to get it.

use std::collections::{HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use nf_i18n::{tf, tr};
use unicode_normalization::UnicodeNormalization;

use super::presence::Presence;
use crate::ops::plan::{self, Answer, Disposition};
use crate::ops::progress::{CancelToken, Progress};
use crate::ops::sys;
use crate::ops::transfer::{self, How, Item, Mode, NamePolicy, Outcome, Request};
use crate::ops::trash::Trash;
use crate::ops::Record;

/// Why a file stayed on the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Renamed, moved or deleted since it was added.
    Missing,
    /// On this drive, which isn't there now.
    NotConnected(String),
    /// A move into the folder it is in.
    AlreadyThere,
    /// A folder into itself or something inside it.
    IntoItself,
    /// Skip, in the conflict dialog.
    Skipped,
    /// Not reached before the delivery was cancelled.
    Cancelled,
    /// The outcome's problems say why.
    Failed,
}

/// Who has the name a file would get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// An item in the folder.
    InFolder,
    /// A file delivered before it.
    OnTheWay,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Go(NamePolicy),
    Ask(Conflict),
    Stay(Reason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub source: PathBuf,
    pub name: String,
    pub mode: Mode,
    pub step: Step,
}

/// Plan a delivery into `dest` (blocks). Without a forced mode it is like
/// any other drag: files on the same drive move, others are copied.
pub fn plan(sources: &[PathBuf], dest: &Path, force: Option<Mode>) -> Vec<Planned> {
    let dest_dev = sys::device_of(dest).ok();
    let case_matters = sys::case_sensitive(dest);
    let mut coming = HashSet::new();
    inner_first(sources)
        .into_iter()
        .filter_map(|source| {
            let mode = force.unwrap_or_else(|| match std::fs::symlink_metadata(&source) {
                Ok(meta) if Some(meta.dev()) == dest_dev => Mode::Move,
                _ => Mode::Copy,
            });
            let planned = plan::plan(std::slice::from_ref(&source), dest, mode).pop()?;
            let step = match (Presence::of(&source), planned.disposition) {
                (Presence::Missing, _) => Step::Stay(Reason::Missing),
                (Presence::NotConnected(drive), _) => Step::Stay(Reason::NotConnected(drive)),
                (Presence::Here, Disposition::LeftOut) => Step::Stay(Reason::IntoItself),
                (Presence::Here, Disposition::AlreadyThere) => Step::Stay(Reason::AlreadyThere),
                (Presence::Here, Disposition::BesideOriginal) => Step::Go(NamePolicy::CopyName),
                (Presence::Here, Disposition::Free | Disposition::Taken) => {
                    if !coming.insert(name_key(&planned.name, case_matters)) {
                        Step::Ask(Conflict::OnTheWay)
                    } else if planned.disposition == Disposition::Taken {
                        Step::Ask(Conflict::InFolder)
                    } else {
                        Step::Go(NamePolicy::Own)
                    }
                }
            };
            Some(Planned {
                source,
                name: planned.name,
                mode,
                step,
            })
        })
        .collect()
}

/// Names that are one and the same on the destination's volume.
fn name_key(name: &str, case_matters: bool) -> String {
    if case_matters {
        name.nfc().collect()
    } else {
        name.to_lowercase().nfc().collect()
    }
}

/// `sources` in their order, but a file ahead of a folder it is in: once
/// that folder has moved, the file isn't at its path any more.
fn inner_first(sources: &[PathBuf]) -> Vec<PathBuf> {
    let all: HashSet<&Path> = sources.iter().map(PathBuf::as_path).collect();
    let is_inner = |path: &Path| path.ancestors().skip(1).any(|a| all.contains(a));
    let (mut inner, rest) = sources
        .iter()
        .cloned()
        .partition::<Vec<_>, _>(|path| is_inner(path));
    inner.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    inner.extend(rest);
    inner
}

/// The files to ask about, as indexes into the plan: first the names that
/// are taken in the folder, then those that are taken by another file of
/// the delivery.
pub fn questions(planned: &[Planned]) -> Vec<usize> {
    let asked = |conflict: Conflict| {
        planned
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.step == Step::Ask(conflict))
            .map(|(i, _)| i)
    };
    asked(Conflict::InFolder)
        .chain(asked(Conflict::OnTheWay))
        .collect()
}

/// Turn the questions of a plan into steps, with one answer for each of
/// [`questions`]. A missing answer counts as Skip.
///
/// Between two files of the delivery, Replace means "this one instead": it
/// goes the way the other one would have gone, and the other one stays on
/// the stack, untouched. If the other one was skipped in favour of an item
/// of the folder, nobody agreed to replace that item, so both are kept.
pub fn settle(planned: &mut [Planned], answers: &[Answer], case_matters: bool) {
    let answers: HashMap<usize, Answer> = questions(planned)
        .into_iter()
        .zip(answers.iter().copied())
        .collect();
    // Who is to get a name so far.
    let mut holders: HashMap<String, usize> = HashMap::new();
    for i in 0..planned.len() {
        let key = name_key(&planned[i].name, case_matters);
        let answer = answers.get(&i).copied().unwrap_or(Answer::Skip);
        let step = match (&planned[i].step, answer) {
            (Step::Ask(_), Answer::Skip) => Step::Stay(Reason::Skipped),
            (Step::Ask(_), Answer::KeepBoth) => Step::Go(NamePolicy::KeepBoth),
            (Step::Ask(Conflict::InFolder), Answer::Replace) => Step::Go(NamePolicy::Replace),
            (Step::Ask(Conflict::OnTheWay), Answer::Replace) => match holders.get(&key) {
                Some(&other) => {
                    std::mem::replace(&mut planned[other].step, Step::Stay(Reason::Skipped))
                }
                None => Step::Go(NamePolicy::KeepBoth),
            },
            (step, _) => step.clone(),
        };
        let first_or_instead = step != Step::Go(NamePolicy::KeepBoth)
            || planned[i].step == Step::Ask(Conflict::InFolder)
            || answer == Answer::Replace;
        if matches!(step, Step::Go(p) if p != NamePolicy::CopyName) && first_or_instead {
            holders.insert(key, i);
        }
        planned[i].step = step;
    }
}

/// How many files a settled plan sets in motion.
pub fn moving(planned: &[Planned]) -> usize {
    planned
        .iter()
        .filter(|p| matches!(p.step, Step::Go(_)))
        .count()
}

/// What a delivery did.
#[derive(Debug, Default)]
pub struct Report {
    pub outcome: Outcome,
    pub stayed: Vec<(PathBuf, Reason)>,
    /// How the files were to go, for the summary; `None` when some were to
    /// be moved and others copied.
    pub mode: Option<Mode>,
}

/// Deliver a settled plan (blocks). One file that fails doesn't stop the
/// others.
pub fn run(
    planned: &[Planned],
    dest: &Path,
    trash: &dyn Trash,
    progress: &Progress,
    cancel: &CancelToken,
) -> Report {
    let mut requests: Vec<Request> = Vec::new();
    for p in planned {
        let Step::Go(policy) = p.step else { continue };
        let item = Item {
            source: p.source.clone(),
            policy,
        };
        match requests.last_mut().filter(|r| r.mode == p.mode) {
            Some(request) => request.items.push(item),
            None => requests.push(Request {
                items: vec![item],
                dest: dest.to_path_buf(),
                mode: p.mode,
            }),
        }
    }
    let mut outcome = Outcome::default();
    for request in &requests {
        outcome.append(transfer::run(request, trash, progress, cancel));
        if outcome.cancelled {
            break;
        }
    }
    let arrived: HashSet<&PathBuf> = outcome.placed.iter().map(|p| &p.source).collect();
    let failed: HashSet<&PathBuf> = outcome.failed.iter().collect();
    let stayed = planned
        .iter()
        .filter(|p| !arrived.contains(&p.source))
        .map(|p| {
            let reason = match &p.step {
                Step::Stay(reason) => reason.clone(),
                _ if failed.contains(&p.source) => Reason::Failed,
                _ if outcome.cancelled => Reason::Cancelled,
                // Someone else moved it there meanwhile.
                _ => Reason::AlreadyThere,
            };
            (p.source.clone(), reason)
        })
        .collect();
    let same = planned.windows(2).all(|pair| pair[0].mode == pair[1].mode);
    let mode = planned.first().filter(|_| same).map(|p| p.mode);
    Report {
        outcome,
        stayed,
        mode,
    }
}

impl Report {
    /// The files that arrived, by where they came from: these leave the
    /// stack.
    pub fn delivered(&self) -> impl Iterator<Item = &PathBuf> {
        self.outcome.placed.iter().map(|p| &p.source)
    }

    /// The record that undoes the whole delivery at once.
    pub fn record(&self) -> Record {
        use crate::ops::journal::{copy_label, items, move_label};
        let placed = &self.outcome.placed;
        let copied = placed
            .iter()
            .filter(|p| matches!(p.how, How::Copied(_)))
            .count();
        let partial = placed
            .iter()
            .any(|p| matches!(p.how, How::PartlyMoved { .. }));
        let label = match placed.len() {
            _ if partial => tr("Partial move").to_string(),
            n if copied == n => copy_label(n),
            n if copied == 0 => move_label(n),
            n => tf!("Delivery of {}", items(n)),
        };
        Record::from_outcome(label, &self.outcome)
    }
}

#[cfg(test)]
#[path = "delivery_tests.rs"]
mod tests;
