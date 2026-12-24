//! Which file operations make a sound, and which one (spec 20 "Sounds").

use gpui::App;
use nf_core::ops::{Outcome, Record, Step};
pub use nf_macos::sounds::Sound;

/// Play `sound`, unless Sounds is off (General › Explorer).
pub fn play(sound: Sound, cx: &App) {
    if crate::prefs::prefs(cx).explorer.sounds {
        cx.background_executor()
            .spawn(async move { nf_macos::sounds::play(sound) })
            .detach();
    }
}

/// A copy or move: only when all of it worked. A cancelled one says so in
/// a notice, one with problems in the error toast.
pub fn for_transfer(outcome: &Outcome) -> Option<Sound> {
    let done = !outcome.placed.is_empty() && outcome.problems.is_empty() && !outcome.cancelled;
    done.then_some(Sound::Transferred)
}

/// An undo or redo, by what it did (its `inverse`): the Trash's sound when
/// something landed there, a move's when something was only put back. New
/// names and tags are silent, as they are the first time.
pub fn for_reversal(inverse: &Record) -> Option<Sound> {
    let steps = &inverse.steps;
    if steps.iter().any(|s| matches!(s, Step::Trashed { .. })) {
        return Some(Sound::Trashed);
    }
    steps
        .iter()
        .any(|s| {
            matches!(
                s,
                Step::Moved { .. } | Step::Created { .. } | Step::PartlyMoved { .. }
            )
        })
        .then_some(Sound::Transferred)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::ops::fingerprint::fingerprint;
    use nf_core::ops::transfer::{How, Placed};
    use std::path::Path;

    /// Fingerprints are part of the steps, but don't matter here.
    const MISSING: &str = "/dev/null/x";

    fn outcome() -> Outcome {
        Outcome {
            placed: vec![Placed {
                source: "/a/x".into(),
                dest: "/b/x".into(),
                how: How::Copied(fingerprint(Path::new(MISSING))),
            }],
            ..Outcome::default()
        }
    }

    fn record(steps: Vec<Step>) -> Record {
        let mut record = Record::new(String::new());
        record.steps = steps;
        record
    }

    fn trashed() -> Step {
        Step::Trashed {
            original: "/a/x".into(),
            in_trash: None,
        }
    }

    #[test]
    fn a_transfer_sounds_only_when_all_of_it_worked() {
        assert_eq!(for_transfer(&outcome()), Some(Sound::Transferred));
        assert_eq!(for_transfer(&Outcome::default()), None);
        let problem = Outcome {
            problems: vec!["Couldn't copy “y”".into()],
            ..outcome()
        };
        assert_eq!(for_transfer(&problem), None);
        let cancelled = Outcome {
            cancelled: true,
            ..outcome()
        };
        assert_eq!(for_transfer(&cancelled), None);
    }

    #[test]
    fn undo_sounds_like_what_it_did() {
        // Undoing a copy, or redoing Move to Trash.
        assert_eq!(for_reversal(&record(vec![trashed()])), Some(Sound::Trashed));
        // Undoing Move to Trash: the items are back.
        let back = record(Vec::new()).created(Path::new(MISSING));
        assert_eq!(for_reversal(&back), Some(Sound::Transferred));
    }

    #[test]
    fn undoing_a_rename_or_nothing_is_silent() {
        let renamed = Step::Renamed {
            from: "/a/x".into(),
            to: "/a/y".into(),
        };
        assert_eq!(for_reversal(&record(vec![renamed])), None);
        assert_eq!(for_reversal(&record(Vec::new())), None);
    }
}
