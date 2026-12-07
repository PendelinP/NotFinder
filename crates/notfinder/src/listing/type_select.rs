//! Type-to-select: typing a name prefix selects the first matching item.
//!
//! Spec 12 replaces this with type-to-filter once the filter bar exists;
//! `Listing::on_printable_key` is the single place to switch over.

use std::time::{Duration, Instant};

use nf_core::natural::starts_with_ignore_case;

/// Typing pauses longer than this start a new prefix.
pub const TIMEOUT: Duration = Duration::from_millis(1000);

#[derive(Debug, Default)]
pub struct TypeSelect {
    buffer: String,
    last: Option<Instant>,
}

impl TypeSelect {
    /// Add typed text and return the prefix to search for.
    pub fn push(&mut self, text: &str, now: Instant) -> &str {
        if self.last.is_none_or(|t| now.duration_since(t) > TIMEOUT) {
            self.buffer.clear();
        }
        self.buffer.push_str(text);
        self.last = Some(now);
        &self.buffer
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.last = None;
    }
}

/// Index of the first name starting with `prefix` (case-insensitive).
pub fn find_prefix<'a>(names: impl IntoIterator<Item = &'a str>, prefix: &str) -> Option<usize> {
    if prefix.is_empty() {
        return None;
    }
    names
        .into_iter()
        .position(|name| starts_with_ignore_case(name, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_accumulates_then_resets() {
        let mut t = TypeSelect::default();
        let start = Instant::now();
        assert_eq!(t.push("d", start), "d");
        assert_eq!(t.push("o", start + Duration::from_millis(300)), "do");
        assert_eq!(t.push("x", start + Duration::from_millis(2000)), "x");
    }

    #[test]
    fn finds_first_match() {
        let names = ["Applications", "Desktop", "Documents", "Downloads"];
        assert_eq!(find_prefix(names, "do"), Some(2));
        assert_eq!(find_prefix(names, "DOW"), Some(3));
        assert_eq!(find_prefix(names, "z"), None);
        assert_eq!(find_prefix(names, ""), None);
    }
}
