//! The Dock icon background (docs/specs/33-themes.md §5): the setting and
//! the pixel rules that recolour the bundled base artwork.
//!
//! NotFinder's artwork is a white folder and a glowing warm slash on a deep
//! violet squircle, so the *background* is the cool, saturated part of the
//! icon (the spec's rule was written for a light squircle; the intent, "keep
//! the shape, margin, corner radius and logo, recolour the background", is
//! the same). A pixel counts as background when it is not fully
//! transparent, blue is its strongest channel and it is saturated
//! (brightest − darkest channel > 26). Everything else (the white folder,
//! the warm slash, the transparent margin) is left untouched.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::color::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppIconMode {
    /// The bundle's own icon, untouched.
    #[default]
    Default,
    /// The background recoloured.
    Color,
    /// The background filled with a user image.
    Image,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIcon {
    pub mode: AppIconMode,
    pub color: Option<Rgba>,
    /// The copy of the user's image in the support folder.
    pub image: Option<PathBuf>,
}

impl AppIcon {
    pub fn color(color: Rgba) -> Self {
        AppIcon {
            mode: AppIconMode::Color,
            color: Some(color.opaque()),
            image: None,
        }
    }

    pub fn image(path: PathBuf) -> Self {
        AppIcon {
            mode: AppIconMode::Image,
            color: None,
            image: Some(path),
        }
    }

    /// Read the stored setting; anything incomplete is Default.
    pub fn from_value(value: Option<&Value>) -> Self {
        let Some(icon) = value.and_then(|v| serde_json::from_value::<AppIcon>(v.clone()).ok())
        else {
            return AppIcon::default();
        };
        match icon.mode {
            AppIconMode::Color if icon.color.is_some() => icon,
            AppIconMode::Image if icon.image.is_some() => icon,
            _ => AppIcon::default(),
        }
    }
}

/// Whether a base-artwork pixel (RGBA) belongs to the recolourable
/// background.
pub fn is_background(px: [u8; 4]) -> bool {
    let [r, g, b, a] = px;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    a > 0 && b >= r && b >= g && max - min > 26
}

/// Recolour the background of an RGBA buffer: each background pixel becomes
/// `color` scaled by its brightness relative to the brightest background
/// pixel (so the artwork's gradient is kept), with its own alpha.
pub fn recolor(rgba: &mut [u8], color: Rgba) {
    let reference = rgba
        .chunks_exact(4)
        .filter(|px| is_background([px[0], px[1], px[2], px[3]]))
        .map(|px| px[0].max(px[1]).max(px[2]))
        .max()
        .unwrap_or(255)
        .max(1) as f32;
    for px in rgba.chunks_exact_mut(4) {
        if !is_background([px[0], px[1], px[2], px[3]]) {
            continue;
        }
        let k = (px[0].max(px[1]).max(px[2]) as f32 / reference).min(1.0);
        px[0] = (color.r as f32 * k).round() as u8;
        px[1] = (color.g as f32 * k).round() as u8;
        px[2] = (color.b as f32 * k).round() as u8;
    }
}

/// Fill the background of `base` with the pixel at the same position of
/// `image` (same size, already scaled to cover), keeping `base`'s alpha.
pub fn fill_with_image(base: &mut [u8], image: &[u8]) {
    for (px, src) in base.chunks_exact_mut(4).zip(image.chunks_exact(4)) {
        if is_background([px[0], px[1], px[2], px[3]]) {
            px[0] = src[0];
            px[1] = src[1];
            px[2] = src[2];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VIOLET_LIGHT: [u8; 4] = [0xb0, 0x90, 0xf0, 0xff];
    const VIOLET_DEEP: [u8; 4] = [0x30, 0x20, 0x78, 0xff];
    const FOLDER_WHITE: [u8; 4] = [0xf4, 0xf2, 0xff, 0xff];
    const SLASH_ORANGE: [u8; 4] = [0xff, 0x90, 0x40, 0xff];
    const MARGIN: [u8; 4] = [0x50, 0x30, 0xa0, 0x00];

    #[test]
    fn classifies_the_artwork() {
        assert!(is_background(VIOLET_LIGHT));
        assert!(is_background(VIOLET_DEEP));
        assert!(!is_background(FOLDER_WHITE));
        assert!(!is_background(SLASH_ORANGE));
        assert!(!is_background(MARGIN));
    }

    #[test]
    fn recolouring_keeps_the_gradient_and_the_logo() {
        let mut buf: Vec<u8> = [
            VIOLET_LIGHT,
            VIOLET_DEEP,
            FOLDER_WHITE,
            SLASH_ORANGE,
            MARGIN,
        ]
        .concat();
        recolor(&mut buf, Rgba::hex(0x20c040));
        // The brightest background pixel gets exactly the colour.
        assert_eq!(&buf[0..4], &[0x20, 0xc0, 0x40, 0xff]);
        // The deep one is darker by 0x78 / 0xf0 = 0.5.
        assert_eq!(&buf[4..8], &[0x10, 0x60, 0x20, 0xff]);
        assert_eq!(&buf[8..12], &FOLDER_WHITE);
        assert_eq!(&buf[12..16], &SLASH_ORANGE);
        assert_eq!(&buf[16..20], &MARGIN);
    }

    #[test]
    fn image_fill_keeps_alpha() {
        let mut base: Vec<u8> = [[0x30, 0x20, 0x78, 0x80], FOLDER_WHITE].concat();
        let image = [[1, 2, 3, 255], [4, 5, 6, 255]].concat();
        fill_with_image(&mut base, &image);
        assert_eq!(&base[0..4], &[1, 2, 3, 0x80]);
        assert_eq!(&base[4..8], &FOLDER_WHITE);
    }

    #[test]
    fn loading() {
        let icon = AppIcon::color(Rgba::hex(0x112233));
        let value = serde_json::to_value(&icon).unwrap();
        assert_eq!(AppIcon::from_value(Some(&value)), icon);
        let incomplete = json!({ "mode": "image" });
        assert_eq!(AppIcon::from_value(Some(&incomplete)), AppIcon::default());
        assert_eq!(AppIcon::from_value(Some(&json!(3))), AppIcon::default());
    }
}
