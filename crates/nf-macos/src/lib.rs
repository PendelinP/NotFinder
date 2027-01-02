//! Safe wrappers around macOS APIs. No UI code. See docs/ARCHITECTURE.md.

pub mod about;
pub mod bitmap;
pub mod cloud_helper;
pub mod coordinate;
pub mod default_handler;
pub mod dock_icon;
pub mod drag;
pub mod eject;
pub mod file_meta;
pub mod files;
pub mod finder;
pub mod helper_message;
pub mod icons;
pub mod image_props;
pub mod key_window;
mod links;
pub mod media;
pub mod menus;
pub mod netfs;
pub mod open_with;
pub mod pasteboard;
pub mod pdf;
pub mod promises;
#[cfg(any(test, feature = "test-support"))]
pub mod provider;
pub mod quicklook;
pub mod quit;
pub mod services;
pub mod sounds;
pub mod synthetic;
pub mod thumbnail;
pub mod tools;
pub mod workspace;

pub use bitmap::ImagePixels;
pub use files::alias_folder;
pub use icons::{icon_for_path, IconPixels};
pub use workspace::{is_package, open_path, reveal_in_finder};
