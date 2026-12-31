//! Built-in themes (docs/specs/33-themes.md §2, F15/F16).
//!
//! The presets are literal data, grouped as the Settings grid shows them:
//! `signature.rs` (1–5), `dark.rs` (6–14 and Finder Dark), `bold.rs`
//! (15–22), `light.rs` (Finder Light and 23–28). To add a preset, add one
//! [`PresetDef`] to the group it belongs in.

mod bold;
mod dark;
mod light;
mod signature;

use crate::color::Rgba;
use crate::palette::Palette;
use crate::theme::Theme;

/// The default theme's name (decision 9).
pub const DEFAULT: &str = "NotFinder Dark";
/// The default light-mode preset for "Match macOS appearance" (decision 9).
pub const DEFAULT_LIGHT: &str = "GitHub Light";
/// The default dark-mode preset for "Match macOS appearance" (decision 9).
pub const DEFAULT_DARK: &str = DEFAULT;

/// One preset as literal data: the 11 palette colours in the order
/// background, sidebar, surface, hover, selected, border, strong border,
/// text, muted text, dim text, accent.
#[derive(Clone, Copy, Debug)]
pub struct PresetDef {
    pub name: &'static str,
    pub colors: [u32; 11],
    pub row_selected: Option<u32>,
    pub row_selected_text: Option<u32>,
}

impl PresetDef {
    /// A hand-tuned preset: selected rows use its own selected colour (F15).
    pub const fn hand(name: &'static str, colors: [u32; 11]) -> Self {
        PresetDef {
            name,
            colors,
            row_selected: Some(colors[4]),
            row_selected_text: None,
        }
    }

    /// A generated preset: no selected-row colour, so it selects in
    /// Explorer blue (F16).
    pub const fn generated(name: &'static str, colors: [u32; 11]) -> Self {
        PresetDef {
            name,
            colors,
            row_selected: None,
            row_selected_text: None,
        }
    }

    /// A Finder-style preset: a blue selection with white text (F15).
    pub const fn finder(name: &'static str, colors: [u32; 11], selection: u32) -> Self {
        PresetDef {
            name,
            colors,
            row_selected: Some(selection),
            row_selected_text: Some(0xffffff),
        }
    }

    pub fn theme(&self) -> Theme {
        let c = self.colors.map(Rgba::hex);
        Theme {
            name: self.name.to_string(),
            palette: Palette {
                background: c[0],
                sidebar: c[1],
                surface: c[2],
                hover: c[3],
                selected: c[4],
                border: c[5],
                strong_border: c[6],
                text: c[7],
                muted_text: c[8],
                dim_text: c[9],
                accent: c[10],
            },
            row_selected: self.row_selected.map(Rgba::hex),
            row_selected_text: self.row_selected_text.map(Rgba::hex),
        }
    }
}

fn all_defs() -> impl Iterator<Item = &'static PresetDef> {
    signature::PRESETS
        .iter()
        .chain(dark::PRESETS)
        .chain(bold::PRESETS)
        .chain(light::PRESETS)
}

/// Every built-in theme, in the order the Settings grid lists them.
pub fn builtin() -> Vec<Theme> {
    all_defs().map(PresetDef::theme).collect()
}

/// The names of the built-in themes, in grid order.
pub fn names() -> Vec<&'static str> {
    all_defs().map(|d| d.name).collect()
}

/// A built-in theme by name (case-insensitive).
pub fn by_name(name: &str) -> Option<Theme> {
    all_defs()
        .find(|d| d.name.eq_ignore_ascii_case(name))
        .map(PresetDef::theme)
}

/// The preset whose colours equal `theme`'s exactly, if any.
pub fn matching(theme: &Theme) -> Option<&'static str> {
    all_defs()
        .find(|d| d.theme().same_colors(theme))
        .map(|d| d.name)
}

/// NotFinder Dark.
pub fn default_theme() -> Theme {
    signature::PRESETS[0].theme()
}

/// Muted text that NotFinder's own presets had in older versions, before it
/// got stronger (#108).
const FAINT_MUTED_TEXT: [(&str, Rgba); 9] = [
    ("NotFinder Dark", Rgba::hex(0x8a8a92)),
    ("Finder Light", Rgba::hex(0x6e6e73)),
    ("Finder Light", Rgba::hex(0x6d6d72)),
    ("Mint", Rgba::hex(0x4e7e61)),
    ("Mint", Rgba::hex(0x3e7152)),
    ("Sky", Rgba::hex(0x566b87)),
    ("Sky", Rgba::hex(0x465d7b)),
    ("Lavender", Rgba::hex(0x786b8c)),
    ("Lavender", Rgba::hex(0x6c5d81)),
];

/// A preset saved with text colours it had in an older version gets its
/// current ones (spec 33 §2): those in [`FAINT_MUTED_TEXT`], and in the
/// generated light presets the ones from when muted and dim text were still
/// the text scaled by 1.30 and 1.60. Any other theme is left alone.
pub fn upgrade_text(theme: &mut Theme) {
    let faint = FAINT_MUTED_TEXT.iter().filter_map(|&(name, muted_text)| {
        let current = by_name(name)?.palette;
        let old = Palette {
            muted_text,
            ..current
        };
        Some((old, current))
    });
    let generated = light::PRESETS.iter().filter(|d| d.row_selected.is_none());
    let scaled = generated.map(|def| {
        let current = def.theme().palette;
        let old = Palette {
            muted_text: current.text.scale(130),
            dim_text: current.text.scale(160),
            ..current
        };
        (old, current)
    });
    if let Some((_, current)) = faint.chain(scaled).find(|(old, _)| *old == theme.palette) {
        theme.palette = current;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_and_all_presets_exist() {
        let all = builtin();
        let names: HashSet<_> = all.iter().map(|t| t.name.to_lowercase()).collect();
        assert_eq!(names.len(), all.len());
        // 28 presets from the spec plus Finder Light and Finder Dark.
        assert_eq!(all.len(), 30);
        assert_eq!(all[0].name, DEFAULT);
        assert_eq!(all.last().unwrap().name, "Lavender");
    }

    #[test]
    fn default_exists() {
        assert_eq!(by_name(DEFAULT).unwrap().name, DEFAULT);
        assert!(by_name("github light").is_some());
        assert!(by_name(DEFAULT_LIGHT).is_some());
        assert!(by_name(DEFAULT_DARK).is_some());
        assert!(by_name("nope").is_none());
        assert_eq!(Theme::default().name, DEFAULT);
    }

    #[test]
    fn text_is_readable_on_background() {
        for theme in builtin() {
            let bg = theme.palette.background.luminance();
            let fg = theme.palette.text.luminance();
            assert!((bg - fg).abs() > 0.4, "{} has low contrast", theme.name);
        }
    }

    #[test]
    fn names_match_their_brightness() {
        for theme in builtin() {
            let name = theme.name.as_str();
            if name.contains("Dark") || name.contains("Night") {
                assert!(theme.is_dark(), "{name} should be dark");
            }
            if name.contains("Light") || name.contains("Dawn") || name.contains("Latte") {
                assert!(!theme.is_dark(), "{name} should be light");
            }
        }
    }

    /// Presets 6–28 follow the derivation rule of spec 33 §2 exactly.
    #[test]
    fn generated_presets_follow_the_derivation_rule() {
        let generated = dark::PRESETS
            .iter()
            .chain(bold::PRESETS)
            .chain(light::PRESETS)
            .filter(|d| d.row_selected.is_none());
        let mut count = 0;
        for def in generated {
            count += 1;
            let t = def.theme();
            let p = t.palette;
            let (bg, text) = (p.background, p.text);
            let k: [u32; 6] = if t.is_dark() {
                [80, 150, 130, 190, 140, 200]
            } else {
                [95, 90, 93, 84, 88, 80]
            };
            // Dark presets scale text towards black, light ones move it
            // towards white (scaling barely lightens near-black text).
            let (muted, dim) = if t.is_dark() {
                (text.scale(70), text.scale(50))
            } else {
                // NotFinder's own light presets have a stronger muted text.
                let own = ["Mint", "Sky", "Lavender"].contains(&def.name);
                (text.lighten(if own { 15 } else { 25 }), text.lighten(45))
            };
            let expected = [
                bg.scale(k[0]),
                bg.scale(k[1]),
                bg.scale(k[2]),
                bg.scale(k[3]),
                bg.scale(k[4]),
                bg.scale(k[5]),
                muted,
                dim,
            ];
            let actual = [
                p.sidebar,
                p.surface,
                p.hover,
                p.selected,
                p.border,
                p.strong_border,
                p.muted_text,
                p.dim_text,
            ];
            assert_eq!(actual, expected, "{} doesn't follow the rule", def.name);
        }
        assert_eq!(count, 23);
    }

    /// The light presets keep their text levels apart the way the dark
    /// ones do, so dim text (the breadcrumb's forward tail) reads as dim.
    #[test]
    fn light_presets_keep_their_text_levels_apart() {
        for def in light::PRESETS {
            let p = def.theme().palette;
            let (text, muted, dim) = (
                p.text.luminance(),
                p.muted_text.luminance(),
                p.dim_text.luminance(),
            );
            assert!(muted - text > 0.08, "{}: muted too close to text", def.name);
            assert!(dim - muted > 0.08, "{}: dim too close to muted", def.name);
        }
    }

    #[test]
    fn saved_presets_get_their_new_text_colours() {
        let current = by_name("GitHub Light").unwrap();
        let mut saved = current.clone();
        saved.palette.muted_text = Rgba::hex(0x2e353d);
        saved.palette.dim_text = Rgba::hex(0x39414b);
        upgrade_text(&mut saved);
        assert_eq!(saved, current);

        // NotFinder's own had a fainter muted text before #108, four of
        // them another one in 0.1.33.
        for (name, muted) in [
            ("NotFinder Dark", 0x8a8a92),
            ("Finder Light", 0x6e6e73),
            ("Finder Light", 0x6d6d72),
            ("Mint", 0x4e7e61),
            ("Mint", 0x3e7152),
            ("Sky", 0x566b87),
            ("Sky", 0x465d7b),
            ("Lavender", 0x786b8c),
            ("Lavender", 0x6c5d81),
        ] {
            let current = by_name(name).unwrap();
            let mut saved = current.clone();
            saved.palette.muted_text = Rgba::hex(muted);
            assert_ne!(saved, current, "{name}");
            upgrade_text(&mut saved);
            assert_eq!(saved, current, "{name}");
        }

        // A theme the user edited keeps its colours.
        let mut custom = current.clone();
        custom.palette.muted_text = Rgba::hex(0x2e353d);
        upgrade_text(&mut custom);
        assert_eq!(custom.palette.muted_text, Rgba::hex(0x2e353d));
        let mut dark = by_name("Nord").unwrap();
        upgrade_text(&mut dark);
        assert_eq!(dark, by_name("Nord").unwrap());
    }

    #[test]
    fn hand_tuned_presets_keep_their_selection() {
        for name in ["NotFinder Dark", "Catppuccin Latte"] {
            let t = by_name(name).unwrap();
            assert_eq!(t.row_selected, Some(t.palette.selected));
            assert_eq!(t.row_selected_text, None);
        }
    }

    #[test]
    fn matching_finds_exact_presets_only() {
        let mut nord = by_name("Nord").unwrap();
        nord.name = "Custom".into();
        assert_eq!(matching(&nord), Some("Nord"));
        nord.palette.text = Rgba::hex(0x123456);
        assert_eq!(matching(&nord), None);
    }

    #[test]
    fn presets_survive_a_save_load_roundtrip() {
        for theme in builtin() {
            let json = serde_json::to_string(&theme).unwrap();
            let back: Theme = serde_json::from_str(&json).unwrap();
            assert_eq!(back, theme);
        }
    }
}
