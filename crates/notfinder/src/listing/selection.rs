//! The selection model of a listing (spec 12 "Selection model",
//! "Keyboard navigation"; 17 "Selection and scroll preservation";
//! 00-decisions #14: ⇧-click keeps the original anchor).
//!
//! Indices are display indices (positions in the arranged list). Pure.

use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    selected: HashSet<usize>,
    /// The focused item: anchor for keyboard moves, rename, Open.
    focused: Option<usize>,
    /// Pivot for ⇧-ranges (mouse and keyboard).
    anchor: Option<usize>,
}

impl Selection {
    pub fn focused(&self) -> Option<usize> {
        self.focused
    }

    pub fn is_selected(&self, ix: usize) -> bool {
        self.selected.contains(&ix)
    }

    pub fn len(&self) -> usize {
        self.selected.len()
    }

    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    /// Selected indices in no order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.selected.iter().copied()
    }

    /// Selected indices in display order.
    pub fn sorted(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.selected.iter().copied().collect();
        v.sort_unstable();
        v
    }

    /// Plain click: only `ix` is selected and focused.
    pub fn click(&mut self, ix: usize) {
        self.selected.clear();
        self.selected.insert(ix);
        self.focused = Some(ix);
        self.anchor = Some(ix);
    }

    /// ⌘-click: toggle `ix`. An added item becomes focused; removing one
    /// leaves the focus where it was.
    pub fn toggle(&mut self, ix: usize) {
        if !self.selected.remove(&ix) {
            self.selected.insert(ix);
            self.focused = Some(ix);
            self.anchor = Some(ix);
        }
    }

    /// ⇧-click: select the range from the anchor to `ix`, replacing the
    /// selection. The anchor stays, the clicked item becomes focused.
    pub fn extend_to(&mut self, ix: usize) {
        let Some(anchor) = self.anchor.or(self.focused) else {
            self.click(ix);
            return;
        };
        self.anchor = Some(anchor);
        self.select_range(anchor, ix);
        self.focused = Some(ix);
    }

    fn select_range(&mut self, a: usize, b: usize) {
        self.selected.clear();
        self.selected.extend(a.min(b)..=a.max(b));
    }

    /// Keyboard move to `target(current_focus)`, clamped to the list. With
    /// `extend`, the selection becomes the range from the pivot; otherwise
    /// the new focus is the only selection. With no focus, the first move
    /// lands on the first item.
    pub fn move_focus(&mut self, len: usize, extend: bool, target: impl FnOnce(usize) -> isize) {
        if len == 0 {
            return;
        }
        let new = match self.focused {
            None => 0,
            Some(f) => target(f.min(len - 1)).clamp(0, len as isize - 1) as usize,
        };
        if extend {
            let pivot = self.anchor.or(self.focused).unwrap_or(new);
            self.anchor = Some(pivot);
            self.select_range(pivot, new);
            self.focused = Some(new);
        } else {
            self.click(new);
        }
    }

    /// ⌘A: every displayed item. The focus stays (or goes to the first item).
    pub fn select_all(&mut self, len: usize) {
        self.selected = (0..len).collect();
        if self.focused.is_none() && len > 0 {
            self.focused = Some(0);
        }
    }

    /// Esc: clear the selection; the focused item stays.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    /// Forget everything (navigation, click on empty space).
    pub fn reset(&mut self) {
        *self = Selection::default();
    }

    /// Carry the selection over to a re-arranged list. `map` turns an old
    /// display index into the new one, or `None` if the item is gone.
    /// A vanished focused item moves the focus to the nearest surviving item
    /// above it (else below); if the selection became empty, that item is
    /// selected too, so deleting items one after another walks up the list.
    pub fn remap(&self, old_len: usize, map: impl Fn(usize) -> Option<usize>) -> Selection {
        let selected: HashSet<usize> = self.selected.iter().filter_map(|&i| map(i)).collect();
        let mut next = Selection {
            anchor: self.anchor.and_then(&map),
            focused: None,
            selected,
        };
        if let Some(f) = self.focused {
            match map(f) {
                Some(n) => next.focused = Some(n),
                None => {
                    let nearest = (0..f.min(old_len))
                        .rev()
                        .find_map(&map)
                        .or_else(|| (f + 1..old_len).find_map(&map));
                    next.focused = nearest;
                    if let (Some(n), true) = (nearest, next.selected.is_empty()) {
                        next.selected.insert(n);
                    }
                }
            }
        }
        next
    }

    /// Marquee: exactly `items` are selected. Focus and pivot are kept.
    pub fn set_selected(&mut self, items: impl IntoIterator<Item = usize>) {
        self.selected.clear();
        self.selected.extend(items);
    }

    /// Focus `ix` without changing the selection (end of a marquee).
    pub fn set_focused(&mut self, ix: Option<usize>) {
        self.focused = ix;
        self.anchor = ix;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marquee_sets_the_selection_only() {
        let mut s = Selection::default();
        s.set_selected(3..=5);
        assert_eq!(s.sorted(), vec![3, 4, 5]);
        assert_eq!(s.focused(), None);
        s.set_focused(Some(5));
        s.extend_to(7);
        assert_eq!(s.sorted(), vec![5, 6, 7]);
    }

    #[test]
    fn click_toggle_and_range() {
        let mut s = Selection::default();
        s.click(3);
        assert_eq!(s.sorted(), vec![3]);
        s.toggle(5);
        assert_eq!(s.sorted(), vec![3, 5]);
        assert_eq!(s.focused(), Some(5));
        s.toggle(3);
        assert_eq!(s.sorted(), vec![5]);
        assert_eq!(s.focused(), Some(5));
        s.click(2);
        s.extend_to(5);
        assert_eq!(s.sorted(), vec![2, 3, 4, 5]);
        // The anchor stays at 2 (Finder style).
        s.extend_to(0);
        assert_eq!(s.sorted(), vec![0, 1, 2]);
        assert_eq!(s.focused(), Some(0));
    }

    #[test]
    fn shift_click_without_focus_selects_one() {
        let mut s = Selection::default();
        s.extend_to(4);
        assert_eq!(s.sorted(), vec![4]);
    }

    #[test]
    fn keyboard_moves() {
        let mut s = Selection::default();
        s.move_focus(10, false, |f| f as isize + 1);
        assert_eq!((s.sorted(), s.focused()), (vec![0], Some(0)));
        s.move_focus(10, false, |f| f as isize + 1);
        assert_eq!(s.sorted(), vec![1]);
        s.move_focus(10, false, |f| f as isize - 5);
        assert_eq!(s.sorted(), vec![0]);
        s.move_focus(10, false, |_| 99);
        assert_eq!(s.sorted(), vec![9]);
    }

    #[test]
    fn shift_arrows_grow_and_shrink_from_pivot() {
        let mut s = Selection::default();
        s.click(5);
        s.move_focus(10, true, |f| f as isize + 1);
        s.move_focus(10, true, |f| f as isize + 1);
        assert_eq!(s.sorted(), vec![5, 6, 7]);
        s.move_focus(10, true, |f| f as isize - 1);
        assert_eq!(s.sorted(), vec![5, 6]);
        s.move_focus(10, true, |f| f as isize - 3);
        assert_eq!(s.sorted(), vec![3, 4, 5]);
        // A plain move forgets the pivot.
        s.move_focus(10, false, |f| f as isize + 1);
        assert_eq!(s.sorted(), vec![4]);
    }

    #[test]
    fn select_all_and_clear() {
        let mut s = Selection::default();
        s.select_all(4);
        assert_eq!(s.len(), 4);
        assert_eq!(s.focused(), Some(0));
        s.clear();
        assert!(s.is_empty());
        assert_eq!(s.focused(), Some(0));
        s.move_focus(0, false, |f| f as isize + 1);
        assert_eq!(s.focused(), Some(0));
    }

    #[test]
    fn remap_keeps_survivors() {
        let mut s = Selection::default();
        s.click(1);
        s.toggle(3);
        // Item 2 was removed; everything after shifts up by one.
        let map = |i: usize| match i {
            2 => None,
            i if i > 2 => Some(i - 1),
            i => Some(i),
        };
        let r = s.remap(5, map);
        assert_eq!(r.sorted(), vec![1, 2]);
        assert_eq!(r.focused(), Some(2));
    }

    #[test]
    fn remap_moves_focus_up_when_it_vanishes() {
        let mut s = Selection::default();
        s.click(2);
        let r = s.remap(4, |i| if i == 2 { None } else { Some(i.min(2)) });
        assert_eq!(r.focused(), Some(1));
        assert_eq!(r.sorted(), vec![1]);
        let mut top = Selection::default();
        top.click(0);
        let r = top.remap(3, |i| if i == 0 { None } else { Some(i - 1) });
        assert_eq!(r.focused(), Some(0));
        let r = top.remap(1, |_| None);
        assert_eq!(r.focused(), None);
        assert!(r.is_empty());
    }
}
