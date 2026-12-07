//! Safe wrappers around macOS APIs. No UI code. See docs/ARCHITECTURE.md.

pub mod cloud_helper;
pub mod eject;
pub mod icons;
pub mod workspace;

pub use icons::{icon_for_path, IconPixels};
pub use workspace::{is_package, open_path, reveal_in_finder};
