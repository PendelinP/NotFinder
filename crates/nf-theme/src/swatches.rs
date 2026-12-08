//! The 85-colour swatch grid of the colour pickers (docs/specs/33-themes.md
//! §3): a 13-step grey ramp, then 12 hues in six lightness levels.

use crate::color::Rgba;

/// Number of swatches in the grid.
pub const COUNT: usize = 85;

/// Lightness levels of each hue, in percent.
const LIGHTNESS: [f32; 6] = [18.0, 30.0, 42.0, 55.0, 68.0, 82.0];
const SATURATION: f32 = 0.65;

/// Every swatch in grid order.
pub fn swatches() -> Vec<Rgba> {
    let mut out = Vec::with_capacity(COUNT);
    for i in 0..=12u32 {
        let v = ((i as f32 / 12.0) * 255.0).round() as u8;
        out.push(Rgba {
            r: v,
            g: v,
            b: v,
            a: 0xff,
        });
    }
    for hue in (0..12).map(|i| i as f32 * 30.0) {
        for l in LIGHTNESS {
            out.push(Rgba::from_hsl(hue, SATURATION, l / 100.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_layout() {
        let all = swatches();
        assert_eq!(all.len(), COUNT);
        assert_eq!(all[0], Rgba::hex(0x000000));
        assert_eq!(all[6], Rgba::hex(0x808080));
        assert_eq!(all[12], Rgba::hex(0xffffff));
        // Hue 0°, lightness 55 %, saturation 65 %.
        assert_eq!(all[13 + 3], Rgba::from_hsl(0.0, 0.65, 0.55));
        assert!(all[13 + 3].r > all[13 + 3].g);
        // The last swatch is the lightest of hue 330°.
        assert_eq!(all[84], Rgba::from_hsl(330.0, 0.65, 0.82));
    }
}
