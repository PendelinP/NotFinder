//! Find Files (docs/specs/40-extended-features.md F32): a tab with a form
//! to search one folder by name, contained text, date and size, and the
//! hits listed below it as a results listing (F19).
//!
//! The search lives in `nf_search::find`; this module is the tab:
//!
//! * `form.rs`: the form as plain values, turned into a search (tested).
//! * `state.rs`: [`FindHandle`], the search shared by location, view and
//!   listing.
//! * `view.rs`: [`FindView`]: fields, starting and stopping, following
//!   the running search.
//! * `panel.rs`: the form's layout.

pub mod form;
mod panel;
mod state;
mod view;

pub use state::FindHandle;
pub use view::FindView;
