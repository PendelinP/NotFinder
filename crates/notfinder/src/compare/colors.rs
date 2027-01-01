//! The colors of the results (spec 44 "Results"): green, yellow, red, and
//! gray for what nobody knows. They are the same in every theme; whether
//! the light or the dark set is used depends on the surface under them.

use gpui::{rgb, Hsla};

use super::labels::Tone;
use crate::theme::Colors;

/// How a result looks between the lists, and its total below them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneColors {
    /// Mark and word on the plain surface (the totals).
    pub plain: Hsla,
    /// Mark and word in the row.
    pub text: Hsla,
    pub fill: Option<Hsla>,
    pub border: Option<Hsla>,
    /// The border is dashed.
    pub dashed: bool,
}

pub fn tone_colors(tone: Tone, theme: &Colors) -> ToneColors {
    // The middle column, the strips and the bar have this background.
    let dark = theme.tab_bar.l < 0.5;
    let color = |hex: u32| Hsla::from(rgb(hex));
    let plain = |plain: Hsla| ToneColors {
        plain,
        text: plain,
        fill: None,
        border: None,
        dashed: false,
    };
    match (tone, dark) {
        // Quieter than the rest: most of a good copy is the same.
        (Tone::Same, true) => {
            let green = color(0x89f8cc);
            ToneColors {
                fill: Some(green.opacity(0.12)),
                border: Some(green.opacity(0.4)),
                ..plain(green)
            }
        }
        (Tone::Same, false) => ToneColors {
            fill: Some(color(0xc8ecd2)),
            border: Some(color(0x6fb585)),
            ..plain(color(0x0f5724))
        },
        (Tone::Different, true) => {
            let yellow = color(0xf7cd3a);
            ToneColors {
                fill: Some(yellow.opacity(0.14)),
                border: Some(yellow.opacity(0.6)),
                ..plain(yellow)
            }
        }
        (Tone::Different, false) => ToneColors {
            fill: Some(color(0xffd873)),
            border: Some(color(0xb9831f)),
            ..plain(color(0x6b4300))
        },
        (Tone::OneSide, true) => ToneColors {
            text: color(0x17171a),
            fill: Some(color(0xf7857f)),
            ..plain(color(0xf7857f))
        },
        (Tone::OneSide, false) => ToneColors {
            text: color(0xffffff),
            fill: Some(color(0xb3261e)),
            ..plain(color(0xb3261e))
        },
        (Tone::Open, _) => ToneColors {
            border: Some(theme.text_dim),
            dashed: true,
            ..plain(theme.text_muted)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Rgba;

    fn luminance(color: Hsla) -> f32 {
        let Rgba { r, g, b, .. } = color.into();
        let linear = |c: f32| match c <= 0.04045 {
            true => c / 12.92,
            false => ((c + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        (a / b).max(b / a)
    }

    /// The words can be read in every theme that comes with NotFinder.
    #[test]
    fn the_results_are_legible_in_every_theme() {
        for preset in nf_theme::presets::builtin() {
            let theme = Colors::from_roles(&preset.colors());
            for tone in [Tone::Same, Tone::Different, Tone::OneSide] {
                let colors = tone_colors(tone, &theme);
                let surface = theme.tab_bar;
                let fill = colors.fill.map_or(surface, |fill| surface.blend(fill));
                for (what, text, under) in
                    [("total", colors.plain, surface), ("row", colors.text, fill)]
                {
                    let ratio = contrast(text, under);
                    assert!(ratio >= 4.5, "{}: {tone:?} {what} {ratio:.1}", preset.name);
                }
            }
        }
    }
}
