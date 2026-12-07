//! Per-tab back/forward history (spec 11, "Per-tab history").
//!
//! The history holds the visited places around the current one: `back` ends
//! with the previous place, `forward` ends with the next one.

#[derive(Clone, Debug)]
pub struct History<T> {
    back: Vec<T>,
    forward: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        History {
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl<T> History<T> {
    /// Record leaving `current` for a new place: it becomes the back entry
    /// and any forward entries are dropped.
    pub fn visit(&mut self, current: T) {
        self.back.push(current);
        self.forward.clear();
    }

    /// Step back from `current`. Returns the place to go to, or `None` (and
    /// gives `current` back untouched) when there is nothing behind.
    pub fn back(&mut self, current: T) -> Result<T, T> {
        match self.back.pop() {
            Some(previous) => {
                self.forward.push(current);
                Ok(previous)
            }
            None => Err(current),
        }
    }

    /// Step forward from `current`, like [`History::back`].
    pub fn forward(&mut self, current: T) -> Result<T, T> {
        match self.forward.pop() {
            Some(next) => {
                self.back.push(current);
                Ok(next)
            }
            None => Err(current),
        }
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Entries behind the current place, oldest first.
    #[allow(dead_code)] // history menus (long-press on back) use this
    pub fn back_entries(&self) -> &[T] {
        &self.back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward() {
        let mut h = History::default();
        let mut current = 1;
        for next in [2, 3, 4] {
            h.visit(current);
            current = next;
        }
        current = h.back(current).unwrap();
        assert_eq!(current, 3);
        current = h.back(current).unwrap();
        assert_eq!(current, 2);
        assert!(h.can_go_forward());
        current = h.forward(current).unwrap();
        assert_eq!(current, 3);
        assert_eq!(h.back_entries(), &[1, 2]);
    }

    #[test]
    fn visiting_drops_forward_entries() {
        let mut h = History::default();
        h.visit(1);
        let current = h.back(2).unwrap();
        assert_eq!(current, 1);
        h.visit(current);
        assert!(!h.can_go_forward());
        assert_eq!(h.forward(5), Err(5));
    }

    #[test]
    fn empty_history() {
        let mut h: History<i32> = History::default();
        assert!(!h.can_go_back());
        assert_eq!(h.back(7), Err(7));
    }
}
