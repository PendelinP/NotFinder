//! Find Duplicates (docs/specs/40-extended-features.md F29): the files below
//! a folder whose contents are the same byte for byte.
//!
//! A [`Search`] runs on threads of its own and keeps its result in memory;
//! nothing is written to disk.
//!
//! * `walk.rs`: the files worth comparing, from a parallel walk that reads
//!   each folder with `getattrlistbulk` (as the disk usage scan) and leaves
//!   out what must never be offered for deletion.
//! * `compare.rs`: files grouped by size, then by the SHA-256 of their first
//!   16 KB, then of the whole file.
//! * `sets.rs`: the result ([`DuplicateSet`]), Select Duplicates ([`Keep`]),
//!   removals and totals.
//! * `search.rs`: a running or finished search.

mod compare;
mod search;
mod sets;
mod walk;

pub use search::{Phase, Progress, Search};
pub use sets::{
    remove_paths, select_duplicates, sort_sets, totals, whole_sets, DupFile, DuplicateSet, Keep,
    Totals,
};
pub use walk::MIN_SIZE;
