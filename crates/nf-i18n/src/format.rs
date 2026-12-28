//! Numbers, dates and quotation marks as the language of the interface
//! writes them. They are texts like the others, so each language has its own
//! in its file.

use crate::{tf, tr_in};

/// The sign between the whole part and the decimals: 1.5 or 1,5.
pub fn decimal_separator() -> &'static str {
    tr_in("the sign before decimals", ".")
}

/// The sign between thousands: 1,234 or 1.234.
pub fn thousands_separator() -> &'static str {
    tr_in("the sign between thousands", ",")
}

/// Date and time, as a pattern of `strftime`. Use `nf_core::format`, which
/// writes them.
pub fn date_time_pattern() -> &'static str {
    tr_in("date and time", "%b %-d, %Y %-I:%M %p")
}

/// A day to type in, as a pattern of `strftime`. Use `nf_core::format`,
/// which reads and writes them.
pub fn day_pattern() -> &'static str {
    tr_in("day", "%Y-%m-%d")
}

/// A name in quotation marks: “a.txt”, in German „a.txt“.
pub fn quoted(name: &str) -> String {
    tf!("“{name}”")
}

/// A number with `decimals` places: `1.5`, in German `1,5`.
pub fn decimal(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', decimal_separator())
}

/// 1234567 → `1,234,567`, in German `1.234.567`.
pub fn thousands(n: u64) -> String {
    let separator = thousands_separator();
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{with_language, Language};

    #[test]
    fn names() {
        assert_eq!(quoted("a.txt"), "“a.txt”");
        with_language(Language::GERMAN, || assert_eq!(quoted("a.txt"), "„a.txt“"));
    }

    #[test]
    fn numbers() {
        assert_eq!(decimal(1.25, 1), "1.2");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
        with_language(Language::GERMAN, || {
            assert_eq!(decimal(1.5, 1), "1,5");
            assert_eq!(decimal(-3.0, 0), "-3");
            assert_eq!(thousands(1_234_567), "1.234.567");
        });
    }
}
