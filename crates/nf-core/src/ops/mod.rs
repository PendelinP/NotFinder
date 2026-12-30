//! File operations (docs/specs/20-file-operations.md, spec 40 F03/F08/F10):
//! naming rules, paste planning, the transfer engine, the undo journal,
//! renames, new items, links, archives.
//!
//! Safety rules every module here keeps:
//! * never overwrite: exclusive renames (`renamex_np` + `RENAME_EXCL`) and
//!   exclusive creation; Replace sends the old item to the Trash first;
//! * never show a half-written item under its final name (staging);
//! * undo never destroys user changes (fingerprints, Trash not delete).
//!
//! Everything that touches the disk blocks: call it off the UI thread.

pub mod archive;
pub mod batch;
mod copy;
pub mod create;
pub mod fingerprint;
mod flush;
pub mod journal;
pub mod naming;
pub mod plan;
pub mod progress;
mod quarantine;
pub mod remove;
pub mod rename;
pub mod sys;
pub mod tagging;
pub mod transfer;
pub mod trash;
pub mod undo;
mod zip_scan;

pub use journal::{Journal, Record, Step};
pub use progress::{CancelToken, Progress, ProgressSnapshot};
pub use transfer::{Mode, NamePolicy, Outcome};
pub use trash::Trash;
