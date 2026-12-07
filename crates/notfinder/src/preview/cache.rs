//! A small least-recently-used cache with an entry and a byte budget
//! (spec 32 §2 "Cache", §4.2 page cache). The newest entry is always kept,
//! even if it alone exceeds the budget. Pure.

use std::collections::HashMap;
use std::hash::Hash;

struct Slot<V> {
    value: V,
    bytes: usize,
    used: u64,
}

pub struct Lru<K, V> {
    slots: HashMap<K, Slot<V>>,
    clock: u64,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl<K: Eq + Hash + Clone, V> Lru<K, V> {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Lru {
            slots: HashMap::new(),
            clock: 0,
            bytes: 0,
            max_entries: max_entries.max(1),
            max_bytes,
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The value for `key`, marking it as recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let now = self.tick();
        let slot = self.slots.get_mut(key)?;
        slot.used = now;
        Some(&slot.value)
    }

    /// The value for `key` without touching its age.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.slots.get(key).map(|s| &s.value)
    }

    #[cfg(test)]
    pub fn contains(&self, key: &K) -> bool {
        self.slots.contains_key(key)
    }

    /// Insert (or replace) `key`. Returns the values that were evicted (and
    /// the replaced one), oldest first, so the caller can release them.
    pub fn insert(&mut self, key: K, value: V, bytes: usize) -> Vec<V> {
        let now = self.tick();
        let mut evicted = Vec::new();
        if let Some(old) = self.slots.remove(&key) {
            self.bytes -= old.bytes;
            evicted.push(old.value);
        }
        self.bytes += bytes;
        self.slots.insert(
            key.clone(),
            Slot {
                value,
                bytes,
                used: now,
            },
        );
        while self.slots.len() > 1
            && (self.slots.len() > self.max_entries || self.bytes > self.max_bytes)
        {
            let oldest = self
                .slots
                .iter()
                .filter(|(k, _)| **k != key)
                .min_by_key(|(_, s)| s.used)
                .map(|(k, _)| k.clone());
            let Some(oldest) = oldest else { break };
            if let Some(slot) = self.slots.remove(&oldest) {
                self.bytes -= slot.bytes;
                evicted.push(slot.value);
            }
        }
        evicted
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let slot = self.slots.remove(key)?;
        self.bytes -= slot.bytes;
        Some(slot.value)
    }

    /// Remove every entry matching `predicate`; returns the removed values.
    #[cfg(test)]
    pub fn remove_where(&mut self, mut predicate: impl FnMut(&K) -> bool) -> Vec<V> {
        let keys: Vec<K> = self
            .slots
            .keys()
            .filter(|k| predicate(k))
            .cloned()
            .collect();
        keys.iter().filter_map(|k| self.remove(k)).collect()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    #[cfg(test)]
    pub fn total_bytes(&self) -> usize {
        self.bytes
    }

    /// Keys of all entries (any order).
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.slots.keys()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_least_recently_used_by_count() {
        let mut lru = Lru::new(2, usize::MAX);
        assert!(lru.insert("a", 1, 1).is_empty());
        assert!(lru.insert("b", 2, 1).is_empty());
        assert_eq!(lru.get(&"a"), Some(&1)); // a is now newer than b
        assert_eq!(lru.insert("c", 3, 1), vec![2]);
        assert!(lru.contains(&"a") && lru.contains(&"c") && !lru.contains(&"b"));
        assert_eq!(lru.len(), 2);
    }

    #[test]
    fn evicts_by_bytes_but_keeps_the_newest() {
        let mut lru = Lru::new(10, 100);
        lru.insert("a", 1, 60);
        lru.insert("b", 2, 30);
        assert_eq!(lru.insert("c", 3, 50), vec![1]);
        assert_eq!(lru.total_bytes(), 80);
        assert_eq!(lru.insert("huge", 4, 500), vec![2, 3]);
        assert_eq!(lru.len(), 1);
        assert_eq!(lru.peek(&"huge"), Some(&4));
    }

    #[test]
    fn replacing_returns_the_old_value() {
        let mut lru = Lru::new(4, 100);
        lru.insert("a", 1, 10);
        assert_eq!(lru.insert("a", 2, 20), vec![1]);
        assert_eq!(lru.total_bytes(), 20);
        assert_eq!(lru.remove(&"a"), Some(2));
        assert_eq!(lru.total_bytes(), 0);
    }

    #[test]
    fn removes_matching() {
        let mut lru = Lru::new(10, 1000);
        lru.insert((1, 'a'), 1, 1);
        lru.insert((1, 'b'), 2, 1);
        lru.insert((2, 'a'), 3, 1);
        let mut removed = lru.remove_where(|k| k.0 == 1);
        removed.sort();
        assert_eq!(removed, vec![1, 2]);
        assert_eq!(lru.len(), 1);
    }
}
