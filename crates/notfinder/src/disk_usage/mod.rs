//! Disk usage (docs/specs/40-extended-features.md F28): a tab that shows
//! what takes up the space below a folder as a treemap, with a list of the
//! largest files under it.
//!
//! The scan and the layout live in `nf_core::disk_usage`; this module is
//! the tab:
//!
//! * `store.rs`: the scans of this session, shared by all tabs, and what
//!   file operations report to them.
//! * `view.rs`: the tab's view ([`DiskUsageView`]): state, selection,
//!   zooming (as tab navigation), its events.
//! * `map.rs`: the treemap canvas, hit testing, mouse.
//! * `header.rs`: the bar above the map, the legend below it.
//! * `list.rs`: the list of the largest items, the divider.
//! * `menu.rs`: an item's right-click menu.
//! * `colors.rs`: the category colours.

mod colors;
pub(crate) mod header;
pub(crate) mod list;
mod map;
pub mod menu;
pub mod store;
mod view;

pub use view::{DiskUsageEvent, DiskUsageView};
