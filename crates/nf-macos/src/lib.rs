//! Safe wrappers around macOS APIs. No UI code. See docs/ARCHITECTURE.md.

pub mod about;
pub mod cloud_helper;
pub mod default_handler;
pub mod dock_icon;
pub mod eject;
pub mod icons;
pub mod services;
pub mod workspace;

pub use icons::{icon_for_path, IconPixels};
pub use workspace::{is_package, open_path, reveal_in_finder};
