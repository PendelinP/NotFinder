//! Themes: the color model, built-in presets and persistence. No UI code;
//! the app bridges these plain RGBA values to GPUI colors.

pub mod color;
pub mod config;
pub mod presets;
pub mod theme;

pub use color::Rgba;
pub use config::{load_config, save_config, ThemeConfig};
pub use theme::{Appearance, Theme, ThemeColors};
