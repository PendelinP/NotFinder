//! A plain 8-bit RGBA color that serializes as a hex string.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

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

    /// Relative luminance (0 = black, 1 = white), ignoring alpha.
    pub fn luminance(self) -> f32 {
        let [r, g, b, _] = self.to_f32();
        0.2126 * r + 0.7152 * g + 0.0722 * b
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
    fn alpha_and_mix() {
        assert_eq!(Rgba::hex(0x000000).alpha(0.5).a, 128);
        assert_eq!(
            Rgba::hex(0x000000).mix(Rgba::hex(0xffffff), 0.5),
            Rgba::hex(0x808080)
        );
        assert!(Rgba::hex(0xffffff).luminance() > 0.99);
    }
}
