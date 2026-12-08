//! Presets 1–5: NotFinder's own dark theme and the Catppuccin family
//! (hand-tuned; docs/specs/33-themes.md §2).

use super::PresetDef;

pub const PRESETS: &[PresetDef] = &[
    PresetDef::hand(
        "NotFinder Dark",
        [
            0x1e1e22, 0x17171a, 0x2f2f3a, 0x2a2a30, 0x33334a, 0x303036, 0x3a3a44, 0xf0f0f4,
            0x8a8a92, 0x6b6b73, 0x7aa2f7,
        ],
    ),
    PresetDef::hand(
        "Catppuccin Mocha",
        [
            0x1e1e2e, 0x181825, 0x313244, 0x2a2b3c, 0x45475a, 0x313244, 0x45475a, 0xcdd6f4,
            0xa6adc8, 0x6c7086, 0x89b4fa,
        ],
    ),
    PresetDef::hand(
        "Catppuccin Macchiato",
        [
            0x24273a, 0x1e2030, 0x363a4f, 0x2e3148, 0x494d64, 0x363a4f, 0x494d64, 0xcad3f5,
            0xa5adcb, 0x6e738d, 0x8aadf4,
        ],
    ),
    PresetDef::hand(
        "Catppuccin Frappé",
        [
            0x303446, 0x292c3c, 0x414559, 0x3a3e52, 0x51576d, 0x414559, 0x51576d, 0xc6d0f5,
            0xa5adce, 0x737994, 0x8caaee,
        ],
    ),
    PresetDef::hand(
        "Catppuccin Latte",
        [
            0xeff1f5, 0xe6e9ef, 0xccd0da, 0xdce0e8, 0xbcc0cc, 0xccd0da, 0xbcc0cc, 0x4c4f69,
            0x6c6f85, 0x9ca0b0, 0x1e66f5,
        ],
    ),
];
