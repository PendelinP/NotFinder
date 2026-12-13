//! Find Duplicates (docs/specs/40-extended-features.md F29): a tab that
//! lists the files below a folder that have the same contents, set by set,
//! to select the extra copies and move them to the Trash.
//!
//! The search lives in `nf_core::duplicates`; this module is the tab:
//!
//! * `store.rs`: the searches of this session, shared by all tabs, and what
//!   file operations report to them.
//! * `view.rs`: the tab's view ([`DuplicatesView`]): state, selection,
//!   keys, commands, its events.
//! * `header.rs`: the bar above the list.
//! * `list.rs`: the list of sets and copies.
//! * `rows.rs`: the list's rows and texts as plain data (tested).
//! * `menu.rs`: a copy's right-click menu, the Select Duplicates menu.

mod header;
mod list;
mod menu;
pub mod rows;
pub mod store;
mod view;

pub use view::{DuplicatesEvent, DuplicatesView};
