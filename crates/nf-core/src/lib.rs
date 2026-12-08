//! NotFinder core: everything about files and folders that does not need a UI.
//!
//! Keep modules small and focused (see docs/ARCHITECTURE.md). Every module
//! here must be unit-testable without a window.

pub mod cloud;
pub mod dir_size;
pub mod entry;
pub mod format;
pub mod icon_key;
pub mod kind;
pub mod listing;
pub mod natural;
pub mod ops;
pub mod places;
pub mod sort;
pub mod space;
pub mod subfolders;
pub mod text_sniff;
pub mod vfs;
pub mod volumes;
pub mod watch;

pub use entry::Entry;
pub use listing::{list_dir, list_names, ListError};
pub use sort::{arrange, Arrangement, SortDirection, SortKey, SortSpec};
