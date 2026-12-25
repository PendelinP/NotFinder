//! How tall the history above the prompt is (spec 16 "Height"). It grows
//! with the output up to the height the user chose. Dragging its top edge
//! chooses one: from then on the history is exactly that tall, however
//! little there is to show, until `clear` empties it. The file list above
//! always keeps some room.

use crate::prefs::TerminalPrefs;

/// What the file list keeps, with its column header.
const FILE_LIST: f32 = 200.0;
/// The tabs and the path bar above it.
const PANE_BARS: f32 = 62.0;
/// The terminal's own prompt line and borders.
const PROMPT: f32 = 37.0;

/// The tallest the history may be in a window this tall. In small windows
/// the default height always fits, at the file list's expense.
pub fn cap(window_height: f32) -> f32 {
    let strips = f32::from(crate::title_strip::HEIGHT + crate::status_bar::HEIGHT);
    (window_height - strips - PANE_BARS - FILE_LIST - PROMPT).max(TerminalPrefs::DEFAULT_HEIGHT)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Height {
    /// As tall as the output, at most this.
    UpTo(f32),
    Exactly(f32),
}

#[derive(Default)]
pub struct HistoryHeight {
    /// Dragged to this, not saved to the prefs yet.
    unsaved: Option<f32>,
    /// The user dragged the edge and the history wasn't emptied since.
    fixed: bool,
}

impl HistoryHeight {
    /// The height to draw, at most `cap`. `saved` is the preference: it
    /// isn't changed by a small window, so it comes back in a bigger one.
    pub fn get(&self, saved: f32, cap: f32) -> Height {
        let height = self.unsaved.unwrap_or(saved).min(cap);
        if self.fixed {
            Height::Exactly(height)
        } else {
            Height::UpTo(height)
        }
    }

    /// The top edge was dragged to `y`; `bottom` is the history's lower edge.
    /// Returns whether that changes the height.
    pub fn drag_to(&mut self, y: f32, bottom: f32, cap: f32) -> bool {
        let height = (bottom - y).clamp(TerminalPrefs::MIN_HEIGHT, cap);
        if self.fixed && self.unsaved == Some(height) {
            return false;
        }
        self.unsaved = Some(height);
        self.fixed = true;
        true
    }

    pub fn is_fixed(&self) -> bool {
        self.fixed
    }

    /// The dragged height, once: the caller saves it.
    pub fn take_unsaved(&mut self) -> Option<f32> {
        self.unsaved.take()
    }

    /// The edge was double-clicked. The caller saves the default height.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The history is empty again: it starts small and grows.
    pub fn cleared(&mut self) {
        self.fixed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTTOM: f32 = 700.0;
    const CAP: f32 = 400.0;

    fn dragged_to(y: f32) -> HistoryHeight {
        let mut h = HistoryHeight::default();
        assert!(h.drag_to(y, BOTTOM, CAP));
        h
    }

    #[test]
    fn grows_with_the_output_until_dragged() {
        let h = HistoryHeight::default();
        assert_eq!(h.get(140.0, CAP), Height::UpTo(140.0));
        assert_eq!(h.get(333.0, CAP), Height::UpTo(333.0));
    }

    #[test]
    fn the_edge_follows_the_pointer() {
        let mut h = dragged_to(400.0);
        assert_eq!(h.get(140.0, CAP), Height::Exactly(300.0));
        assert!(h.drag_to(550.0, BOTTOM, CAP));
        assert_eq!(h.get(140.0, CAP), Height::Exactly(150.0));
        // Moving sideways changes nothing.
        assert!(!h.drag_to(550.0, BOTTOM, CAP));
    }

    #[test]
    fn drags_stop_at_the_limits() {
        // Upwards at the file list's room, even outside the window.
        for y in [300.0, 100.0, -200.0] {
            assert_eq!(dragged_to(y).get(140.0, CAP), Height::Exactly(CAP));
        }
        // Downwards a few lines stay.
        for y in [650.0, BOTTOM, 2000.0] {
            assert_eq!(dragged_to(y).get(140.0, CAP), Height::Exactly(60.0));
        }
    }

    #[test]
    fn the_file_list_keeps_its_room() {
        // Title strip 34, tabs and path bar 62, status bar 24, prompt 37.
        assert_eq!(cap(740.0), 740.0 - 157.0 - 200.0);
        assert_eq!(cap(1400.0), 1400.0 - 157.0 - 200.0);
        // Small windows: as tall as before the height could be changed.
        assert_eq!(cap(400.0), 140.0);
        assert_eq!(cap(0.0), 140.0);
    }

    #[test]
    fn a_smaller_window_shows_less_and_forgets_nothing() {
        let mut h = dragged_to(320.0);
        let saved = h.take_unsaved().unwrap();
        assert_eq!(saved, 380.0);
        assert_eq!(h.get(saved, cap(600.0)), Height::Exactly(243.0));
        assert_eq!(h.get(saved, cap(400.0)), Height::Exactly(140.0));
        assert_eq!(h.get(saved, cap(1000.0)), Height::Exactly(380.0));
    }

    #[test]
    fn a_dragged_height_is_saved_once_and_stays() {
        let mut h = dragged_to(400.0);
        assert_eq!(h.take_unsaved(), Some(300.0));
        assert_eq!(h.take_unsaved(), None);
        assert_eq!(h.get(300.0, CAP), Height::Exactly(300.0));
        // The drag goes on after the save.
        assert!(h.drag_to(450.0, BOTTOM, CAP));
        assert_eq!(h.take_unsaved(), Some(250.0));
    }

    #[test]
    fn after_clear_it_grows_again_up_to_the_dragged_height() {
        let mut h = dragged_to(400.0);
        assert!(h.is_fixed());
        // Before the drag is saved …
        h.cleared();
        assert!(!h.is_fixed());
        assert_eq!(h.get(140.0, CAP), Height::UpTo(300.0));
        // … and after.
        assert_eq!(h.take_unsaved(), Some(300.0));
        assert_eq!(h.get(300.0, CAP), Height::UpTo(300.0));
    }

    #[test]
    fn a_double_click_forgets_the_drag() {
        let mut h = dragged_to(400.0);
        h.reset();
        assert_eq!(h.take_unsaved(), None);
        assert_eq!(h.get(140.0, CAP), Height::UpTo(140.0));
    }
}
