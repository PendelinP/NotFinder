//! "NotFinder Dark", the default theme (preset 1 in docs/specs/33-themes.md).

use crate::color::Rgba;
use crate::palette::Palette;
use crate::theme::{Appearance, Theme};

pub const NAME: &str = "NotFinder Dark";

pub fn theme() -> Theme {
    Theme {
        name: NAME.to_string(),
        appearance: Appearance::Dark,
        palette: Palette {
            background: Rgba::hex(0x1e1e22),
            sidebar: Rgba::hex(0x17171a),
            surface: Rgba::hex(0x2f2f3a),
            hover: Rgba::hex(0x2a2a30),
            selected: Rgba::hex(0x33334a),
            border: Rgba::hex(0x303036),
            strong_border: Rgba::hex(0x3a3a44),
            text: Rgba::hex(0xf0f0f4),
            muted_text: Rgba::hex(0x8a8a92),
            dim_text: Rgba::hex(0x6b6b73),
            accent: Rgba::hex(0x7aa2f7),
        },
    }
}
