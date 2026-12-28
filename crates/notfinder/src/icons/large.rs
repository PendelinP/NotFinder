//! The icons larger than 16 pt, for Icon view above all (spec 12 "Icons and
//! badges"). Most items share their type's icon, but every app has its own,
//! and a 128 pt one takes 256 KB. So this keeps a budget: when it is
//! exceeded, the icons that weren't drawn for the longest time go. Those on
//! screen stay whatever they take, or they would be rendered over and over.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// Enough for a few screens full of apps at the largest size.
pub const BUDGET: usize = 96 * 1024 * 1024;
/// What was drawn this recently counts as on screen.
const ON_SCREEN: Duration = Duration::from_secs(2);

struct Slot<V> {
    value: V,
    bytes: usize,
    drawn: Instant,
}

pub struct LargeIcons<K, V> {
    slots: HashMap<K, Slot<V>>,
    bytes: usize,
    budget: usize,
}

impl<K: Clone + Eq + Hash, V> LargeIcons<K, V> {
    pub fn new(budget: usize) -> Self {
        LargeIcons {
            slots: HashMap::new(),
            bytes: 0,
            budget,
        }
    }

    /// The value for `key`, which is drawn `now`.
    pub fn get(&mut self, key: &K, now: Instant) -> Option<&V> {
        let slot = self.slots.get_mut(key)?;
        slot.drawn = now;
        Some(&slot.value)
    }

    /// Insert or replace `key`. Returns the values that had to go, so the
    /// caller can free their GPU copies.
    pub fn insert(&mut self, key: K, value: V, bytes: usize, now: Instant) -> Vec<V> {
        let slot = Slot {
            value,
            bytes,
            drawn: now,
        };
        self.bytes += bytes;
        let mut gone = Vec::new();
        if let Some(old) = self.slots.insert(key, slot) {
            self.bytes -= old.bytes;
            gone.push(old.value);
        }
        if self.bytes <= self.budget {
            return gone;
        }
        let mut old: Vec<(Instant, K)> = self
            .slots
            .iter()
            .filter(|(_, s)| s.bytes > 0 && now.duration_since(s.drawn) >= ON_SCREEN)
            .map(|(k, s)| (s.drawn, k.clone()))
            .collect();
        old.sort_by_key(|(drawn, _)| *drawn);
        for (_, key) in old {
            if self.bytes <= self.budget {
                break;
            }
            if let Some(slot) = self.slots.remove(&key) {
                self.bytes -= slot.bytes;
                gone.push(slot.value);
            }
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn the_longest_unseen_icons_go_first() {
        let start = Instant::now();
        let mut icons = LargeIcons::new(100);
        assert!(icons.insert("mail", 1, 40, start).is_empty());
        assert!(icons.insert("maps", 2, 40, start + seconds(1)).is_empty());
        assert_eq!(icons.get(&"mail", start + seconds(5)), Some(&1));
        assert_eq!(icons.insert("news", 3, 40, start + seconds(9)), vec![2]);
        assert_eq!(icons.bytes, 80);
        assert_eq!(icons.get(&"maps", start + seconds(9)), None);
    }

    #[test]
    fn icons_on_screen_stay_even_over_the_budget() {
        let start = Instant::now();
        let mut icons = LargeIcons::new(100);
        for app in 0..10 {
            assert!(icons.insert(app, app, 40, start).is_empty());
        }
        assert_eq!(icons.bytes, 400);
        // Scrolled away: the next one takes it back below the budget.
        let gone = icons.insert(10, 10, 40, start + seconds(3));
        assert_eq!((gone.len(), icons.bytes), (9, 80));
        assert!(icons.get(&10, start + seconds(3)).is_some());
    }

    #[test]
    fn icons_being_rendered_are_not_forgotten() {
        // They take no room, and would be rendered twice.
        let start = Instant::now();
        let mut icons = LargeIcons::new(10);
        icons.insert("loading", 0, 0, start);
        icons.insert("a", 1, 10, start);
        assert_eq!(icons.insert("b", 2, 10, start + seconds(5)), vec![1]);
        assert_eq!(icons.get(&"loading", start + seconds(5)), Some(&0));
    }

    #[test]
    fn a_rendered_icon_replaces_its_placeholder() {
        let start = Instant::now();
        let mut icons = LargeIcons::new(100);
        icons.insert("a", 0, 0, start);
        assert_eq!(icons.insert("a", 1, 60, start), vec![0]);
        assert_eq!(icons.bytes, 60);
    }
}
