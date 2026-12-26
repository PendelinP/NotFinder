//! The Drop Stack (docs/specs/42-drop-stack.md): a place at the bottom of
//! the sidebar where files from many folders wait to be delivered to one.
//!
//! `nf_core::drop_stack` holds the rules. Here are the app's one stack and
//! its file ([`store`]) and adding to it ([`add`]). The panel comes next. The commands and the delivery are in
//! `workspace/drop_stack.rs`.

mod add;
pub mod store;

pub use add::{add, NOT_TO_REMOTE, REMOTE};
pub use store::init;
