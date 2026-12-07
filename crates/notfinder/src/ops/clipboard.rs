//! Copy, Cut and the pending cut (spec 20 "Copy, Cut and the pasteboard").
//!
//! Files go to the general pasteboard as file URLs. A cut is honoured only
//! while the pasteboard still holds exactly the cut files: NotFinder
//! remembers the pasteboard's change count at the time of the cut, so a
//! later Copy (here or in any other app) turns the next paste back into an
//! ordinary copy.

use std::path::PathBuf;

use gpui::{App, Context};

use super::Ops;

#[derive(Clone, Debug)]
pub struct CutState {
    pub paths: Vec<PathBuf>,
    pub change_count: isize,
}

impl Ops {
    /// Put `paths` on the pasteboard as files; `cut` marks them for a move.
    pub fn put_files(&mut self, paths: Vec<PathBuf>, cut: bool, cx: &mut Context<Self>) {
        let change_count = nf_macos::pasteboard::write_files(&paths);
        self.cut = cut.then_some(CutState {
            paths,
            change_count,
        });
        cx.notify();
    }

    /// The pending cut, if the pasteboard still holds it.
    pub fn current_cut(&self) -> Option<&CutState> {
        self.cut
            .as_ref()
            .filter(|cut| cut.change_count == nf_macos::pasteboard::change_count())
    }

    /// Whether a paste of `sources` should move them (they are the pending
    /// cut). Clears the cut either way once a paste consumed it.
    pub fn take_cut_for(&mut self, sources: &[PathBuf], change_count: isize, cx: &mut Context<Self>) -> bool {
        let Some(cut) = self.cut.take() else {
            return false;
        };
        cx.notify();
        let mut a = cut.paths.clone();
        let mut b = sources.to_vec();
        a.sort();
        b.sort();
        cut.change_count == change_count && a == b
    }
}

/// The status-bar pill while a cut is pending: "✂ 3 items to move".
pub fn cut_pill(cx: &App) -> Option<String> {
    let ops = cx.try_global::<super::OpsGlobal>()?.0.read(cx);
    let cut = ops.current_cut()?;
    Some(format!(
        "✂ {} to move",
        nf_core::ops::journal::items(cut.paths.len())
    ))
}
