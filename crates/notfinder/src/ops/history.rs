//! Undo and redo of file operations (spec 20 "Undo and redo"): one
//! history for the app, run as background jobs ("Undoing Move of 3
//! items"), each recording its own inverse on the other stack.

use std::path::PathBuf;

use gpui::App;
use nf_core::drop_stack::{redone, undone, Group};
use nf_core::ops::journal::Step;
use nf_core::ops::undo::{message, reverse, Direction, Reversal};
use nf_core::ops::Record;
use nf_i18n::{tf, tr};

use super::{ops, run_job, SystemTrash};

/// Record a finished operation (clears the redo stack).
pub fn record(cx: &mut App, record: Record) {
    log::debug!("recorded for undo: {}", record.label);
    // Disk usage scans follow the Trash themselves; anything else they
    // can only flag as out of date (spec 40 F28).
    let changed: Vec<PathBuf> = record
        .steps
        .iter()
        .filter(|s| !matches!(s, Step::Trashed { .. }))
        .flat_map(touched)
        .collect();
    crate::disk_usage::store::note_changed(&changed, cx);
    crate::duplicates::store::note_changed(&changed, cx);
    let replaced = record.steps.iter().flat_map(touched).collect();
    crate::compare::note_changed(replaced, tagged(&record.steps), cx);
    ops(cx).update(cx, |ops, _| ops.journal.record(record));
    crate::drop_stack::store::check_presence(cx);
    // The search index refreshes sooner after file operations (spec 30 §1).
    crate::palette::index_service::note_file_operation(cx);
}

/// Undo or redo the most recent entry; `refresh` runs afterwards (the
/// caller re-lists its panes).
pub fn step(direction: Direction, cx: &mut App, refresh: impl FnOnce(&mut App) + 'static) {
    let ops = ops(cx);
    let record = ops.update(cx, |ops, _| match direction {
        Direction::Undo => ops.journal.take_undo(),
        Direction::Redo => ops.journal.take_redo(),
    });
    let Some(record) = record else {
        crate::notices::show(
            cx,
            match direction {
                Direction::Undo => tr("Nothing to undo"),
                Direction::Redo => tr("Nothing to redo"),
            },
        );
        return;
    };
    let label = match direction {
        Direction::Undo => tf!("Undoing {}", record.label),
        Direction::Redo => tf!("Redoing {}", record.label),
    };
    run_job(
        cx,
        label,
        move |progress, cancel| {
            let reversal = reverse(&record, &SystemTrash, progress, cancel);
            let on_stack = drop_stack_change(direction, &record, &reversal);
            (record, reversal, on_stack)
        },
        move |(record, reversal, (back, off)), cx| {
            crate::drop_stack::store::follow_undo(cx, &back, &off);
            let touched: Vec<PathBuf> = record.steps.iter().flat_map(touched).collect();
            crate::disk_usage::store::note_changed(&touched, cx);
            crate::duplicates::store::note_changed(&touched, cx);
            crate::compare::note_changed(touched, tagged(&record.steps), cx);
            let (text, is_error) = message(direction, &record.label, &reversal);
            let sound = super::sounds::for_reversal(&reversal.inverse);
            ops.update(cx, |ops, _| match direction {
                Direction::Undo => ops.journal.push_redo(reversal.inverse),
                Direction::Redo => ops.journal.push_undo(reversal.inverse),
            });
            if is_error {
                crate::notices::show_error(cx, text);
            } else {
                crate::notices::show(cx, text);
                if let Some(sound) = sound {
                    super::sounds::play(sound, cx);
                }
            }
            refresh(cx);
        },
    );
}

/// What an undone delivery puts back on the Drop Stack, and what a redone
/// one takes off it again (spec 43). Blocks.
fn drop_stack_change(
    direction: Direction,
    record: &Record,
    reversal: &Reversal,
) -> (Vec<Group>, Vec<Group>) {
    let complete = reversal.failures.is_empty()
        && !reversal.cancelled
        && reversal.changed + reversal.moved == 0;
    match direction {
        Direction::Undo => (undone(&record.from_stack), Vec::new()),
        Direction::Redo => (Vec::new(), redone(&record.from_stack, complete)),
    }
}

/// The items that got other tags. They are the same ones as before.
fn tagged(steps: &[Step]) -> Vec<PathBuf> {
    let path = |step: &Step| match step {
        Step::Tagged { path, .. } => Some(path.clone()),
        _ => None,
    };
    steps.iter().filter_map(path).collect()
}

/// The paths a step changed.
fn touched(step: &Step) -> Vec<PathBuf> {
    match step {
        Step::Created { path, .. } => vec![path.clone()],
        Step::Moved { from, to, .. } | Step::Renamed { from, to } => {
            vec![from.clone(), to.clone()]
        }
        Step::Trashed { original, .. } => vec![original.clone()],
        Step::PartlyMoved { source, dest, .. } => vec![source.clone(), dest.clone()],
        // Tags change neither sizes nor contents.
        Step::Tagged { .. } => Vec::new(),
    }
}
