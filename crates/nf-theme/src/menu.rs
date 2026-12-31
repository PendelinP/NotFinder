//! The look of NotFinder's own pop-up menus (docs/specs/33-themes.md §4).
//!
//! Until the user picks a menu colour, the menu follows the theme: its
//! background is the Surface role and its text the Text role. Picking either
//! colour makes both custom. Opacity and text size are always user values.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::color::Rgba;
use crate::contrast::READABLE;
use crate::theme::Theme;

pub const OPACITY_MIN: u8 = 0;
pub const OPACITY_MAX: u8 = 100;
pub const OPACITY_STEP: u8 = 10;
pub const OPACITY_DEFAULT: u8 = 100;
pub const FONT_SIZE_MIN: u8 = 9;
pub const FONT_SIZE_MAX: u8 = 24;
pub const FONT_SIZE_DEFAULT: u8 = 14;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuStyle {
    pub background: Rgba,
    pub text: Rgba,
    /// Background opacity in percent, 0–100.
    pub opacity: u8,
    /// Menu font size in px, 9–24.
    pub font_size: u8,
    /// The user picked a colour; the colours no longer follow the theme.
    pub custom: bool,
}

impl MenuStyle {
    /// The default style for `theme`: follows the theme, 100 %, 14 px.
    pub fn for_theme(theme: &Theme) -> Self {
        MenuStyle {
            background: theme.palette.surface,
            text: theme.palette.text,
            opacity: OPACITY_DEFAULT,
            font_size: FONT_SIZE_DEFAULT,
            custom: false,
        }
    }

    /// Re-derive non-custom colours from `theme` (after a theme change and
    /// at launch).
    pub fn follow(&mut self, theme: &Theme) {
        if !self.custom {
            self.background = theme.palette.surface;
            self.text = theme.palette.text;
        }
    }

    pub fn set_background(&mut self, color: Rgba) {
        self.background = color.opaque();
        self.custom = true;
    }

    pub fn set_text(&mut self, color: Rgba) {
        self.text = color.opaque();
        self.custom = true;
    }

    /// Change the opacity by `steps` × 10 %, clamped to 0–100.
    pub fn step_opacity(&mut self, steps: i32) {
        let value = self.opacity as i32 + steps * OPACITY_STEP as i32;
        self.opacity = value.clamp(OPACITY_MIN as i32, OPACITY_MAX as i32) as u8;
    }

    /// Change the text size by `steps` px, clamped to 9–24.
    pub fn step_font_size(&mut self, steps: i32) {
        let value = self.font_size as i32 + steps;
        self.font_size = value.clamp(FONT_SIZE_MIN as i32, FONT_SIZE_MAX as i32) as u8;
    }

    /// The colour of headings and of the fixed keys next to an entry: fainter
    /// than the entries, but people still have to read it.
    pub fn secondary_text(&self) -> Rgba {
        self.background
            .mix(self.text, 0.45)
            .toward(self.text, &[self.background], READABLE)
    }

    /// The menu background with the opacity applied.
    pub fn background_with_opacity(&self) -> Rgba {
        self.background.alpha(self.opacity as f32 / 100.0)
    }

    /// Read a stored style. Every field falls back on its own: a broken
    /// colour gets the theme's, numbers are clamped (spec 33 §4).
    pub fn from_value(value: Option<&Value>, theme: &Theme) -> Self {
        let mut style = MenuStyle::for_theme(theme);
        let Some(obj) = value.and_then(Value::as_object) else {
            return style;
        };
        let color = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .and_then(|s| Rgba::parse(s).ok())
        };
        style.custom = obj.get("custom").and_then(Value::as_bool).unwrap_or(false);
        if style.custom {
            match (color("background"), color("text")) {
                (Some(bg), Some(text)) => {
                    style.background = bg.opaque();
                    style.text = text.opaque();
                }
                (Some(bg), None) => style.background = bg.opaque(),
                (None, Some(text)) => style.text = text.opaque(),
                // Neither colour is readable: follow the theme again.
                (None, None) => style.custom = false,
            }
        }
        let number = |key: &str| obj.get(key).and_then(Value::as_f64);
        if let Some(v) = number("opacity") {
            style.opacity = v.round().clamp(OPACITY_MIN as f64, OPACITY_MAX as f64) as u8;
        }
        if let Some(v) = number("font_size") {
            style.font_size = v.round().clamp(FONT_SIZE_MIN as f64, FONT_SIZE_MAX as f64) as u8;
        }
        style
    }
}

impl Default for MenuStyle {
    fn default() -> Self {
        MenuStyle::for_theme(&Theme::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;
    use serde_json::json;

    #[test]
    fn follows_the_theme_until_customised() {
        let light = presets::by_name("Mint").unwrap();
        let mut style = MenuStyle::default();
        assert!(!style.custom);
        style.follow(&light);
        assert_eq!(style.background, light.palette.surface);
        assert_eq!(style.text, light.palette.text);

        style.set_background(Rgba::hex(0x123456));
        let dark = presets::by_name("Nord").unwrap();
        style.follow(&dark);
        assert_eq!(style.background, Rgba::hex(0x123456));
        assert_eq!(style.text, light.palette.text, "text became custom too");
    }

    #[test]
    fn headings_and_keys_are_readable_in_the_default_themes() {
        for name in [presets::DEFAULT_LIGHT, presets::DEFAULT_DARK] {
            let style = MenuStyle::for_theme(&presets::by_name(name).unwrap());
            let contrast = style.secondary_text().contrast(style.background);
            assert!(contrast >= 4.5, "{name}: {contrast:.3}");
            assert_ne!(style.secondary_text(), style.text, "{name}");
        }
    }

    #[test]
    fn steppers_clamp() {
        let mut style = MenuStyle::default();
        style.step_opacity(1);
        assert_eq!(style.opacity, 100);
        style.step_opacity(-3);
        assert_eq!(style.opacity, 70);
        style.step_opacity(-20);
        assert_eq!(style.opacity, 0);
        style.step_font_size(20);
        assert_eq!(style.font_size, 24);
        style.step_font_size(-100);
        assert_eq!(style.font_size, 9);
    }

    #[test]
    fn loading_falls_back_per_field() {
        let theme = Theme::default();
        let value = json!({
            "background": "#zzzzzz",
            "text": "#ff0000",
            "opacity": 250,
            "font_size": "big",
            "custom": true
        });
        let style = MenuStyle::from_value(Some(&value), &theme);
        assert!(style.custom);
        assert_eq!(style.background, theme.palette.surface);
        assert_eq!(style.text, Rgba::hex(0xff0000));
        assert_eq!(style.opacity, 100);
        assert_eq!(style.font_size, 14);

        let style = MenuStyle::from_value(Some(&json!({ "font_size": 3 })), &theme);
        assert_eq!(style.font_size, 9);
        assert!(!style.custom);
        assert_eq!(
            MenuStyle::from_value(None, &theme),
            MenuStyle::for_theme(&theme)
        );
    }

    #[test]
    fn roundtrip() {
        let mut style = MenuStyle::default();
        style.set_text(Rgba::hex(0xabcdef));
        style.step_opacity(-2);
        let value = serde_json::to_value(&style).unwrap();
        assert_eq!(
            MenuStyle::from_value(Some(&value), &Theme::default()),
            style
        );
    }
}
