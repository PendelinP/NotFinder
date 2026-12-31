//! The two lists and the results between them scroll as one (spec 44
//! "Rows"): the one that moved since the last frame leads, the others
//! follow.

use gpui::{canvas, point, prelude::*, IntoElement, Pixels, UniformListScrollHandle, WeakEntity};

use super::Comparison;

/// Lists of different heights would chase each other: give up after this
/// many frames without anybody scrolling.
const MAX_CHASE: u8 = 3;

/// Where the lists were in the last frame.
#[derive(Default)]
pub struct Together {
    at: Pixels,
    chased: u8,
}

impl Together {
    /// Where all of them go, given where they are.
    fn follow(&mut self, offsets: &[Pixels]) -> Pixels {
        // Several may move at once, for example when a shorter result pushes
        // them all up: any of them will do.
        if let Some(&moved) = offsets.iter().find(|&&y| y != self.at) {
            self.at = moved;
        }
        self.at
    }

    /// Bring `handles` together, before they are drawn.
    pub fn align(&mut self, handles: &[UniformListScrollHandle]) {
        let offsets: Vec<Pixels> = handles.iter().map(y_of).collect();
        let y = self.follow(&offsets);
        for (handle, at) in handles.iter().zip(offsets) {
            if at != y {
                let base = &handle.0.borrow().base_handle;
                base.set_offset(point(base.offset().x, y));
            }
        }
    }

    /// Whether another frame is needed because drawing moved a list (it
    /// scrolled to an item, or got shorter).
    fn needs_another(&mut self, handles: &[UniformListScrollHandle]) -> bool {
        let together = handles.iter().all(|handle| y_of(handle) == self.at);
        self.chase(together)
    }

    fn chase(&mut self, together: bool) -> bool {
        self.chased = if together {
            0
        } else {
            self.chased.saturating_add(1)
        };
        !together && self.chased <= MAX_CHASE
    }
}

fn y_of(handle: &UniformListScrollHandle) -> Pixels {
    handle.0.borrow().base_handle.offset().y
}

/// Draws nothing. Placed after the lists, it looks where they ended up.
pub(super) fn watch(comparison: WeakEntity<Comparison>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            let again = comparison.update(cx, |this, cx| {
                let handles = this.scroll_handles(cx);
                this.together.needs_another(&handles)
            });
            if again.unwrap_or(false) {
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn the_list_that_moved_leads() {
        let mut together = Together::default();
        let all = |a: f32, b: f32, c: f32| [px(a), px(b), px(c)];
        assert_eq!(together.follow(&all(0., 0., 0.)), px(0.));
        // The wheel over the right list, the middle, the left one.
        assert_eq!(together.follow(&all(0., 0., -40.)), px(-40.));
        assert_eq!(together.follow(&all(-40., -90., -40.)), px(-90.));
        assert_eq!(together.follow(&all(0., -90., -90.)), px(0.));
        assert_eq!(together.follow(&all(0., 0., 0.)), px(0.));
    }

    /// Until both folders were read, the lists may stay apart for long.
    #[test]
    fn lists_that_stay_apart_are_not_chased_forever() {
        let mut together = Together::default();
        let frames: Vec<bool> = (0..300).map(|_| together.chase(false)).collect();
        assert_eq!(frames.iter().filter(|&&another| another).count(), 3);
        assert!(!together.chase(true));
        assert!(together.chase(false));
    }
}
