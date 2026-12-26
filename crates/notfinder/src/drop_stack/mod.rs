//! The Drop Stack (docs/specs/42-drop-stack.md): a place at the bottom of
//! the sidebar where files from many folders wait to be delivered to one.
//!
//! `nf_core::drop_stack` holds the rules. Here are the app's one stack and
//! its file ([`store`]) and adding to it ([`add`]).

mod add;
pub mod store;

pub use add::add;
pub use store::init;
