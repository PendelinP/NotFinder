//! Presets 23–28: light themes, generated from (background, text, accent)
//! by the derivation rule (docs/specs/33-themes.md §2), plus Finder Light
//! (F15). Changing a colour? See `upgrade_light_text` in `mod.rs`.

use super::PresetDef;

pub const PRESETS: &[PresetDef] = &[
    // F15: Finder's light mode, with a blue selection and white text.
    PresetDef::finder(
        "Finder Light",
        [
            0xffffff, 0xf0f0f0, 0xe6e6e6, 0xe8e8e8, 0xdcdcdc, 0xe5e5e5, 0xd1d1d1, 0x1d1d1f,
            0x6d6d72, 0x98989d, 0x1f8ff0,
        ],
        0x0064e1,
    ),
    PresetDef::generated(
        "Solarized Light",
        [
            0xfdf6e3, 0xf0e9d7, 0xe3ddcc, 0xebe4d3, 0xd4cebe, 0xded8c7, 0xcac4b5, 0x586e75,
            0x819297, 0xa3afb3, 0x268bd2,
        ],
    ),
    PresetDef::generated(
        "GitHub Light",
        [
            0xffffff, 0xf2f2f2, 0xe5e5e5, 0xededed, 0xd6d6d6, 0xe0e0e0, 0xcccccc, 0x24292f,
            0x5a5e63, 0x86898c, 0x0969da,
        ],
    ),
    PresetDef::generated(
        "Rosé Pine Dawn",
        [
            0xfaf4ed, 0xede7e1, 0xe1dbd5, 0xe8e2dc, 0xd2ccc7, 0xdcd6d0, 0xc8c3bd, 0x575279,
            0x817d9a, 0xa29fb5, 0xd7827e,
        ],
    ),
    PresetDef::generated(
        "Mint",
        [
            0xf0faf4, 0xe4ede7, 0xd8e1db, 0xdfe8e2, 0xc9d2cc, 0xd3dcd6, 0xc0c8c3, 0x14532d,
            0x3e7152, 0x7da08b, 0x16a34a,
        ],
    ),
    PresetDef::generated(
        "Sky",
        [
            0xeff6ff, 0xe3e9f2, 0xd7dde5, 0xdee4ed, 0xc8ced6, 0xd2d8e0, 0xbfc4cc, 0x1e3a5f,
            0x465d7b, 0x8392a7, 0x2563eb,
        ],
    ),
    PresetDef::generated(
        "Lavender",
        [
            0xf6f2fe, 0xe9e5f1, 0xddd9e4, 0xe4e1ec, 0xcecbd5, 0xd8d4df, 0xc4c1cb, 0x4c3a66,
            0x6c5d81, 0x9c92aa, 0x8b5cf6,
        ],
    ),
];
