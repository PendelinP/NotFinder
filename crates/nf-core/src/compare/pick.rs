//! What to copy to bring the copy up to date: the files the button selects
//! in the master, and what it leaves out, with the reason.

use super::pairs::{Comparison, Pair};
use super::side::Side;
use super::status::Status;

/// Why something that isn't the same is left for the user to decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeftOut {
    /// The copy was changed later: copying would replace the newer version.
    NewerInCopy,
    /// The size is the same, so it is probably the same file.
    OnlyDateDiffers,
    /// Copying replaces a folder as a whole, with everything that is only
    /// in the copy.
    FolderOnBothSides,
    /// A folder on one side, a file on the other.
    FolderAndFile,
    /// The copy has the same file under another name.
    Renamed,
    /// It wasn't compared, or couldn't be read.
    NotCompared,
    /// It would be selected, but it isn't in the list: a hidden file, or the
    /// filter doesn't match.
    NotShown,
}

impl LeftOut {
    pub const ALL: [LeftOut; 7] = [
        LeftOut::NewerInCopy,
        LeftOut::OnlyDateDiffers,
        LeftOut::FolderOnBothSides,
        LeftOut::FolderAndFile,
        LeftOut::Renamed,
        LeftOut::NotCompared,
        LeftOut::NotShown,
    ];
}

/// The answer of [`Comparison::to_copy`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToCopy {
    /// Positions in the master's entries, in the order of the rows.
    pub items: Vec<usize>,
    /// How many are left out for each reason, in the order of
    /// [`LeftOut::ALL`]. What is only in the copy isn't among them: there is
    /// nothing to copy.
    pub left_out: Vec<(LeftOut, usize)>,
}

impl Comparison {
    /// What brings the copy (right) up to date with the master (left):
    /// everything that is missing there, older versions, and different files
    /// whose dates don't tell which one is newer. `is_shown`
    /// says which rows are in the lists: nothing else is selected.
    pub fn to_copy(&self, master: &Side, is_shown: impl Fn(&Pair) -> bool) -> ToCopy {
        let mut picked = ToCopy::default();
        let mut counts = [0; LeftOut::ALL.len()];
        for pair in &self.pairs {
            let shown = is_shown(pair);
            let reason = match reason_to_leave(pair, master) {
                None => continue,
                Some(None) if shown => {
                    picked.items.extend(pair.left);
                    continue;
                }
                Some(None) => LeftOut::NotShown,
                Some(Some(reason)) if shown => reason,
                Some(Some(_)) => continue,
            };
            counts[reason as usize] += 1;
        }
        picked.left_out = LeftOut::ALL
            .into_iter()
            .zip(counts)
            .filter(|(_, count)| *count > 0)
            .collect();
        picked
    }
}

/// `None`: there is nothing to copy. `Some(None)`: copy it.
fn reason_to_leave(pair: &Pair, master: &Side) -> Option<Option<LeftOut>> {
    let is_folder = pair.left.is_some_and(|ix| master.entries[ix].is_dir);
    match pair.status {
        Status::Same | Status::OnlyRight | Status::Ignored => None,
        Status::OnlyLeft | Status::LeftNewer | Status::SizeDiffers => Some(None),
        Status::RightNewer => Some(Some(LeftOut::NewerInCopy)),
        Status::DateDiffers if !is_folder => Some(Some(LeftOut::OnlyDateDiffers)),
        Status::KindDiffers => Some(Some(LeftOut::FolderAndFile)),
        Status::NotChecked | Status::ContentsDiffer | Status::DateDiffers if is_folder => {
            Some(Some(LeftOut::FolderOnBothSides))
        }
        Status::ContentsDiffer => Some(None),
        Status::Renamed => Some(Some(LeftOut::Renamed)),
        Status::NotChecked | Status::DateDiffers | Status::Unknown => {
            Some(Some(LeftOut::NotCompared))
        }
    }
}
