//! The disk usage map's colours (F28 "Colours"): one per category, light
//! tints with dark text in light themes and deep tones with light text in
//! dark themes, so labels stay readable in every theme.

use gpui::{rgb, rgba, Hsla};
use nf_core::disk_usage::Category;

/// `(light theme, dark theme)` fill per category.
fn fills(category: Category) -> (u32, u32) {
    match category {
        Category::Video => (0xF5C4B3, 0x8F3A1E),
        Category::Image => (0xF4C0D1, 0x8E3354),
        Category::Audio => (0xCECBF6, 0x4F47A8),
        Category::Document => (0xB5D4F4, 0x1D5E9E),
        Category::Archive => (0xFAC775, 0x7E4C0E),
        Category::App => (0xC0DD97, 0x3B6D11),
        Category::Developer => (0x9FE1CB, 0x0F6650),
        Category::Other => (0xD3D1C7, 0x55544F),
    }
}

pub fn fill(category: Category, dark: bool) -> Hsla {
    let (light, deep) = fills(category);
    rgb(if dark { deep } else { light }).into()
}

/// The "smaller files", "more items" and "System and other" tiles: the
/// Other colour, fainter.
pub fn faint(dark: bool) -> Hsla {
    if dark {
        rgba(0x55544F99).into()
    } else {
        rgba(0xD3D1C7AA).into()
    }
}

/// Labels on a coloured tile.
pub fn label(dark: bool) -> Hsla {
    if dark {
        rgba(0xFFFFFFEB).into()
    } else {
        rgba(0x1A1A1AE6).into()
    }
}

/// The size under a label.
pub fn label_dim(dark: bool) -> Hsla {
    if dark {
        rgba(0xFFFFFFA6).into()
    } else {
        rgba(0x1A1A1A99).into()
    }
}
