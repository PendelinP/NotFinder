//! Numbers and dates as the language of the interface writes them.

use crate::{language, Language};

/// The sign between the whole part and the decimals: 1.5 or 1,5.
pub fn decimal_separator() -> char {
    match language() {
        Language::English => '.',
        Language::German => ',',
    }
}

/// The sign between thousands: 1,234 or 1.234.
pub fn thousands_separator() -> char {
    match language() {
        Language::English => ',',
        Language::German => '.',
    }
}

/// A name in quotation marks: “a.txt”, in German „a.txt“.
pub fn quoted(name: &str) -> String {
    match language() {
        Language::English => format!("“{name}”"),
        Language::German => format!("„{name}“"),
    }
}

/// A number with `decimals` places: `1.5`, in German `1,5`.
pub fn decimal(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match decimal_separator() {
        '.' => text,
        separator => text.replace('.', &separator.to_string()),
    }
}

/// 1234567 → `1,234,567`, in German `1.234.567`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(thousands_separator());
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::with_language;

    #[test]
    fn names() {
        assert_eq!(quoted("a.txt"), "“a.txt”");
        with_language(Language::German, || assert_eq!(quoted("a.txt"), "„a.txt“"));
    }

    #[test]
    fn numbers() {
        assert_eq!(decimal(1.25, 1), "1.2");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
        with_language(Language::German, || {
            assert_eq!(decimal(1.5, 1), "1,5");
            assert_eq!(decimal(-3.0, 0), "-3");
            assert_eq!(thousands(1_234_567), "1.234.567");
        });
    }
}
