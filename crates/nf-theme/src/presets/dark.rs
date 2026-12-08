//! Presets 6–14: popular dark palettes, generated from (background, text,
//! accent) by the derivation rule (docs/specs/33-themes.md §2), plus Finder
//! Dark (F15).

use super::PresetDef;

pub const PRESETS: &[PresetDef] = &[
    PresetDef::generated(
        "Dracula",
        [
            0x282a36, 0x20212b, 0x3c3f51, 0x343646, 0x4c4f66, 0x383a4b, 0x50546c, 0xf8f8f2,
            0xadada9, 0x7c7c79, 0xbd93f9,
        ],
    ),
    PresetDef::generated(
        "Nord",
        [
            0x2e3440, 0x242933, 0x454e60, 0x3b4353, 0x576279, 0x404859, 0x5c6880, 0xe5e9f0,
            0xa0a3a8, 0x727478, 0x88c0d0,
        ],
    ),
    PresetDef::generated(
        "Tokyo Night",
        [
            0x1a1b26, 0x14151e, 0x272839, 0x212331, 0x313348, 0x242535, 0x34364c, 0xc0caf5,
            0x868dab, 0x60657a, 0x7aa2f7,
        ],
    ),
    PresetDef::generated(
        "Gruvbox Dark",
        [
            0x282828, 0x202020, 0x3c3c3c, 0x343434, 0x4c4c4c, 0x383838, 0x505050, 0xebdbb2,
            0xa4997c, 0x756d59, 0xfe8019,
        ],
    ),
    PresetDef::generated(
        "One Dark",
        [
            0x282c34, 0x202329, 0x3c424e, 0x343943, 0x4c5362, 0x383d48, 0x505868, 0xabb2bf,
            0x777c85, 0x55595f, 0x61afef,
        ],
    ),
    PresetDef::generated(
        "Solarized Dark",
        [
            0x002b36, 0x00222b, 0x004051, 0x003746, 0x005166, 0x003c4b, 0x00566c, 0x93a1a1,
            0x667070, 0x495050, 0x268bd2,
        ],
    ),
    PresetDef::generated(
        "Monokai",
        [
            0x272822, 0x1f201b, 0x3a3c33, 0x32342c, 0x4a4c40, 0x36382f, 0x4e5044, 0xf8f8f2,
            0xadada9, 0x7c7c79, 0xa6e22e,
        ],
    ),
    PresetDef::generated(
        "Everforest",
        [
            0x2d353b, 0x242a2f, 0x434f58, 0x3a444c, 0x556470, 0x3f4a52, 0x5a6a76, 0xd3c6aa,
            0x938a77, 0x696355, 0xa7c080,
        ],
    ),
    PresetDef::generated(
        "Rosé Pine",
        [
            0x191724, 0x14121c, 0x252236, 0x201d2e, 0x2f2b44, 0x232032, 0x322e48, 0xe0def4,
            0x9c9baa, 0x706f7a, 0xeb6f92,
        ],
    ),
    // F15: Finder's dark mode, with a blue selection and white text.
    PresetDef::finder(
        "Finder Dark",
        [
            0x1e1e1e, 0x262626, 0x333333, 0x2f2f2f, 0x3d3d3d, 0x2c2c2c, 0x404040, 0xdfdfdf,
            0x9b9b9b, 0x6f6f6f, 0x3b9cf5,
        ],
        0x0a5fd0,
    ),
];
