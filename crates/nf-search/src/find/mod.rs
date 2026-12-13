//! Find Files (spec 40 F32): a search of one folder by name, contained
//! text, date and size, the engine behind the Find Files tab.
//!
//! * [`spec`] — what a search looks for, and pattern lists
//! * [`walk`] — the parallel folder walk and the job it fills
//! * [`content`] — reading files for "contained text"

pub mod content;
pub mod spec;
pub mod walk;

pub use spec::{pattern_list, DateField, DateFilter, FindSpec};
pub use walk::{run, FindJob};
