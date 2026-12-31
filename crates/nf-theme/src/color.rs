//! A plain 8-bit RGBA color that serializes as a hex string.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Two colours whose channels all differ by less look the same next to each
/// other.
pub(crate) const VISIBLE_STEP: u8 = 6;
/// How much of the text colour is in a highlight that would otherwise look
/// like its background.
const HIGHLIGHT: f32 = 0.08;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    /// Opaque color from `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Self {
        Rgba {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
            a: 0xff,
        }
    }

    /// Color from `0xRRGGBBAA`.
    pub const fn hexa(rgba: u32) -> Self {
        Rgba {
            r: (rgba >> 24) as u8,
            g: (rgba >> 16) as u8,
            b: (rgba >> 8) as u8,
            a: rgba as u8,
        }
    }

    /// The same color with alpha `alpha` (0.0–1.0).
    pub fn alpha(self, alpha: f32) -> Self {
        Rgba {
            a: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..self
        }
    }

    /// Mix `self` with `other`; `t = 0` gives `self`, `t = 1` gives `other`.
    pub fn mix(self, other: Rgba, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgba {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
            a: lerp(self.a, other.a),
        }
    }

    /// Components as 0.0–1.0 floats `[r, g, b, a]`.
    pub fn to_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// The largest difference to `other` in any of R, G and B.
    pub fn distance(self, other: Rgba) -> u8 {
        self.r
            .abs_diff(other.r)
            .max(self.g.abs_diff(other.g))
            .max(self.b.abs_diff(other.b))
    }

    /// `self` as the colour of a highlight on `background`: itself, unless
    /// the two can't be told apart; then a shade of the `text` colour over
    /// the background.
    pub fn highlight_on(self, background: Rgba, text: Rgba) -> Rgba {
        if background.distance(self) >= VISIBLE_STEP {
            self
        } else {
            background.mix(text, HIGHLIGHT)
        }
    }

    /// `self`, moved towards `target` in small steps until its [contrast]
    /// to each of `others` is at least `least`; `target` itself if nothing
    /// before it is enough.
    ///
    /// [contrast]: Rgba::contrast
    pub fn toward(self, target: Rgba, others: &[Rgba], least: f64) -> Rgba {
        (0..100)
            .map(|step| self.mix(target, step as f32 / 100.0))
            .find(|c| others.iter().all(|other| c.contrast(*other) >= least))
            .unwrap_or(target)
    }

    /// Relative luminance (0 = black, 1 = white), ignoring alpha. A rough
    /// value from the raw channels, not the one WCAG contrast is based on.
    pub fn luminance(self) -> f32 {
        let [r, g, b, _] = self.to_f32();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// The WCAG contrast ratio to `other` (1–21), ignoring alpha. Normal
    /// text should have at least 4.5 to its background.
    /// <https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio>
    pub fn contrast(self, other: Rgba) -> f64 {
        let luminance = |c: Rgba| {
            let linear = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
        };
        let (a, b) = (luminance(self), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Perceived brightness on 0–255 channels: (299·R + 587·G + 114·B) / 1000
    /// (docs/specs/40-extended-features.md F16). Alpha is ignored.
    pub fn brightness(self) -> f32 {
        (299.0 * self.r as f32 + 587.0 * self.g as f32 + 114.0 * self.b as f32) / 1000.0
    }

    /// The one "is this dark?" rule used everywhere (F16, F24, code
    /// highlighting): perceived brightness below 128.
    pub fn is_dark(self) -> bool {
        self.brightness() < 128.0
    }

    /// Multiply R, G and B by `percent` / 100, rounding down and clamping to
    /// 255 (the preset derivation rule of docs/specs/33-themes.md §2).
    pub fn scale(self, percent: u32) -> Self {
        let s = |c: u8| (c as u32 * percent / 100).min(255) as u8;
        Rgba {
            r: s(self.r),
            g: s(self.g),
            b: s(self.b),
            a: self.a,
        }
    }

    /// Move R, G and B `percent` % of the way to 255, rounding down (the
    /// light presets' text rule of docs/specs/33-themes.md §2).
    pub fn lighten(self, percent: u32) -> Self {
        let l = |c: u8| (c as u32 + (255 - c as u32) * percent.min(100) / 100) as u8;
        Rgba {
            r: l(self.r),
            g: l(self.g),
            b: l(self.b),
            a: self.a,
        }
    }

    /// An opaque color from hue (degrees), saturation and lightness (0–1),
    /// each channel rounded.
    pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Self {
        let h = hue.rem_euclid(360.0) / 360.0;
        let (s, l) = (saturation.clamp(0.0, 1.0), lightness.clamp(0.0, 1.0));
        let channel = |t: f32| -> u8 {
            let q = if l < 0.5 {
                l * (1.0 + s)
            } else {
                l + s - l * s
            };
            let p = 2.0 * l - q;
            let t = t.rem_euclid(1.0);
            let v = if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            };
            (v * 255.0).round().clamp(0.0, 255.0) as u8
        };
        Rgba {
            r: channel(h + 1.0 / 3.0),
            g: channel(h),
            b: channel(h - 1.0 / 3.0),
            a: 0xff,
        }
    }

    /// The same color, fully opaque.
    pub fn opaque(self) -> Self {
        Rgba { a: 0xff, ..self }
    }

    /// `#rrggbb`, or `#rrggbbaa` when not opaque.
    pub fn to_hex(self) -> String {
        if self.a == 0xff {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Parse `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional).
    pub fn parse(s: &str) -> Result<Self, ParseColorError> {
        let hex = s.trim().trim_start_matches('#');
        let err = || ParseColorError(s.to_string());
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(err());
        }
        match hex.len() {
            3 => {
                let v = u32::from_str_radix(hex, 16).map_err(|_| err())?;
                let expand = |n: u32| ((n & 0xf) * 0x11) as u8;
                Ok(Rgba {
                    r: expand(v >> 8),
                    g: expand(v >> 4),
                    b: expand(v),
                    a: 0xff,
                })
            }
            6 => Ok(Rgba::hex(u32::from_str_radix(hex, 16).map_err(|_| err())?)),
            8 => Ok(Rgba::hexa(u32::from_str_radix(hex, 16).map_err(|_| err())?)),
            _ => Err(err()),
        }
    }
}

impl fmt::Debug for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseColorError(pub String);

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid color {:?} (expected #rrggbb or #rrggbbaa)",
            self.0
        )
    }
}

impl std::error::Error for ParseColorError {}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Rgba::hex(0x1e1f22);
        assert_eq!(c.to_hex(), "#1e1f22");
        assert_eq!(Rgba::parse("#1e1f22").unwrap(), c);
        let t = Rgba::hexa(0x0a84ff80);
        assert_eq!(t.to_hex(), "#0a84ff80");
        assert_eq!(Rgba::parse("0a84ff80").unwrap(), t);
        assert_eq!(Rgba::parse("#fff").unwrap(), Rgba::hex(0xffffff));
    }

    #[test]
    fn invalid_colors() {
        assert!(Rgba::parse("#12345").is_err());
        assert!(Rgba::parse("#gggggg").is_err());
        assert!(Rgba::parse("").is_err());
    }

    #[test]
    fn serde_as_string() {
        let json = serde_json::to_string(&Rgba::hex(0xff0000)).unwrap();
        assert_eq!(json, "\"#ff0000\"");
        let back: Rgba = serde_json::from_str("\"#00ff0080\"").unwrap();
        assert_eq!(back, Rgba::hexa(0x00ff0080));
    }

    #[test]
    fn brightness_rule() {
        assert!(Rgba::hex(0x1e1e22).is_dark());
        assert!(!Rgba::hex(0xffffff).is_dark());
        // 299·128 + 587·128 + 114·128 = 128 000 → exactly 128: light.
        assert!(!Rgba::hex(0x808080).is_dark());
        assert!(Rgba::hex(0x7f7f7f).is_dark());
    }

    #[test]
    fn scaling_rounds_down_and_clamps() {
        assert_eq!(Rgba::hex(0x282a36).scale(80), Rgba::hex(0x20212b));
        assert_eq!(Rgba::hex(0xf8f8f2).scale(70), Rgba::hex(0xadada9));
        assert_eq!(Rgba::hex(0xc8c8c8).scale(160), Rgba::hex(0xffffff));
    }

    #[test]
    fn hsl() {
        assert_eq!(Rgba::from_hsl(0.0, 1.0, 0.5), Rgba::hex(0xff0000));
        assert_eq!(Rgba::from_hsl(120.0, 1.0, 0.5), Rgba::hex(0x00ff00));
        assert_eq!(Rgba::from_hsl(240.0, 1.0, 0.25), Rgba::hex(0x000080));
        assert_eq!(Rgba::from_hsl(0.0, 0.0, 1.0), Rgba::hex(0xffffff));
    }

    #[test]
    fn alpha_and_mix() {
        assert_eq!(Rgba::hex(0x000000).alpha(0.5).a, 128);
        assert_eq!(
            Rgba::hex(0x000000).mix(Rgba::hex(0xffffff), 0.5),
            Rgba::hex(0x808080)
        );
        assert!(Rgba::hex(0xffffff).luminance() > 0.99);
    }

    #[test]
    fn contrast_is_the_wcag_ratio() {
        let white = Rgba::hex(0xffffff);
        assert!((Rgba::hex(0x000000).contrast(white) - 21.0).abs() < 1e-9);
        assert!((white.contrast(white) - 1.0).abs() < 1e-9);
        // The two greys on either side of 4.5 on white.
        assert!(Rgba::hex(0x767676).contrast(white) > 4.5);
        assert!(white.contrast(Rgba::hex(0x777777)) < 4.5);
    }

    #[test]
    fn toward_moves_as_little_as_it_takes() {
        let (black, white) = (Rgba::hex(0x000000), Rgba::hex(0xffffff));
        let grey = Rgba::hex(0x999999);
        // Enough already.
        assert_eq!(grey.toward(black, &[white], 2.0), grey);
        let darker = grey.toward(black, &[white], 4.5);
        assert!((4.5..4.7).contains(&darker.contrast(white)), "{darker:?}");
        // Out of reach.
        assert_eq!(grey.toward(white, &[white], 4.5), white);
    }
}
