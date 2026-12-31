//! Themes: the color model, built-in presets and persistence. No UI code;
//! the app bridges these plain RGBA values to GPUI colors (`theme.rs`).
//!
//! A theme is 11 core colors ([`Palette`], docs/specs/33-themes.md) plus
//! the selected-row colours of F15/F16. The UI uses named roles
//! ([`ThemeColors`]) derived from them in [`roles`]. Everything else on
//! Settings › Customization (sidebar and row colours, menu style, Dock icon,
//! icon pack, matching the macOS appearance) is a [`Customization`], persisted
//! by [`config`]. What to paint with, stronger with "Increase contrast" on in
//! macOS, is its [`Look`].

pub mod app_icon;
pub mod appearance;
pub mod color;
pub mod config;
pub mod contrast;
pub mod customization;
pub mod list_rows;
pub mod menu;
pub mod palette;
pub mod presets;
pub mod roles;
pub mod sidebar;
pub mod swatches;
pub mod theme;

pub use app_icon::{AppIcon, AppIconMode};
pub use appearance::MatchAppearance;
pub use color::Rgba;
pub use contrast::Look;
pub use customization::Customization;
pub use list_rows::{RowColors, RowShade, RowShades};
pub use menu::MenuStyle;
pub use palette::Palette;
pub use roles::ThemeColors;
pub use sidebar::SidebarColor;
pub use theme::{Appearance, Theme};
