//! The Drop Stack (docs/specs/43-drop-stack.md): a place at the bottom of
//! the sidebar where files from many folders wait to be delivered to one.
//!
//! `nf_core::drop_stack` holds the rules. Here are the app's one stack and
//! its file ([`store`]), adding to it ([`add`]), and what the sidebar shows:
//! the panel ([`panel`]) with its groups (`rows.rs`), dragging them out
//! (`drag_out.rs`), the folded section (`folded.rs`) with the rules for
//! opening its panel (`hover.rs`), and the rail's button (`popover.rs`).
//! The commands and the delivery are in `workspace/drop_stack.rs`.

mod add;
mod drag_out;
mod folded;
mod hover;
pub mod panel;
mod popover;
mod rows;
pub mod store;

pub use add::{add, NOT_TO_REMOTE, REMOTE};
pub use store::init;
