//! Palette query history (spec 30 §11): at most 50 distinct queries,
//! newest last, with ↑/↓ navigation.

use serde::{Deserialize, Serialize};

pub const MAX_ENTRIES: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueryHistory {
    /// Oldest first.
    entries: Vec<String>,
    /// Position while navigating (index into `entries`).
    #[serde(skip)]
    cursor: Option<usize>,
}

impl QueryHistory {
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Store `query` (trimmed) as the newest entry; an identical older
    /// entry is removed first. Blank queries are ignored.
    pub fn record(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.entries.retain(|e| e != query);
        self.entries.push(query.to_string());
        if self.entries.len() > MAX_ENTRIES {
            let excess = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..excess);
        }
        self.cursor = None;
    }

    /// One step older: the newest entry first, stopping at the oldest.
    pub fn older(&mut self) -> Option<&str> {
        if self.entries.is_empty() {
            return None;
        }
        let next = match self.cursor {
            None => self.entries.len() - 1,
            Some(i) => i.saturating_sub(1),
        };
        self.cursor = Some(next);
        Some(&self.entries[next])
    }

    /// One step newer; past the newest returns an empty query and leaves
    /// navigation. `None` when not navigating.
    pub fn newer(&mut self) -> Option<&str> {
        let i = self.cursor?;
        if i + 1 < self.entries.len() {
            self.cursor = Some(i + 1);
            Some(&self.entries[i + 1])
        } else {
            self.cursor = None;
            Some("")
        }
    }

    /// The entry currently recalled, if navigating.
    pub fn recalled(&self) -> Option<&str> {
        self.cursor.map(|i| self.entries[i].as_str())
    }

    /// Typing leaves history navigation.
    pub fn reset(&mut self) {
        self.cursor = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_without_duplicates_and_caps() {
        let mut h = QueryHistory::default();
        h.record(" a ");
        h.record("b");
        h.record("a");
        h.record("  ");
        assert_eq!(h.entries(), ["b", "a"]);
        for i in 0..60 {
            h.record(&format!("q{i}"));
        }
        assert_eq!(h.entries().len(), MAX_ENTRIES);
        assert_eq!(h.entries().last().unwrap(), "q59");
    }

    #[test]
    fn navigation() {
        let mut h = QueryHistory::default();
        assert_eq!(h.older(), None);
        h.record("one");
        h.record("two");
        h.record("three");
        assert_eq!(h.older(), Some("three"));
        assert_eq!(h.older(), Some("two"));
        assert_eq!(h.older(), Some("one"));
        assert_eq!(h.older(), Some("one"));
        assert_eq!(h.recalled(), Some("one"));
        assert_eq!(h.newer(), Some("two"));
        assert_eq!(h.newer(), Some("three"));
        assert_eq!(h.newer(), Some(""));
        assert_eq!(h.newer(), None);
        h.older();
        h.reset();
        assert_eq!(h.older(), Some("three"));
    }
}
