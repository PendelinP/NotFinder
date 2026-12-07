//! Built-in themes. To add one: create a file with a `NAME` and a
//! `theme()` function (copy `notfinder_light.rs`), declare it below and add
//! one line to [`builtin`].

pub mod notfinder_dark;
pub mod notfinder_light;

use crate::theme::Theme;

/// The default theme's name.
pub const DEFAULT: &str = notfinder_dark::NAME;

/// Every built-in theme, in the order the Settings window lists them.
pub fn builtin() -> Vec<Theme> {
    vec![notfinder_dark::theme(), notfinder_light::theme()]
}

/// A built-in theme by name (case-insensitive).
pub fn by_name(name: &str) -> Option<Theme> {
    builtin()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique() {
        let all = builtin();
        let names: HashSet<_> = all.iter().map(|t| t.name.to_lowercase()).collect();
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn default_exists() {
        assert_eq!(by_name(DEFAULT).unwrap().name, DEFAULT);
        assert!(by_name("notfinder light").is_some());
        assert!(by_name("nope").is_none());
    }

    #[test]
    fn text_is_readable_on_background() {
        for theme in builtin() {
            let bg = theme.palette.background.luminance();
            let fg = theme.palette.text.luminance();
            assert!((bg - fg).abs() > 0.5, "{} has low contrast", theme.name);
            assert_eq!(
                theme.is_dark(),
                bg < 0.5,
                "{} appearance mismatch",
                theme.name
            );
        }
    }
}
