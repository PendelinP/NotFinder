//! The colours of alternate rows in List view
//! (docs/specs/40-extended-features.md F39).
//!
//! Until the user picks a colour, a row follows the theme: plain rows show
//! the background, the ones in between a light shade of it. Picked colours
//! are kept for light and dark themes separately, so switching between the
//! two ("Match macOS appearance") never puts dark rows behind dark text.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::color::Rgba;
use crate::theme::Theme;

/// How much of the text colour is in the shade: the step Finder uses, in
/// light and in dark.
const SHADE: f32 = 0.05;
/// How much of it is in the hover colour of a row that is too close to the
/// theme's own.
const HOVER: f32 = 0.08;
/// Two colours whose channels all differ by less look the same in a list.
const VISIBLE_STEP: u8 = 6;

/// The picked colours for one kind of theme; `None` follows the theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowPair {
    /// The first row and every second one after it.
    pub plain: Option<Rgba>,
    /// The rows in between.
    pub alternate: Option<Rgba>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowColors {
    pub light: RowPair,
    pub dark: RowPair,
}

impl RowColors {
    /// The colours picked for themes as light or dark as `theme`.
    pub fn picked(&self, theme: &Theme) -> RowPair {
        if theme.is_dark() {
            self.dark
        } else {
            self.light
        }
    }

    pub fn picked_mut(&mut self, theme: &Theme) -> &mut RowPair {
        if theme.is_dark() {
            &mut self.dark
        } else {
            &mut self.light
        }
    }

    /// Read stored colours. An unreadable one follows the theme.
    pub fn from_value(value: Option<&Value>) -> Self {
        let color = |kind: &str, row: &str| {
            value?
                .get(kind)?
                .get(row)?
                .as_str()
                .and_then(|s| Rgba::parse(s).ok())
                .map(Rgba::opaque)
        };
        let pair = |kind: &str| RowPair {
            plain: color(kind, "plain"),
            alternate: color(kind, "alternate"),
        };
        RowColors {
            light: pair("light"),
            dark: pair("dark"),
        }
    }
}

/// How one kind of row is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowShade {
    pub background: Rgba,
    pub hover: Rgba,
}

/// Both kinds of rows, ready to paint. All colours are opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowShades {
    pub plain: RowShade,
    pub alternate: RowShade,
}

impl RowShades {
    pub fn new(theme: &Theme, colors: &RowColors) -> Self {
        let p = &theme.palette;
        let picked = colors.picked(theme);
        let plain = picked.plain.unwrap_or(p.background);
        let alternate = picked.alternate.unwrap_or(plain.mix(p.text, SHADE));
        // The shade alone is about as strong as the hover colour of many
        // dark themes and would swallow it, so the hover is shaded too.
        let shaded_hover = p.hover.mix(p.text, SHADE);
        RowShades {
            plain: RowShade {
                background: plain,
                // Without a colour of its own the row is an ordinary one.
                hover: match picked.plain {
                    Some(color) => hover_on(color, p.hover, p.text),
                    None => p.hover,
                },
            },
            alternate: RowShade {
                background: alternate,
                hover: hover_on(alternate, shaded_hover, p.text),
            },
        }
    }
}

/// The hover colour of a row: `hover`, unless it can't be told from the
/// row's `background`.
fn hover_on(background: Rgba, hover: Rgba, text: Rgba) -> Rgba {
    if background.distance(hover) >= VISIBLE_STEP {
        hover
    } else {
        background.mix(text, HOVER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;
    use serde_json::json;

    fn preset(name: &str) -> Theme {
        presets::by_name(name).unwrap()
    }

    #[test]
    fn rows_follow_every_preset_with_a_subtle_visible_shade() {
        for theme in presets::builtin() {
            let shades = RowShades::new(&theme, &RowColors::default());
            assert_eq!(shades.plain.background, theme.palette.background);
            assert_eq!(shades.plain.hover, theme.palette.hover);
            let step = shades
                .alternate
                .background
                .distance(theme.palette.background);
            assert!((6..=14).contains(&step), "{}: {step}", theme.name);
        }
    }

    #[test]
    fn hover_shows_on_shaded_rows_as_on_plain_ones() {
        for theme in presets::builtin() {
            let RowShades { plain, alternate } = RowShades::new(&theme, &RowColors::default());
            let on_plain = plain.background.distance(plain.hover);
            let on_alternate = alternate.background.distance(alternate.hover);
            // Up to 2 less: 5 % of the difference, and rounding.
            assert!(
                on_alternate + 2 >= on_plain,
                "{}: {on_alternate} instead of {on_plain}",
                theme.name
            );
        }
    }

    #[test]
    fn picked_colours_belong_to_light_or_dark_themes() {
        let (nord, mint) = (preset("Nord"), preset("Mint"));
        let blue = Rgba::hex(0x1a2a4a);
        let mut colors = RowColors::default();
        colors.picked_mut(&nord).alternate = Some(blue);

        assert_eq!(RowShades::new(&nord, &colors).alternate.background, blue);
        // Another dark theme keeps it, a light one never gets it.
        let dracula = RowShades::new(&preset("Dracula"), &colors);
        assert_eq!(dracula.alternate.background, blue);
        assert_eq!(
            RowShades::new(&mint, &colors),
            RowShades::new(&mint, &RowColors::default())
        );
    }

    #[test]
    fn each_colour_is_picked_on_its_own() {
        let theme = preset("GitHub Light");
        let mut colors = RowColors::default();
        colors.light.plain = Some(Rgba::hex(0xffeedd));
        let shades = RowShades::new(&theme, &colors);
        assert_eq!(shades.plain.background, Rgba::hex(0xffeedd));
        // The other one is a shade of the picked colour.
        assert_eq!(
            shades.alternate.background,
            Rgba::hex(0xffeedd).mix(theme.palette.text, SHADE)
        );
    }

    #[test]
    fn hover_shows_on_a_row_in_the_hover_colour() {
        for theme in presets::builtin() {
            let mut colors = RowColors::default();
            *colors.picked_mut(&theme) = RowPair {
                plain: Some(theme.palette.hover),
                alternate: Some(theme.palette.hover.mix(theme.palette.text, SHADE)),
            };
            let shades = RowShades::new(&theme, &colors);
            for shade in [shades.plain, shades.alternate] {
                assert!(
                    shade.background.distance(shade.hover) >= VISIBLE_STEP,
                    "{}",
                    theme.name
                );
            }
        }
    }

    #[test]
    fn stored_colours_load_one_by_one() {
        let mut colors = RowColors::default();
        colors.dark.alternate = Some(Rgba::hex(0x112233));
        let stored = serde_json::to_value(colors).unwrap();
        assert_eq!(RowColors::from_value(Some(&stored)), colors);

        assert_eq!(RowColors::from_value(None), RowColors::default());
        let broken = json!({ "light": { "plain": "nope", "alternate": "#abcdef" }, "dark": 7 });
        let loaded = RowColors::from_value(Some(&broken));
        assert_eq!(loaded.light.plain, None);
        assert_eq!(loaded.light.alternate, Some(Rgba::hex(0xabcdef)));
        assert_eq!(loaded.dark, RowPair::default());
    }
}
