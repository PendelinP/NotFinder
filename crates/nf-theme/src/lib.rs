//! Themes: the color model, built-in presets and persistence. No UI code;
//! the app bridges these plain RGBA values to GPUI colors (`theme.rs`).
//!
//! A theme is 11 core colors ([`Palette`], docs/specs/33-themes.md). The UI
//! uses named roles ([`ThemeColors`]) derived from them in [`roles`].

pub mod color;
pub mod config;
pub mod palette;
pub mod presets;
pub mod roles;
pub mod theme;

pub use color::Rgba;
pub use palette::Palette;
pub use roles::ThemeColors;
pub use theme::{Appearance, Theme};
