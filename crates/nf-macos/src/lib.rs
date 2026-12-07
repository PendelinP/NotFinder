//! Safe wrappers around macOS APIs. No UI code. See docs/ARCHITECTURE.md.

pub mod drag;
pub mod files;
pub mod icons;
pub mod open_with;
pub mod pasteboard;
pub mod workspace;

pub use icons::{icon_for_path, IconPixels};
pub use workspace::{is_package, open_path, reveal_in_finder};
