//! "NotFinder Light", the light counterpart of the default theme.

use crate::color::Rgba;
use crate::palette::Palette;
use crate::theme::{Appearance, Theme};

pub const NAME: &str = "NotFinder Light";

pub fn theme() -> Theme {
    Theme {
        name: NAME.to_string(),
        appearance: Appearance::Light,
        palette: Palette {
            background: Rgba::hex(0xfcfcfd),
            sidebar: Rgba::hex(0xf1f1f4),
            surface: Rgba::hex(0xe6e7ee),
            hover: Rgba::hex(0xececf1),
            selected: Rgba::hex(0xd5def5),
            border: Rgba::hex(0xe2e2e8),
            strong_border: Rgba::hex(0xcacad3),
            text: Rgba::hex(0x1d1d22),
            muted_text: Rgba::hex(0x5f5f69),
            dim_text: Rgba::hex(0x8e8e98),
            accent: Rgba::hex(0x2f6fe4),
        },
    }
}
