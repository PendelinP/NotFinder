//! Two-finger trackpad swipes over a pane (spec 40 F21): left goes up to
//! the parent folder, right goes back down into the folder the tab came up
//! from.
//!
//! macOS hands "swipe between pages" to apps as horizontal scrolling, so
//! the detector looks at scroll events. Only real trackpad strokes count:
//! a stroke starts with a `Started` phase and ends with `Ended`. Mouse
//! wheels (no phase) and momentum scrolling after the fingers lift arrive
//! as `Moved` outside a stroke and are ignored.

use gpui::{ScrollDelta, ScrollWheelEvent, TouchPhase};

/// Sideways distance a stroke must cover.
pub const THRESHOLD: f32 = 80.0;
/// It must also be at least this many times its vertical distance.
pub const DOMINANCE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swipe {
    /// Fingers moved left: go up to the parent.
    Left,
    /// Fingers moved right: go back down.
    Right,
}

/// Tracks one stroke at a time.
#[derive(Clone, Debug, Default)]
pub struct SwipeDetector {
    in_stroke: bool,
    fired: bool,
    dx: f32,
    dy: f32,
}

impl SwipeDetector {
    /// Feed a scroll event; returns a swipe at most once per stroke, on the
    /// event that crosses the threshold.
    pub fn feed(&mut self, event: &ScrollWheelEvent) -> Option<Swipe> {
        let (x, y) = match event.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
            // Line deltas come from mouse wheels, never from a trackpad.
            ScrollDelta::Lines(_) => return None,
        };
        self.feed_raw(event.touch_phase, x, y)
    }

    /// [`SwipeDetector::feed`] on raw values (GPUI's sign convention: with
    /// natural scrolling, fingers moving left give a negative `dx`).
    pub fn feed_raw(&mut self, phase: TouchPhase, dx: f32, dy: f32) -> Option<Swipe> {
        match phase {
            TouchPhase::Started => {
                *self = SwipeDetector {
                    in_stroke: true,
                    ..Default::default()
                };
                self.accumulate(dx, dy)
            }
            TouchPhase::Moved if self.in_stroke => self.accumulate(dx, dy),
            TouchPhase::Moved => None,
            TouchPhase::Ended => {
                self.in_stroke = false;
                None
            }
        }
    }

    fn accumulate(&mut self, dx: f32, dy: f32) -> Option<Swipe> {
        self.dx += dx;
        self.dy += dy;
        if self.fired || self.dx.abs() < THRESHOLD || self.dx.abs() < DOMINANCE * self.dy.abs() {
            return None;
        }
        self.fired = true;
        // Natural scrolling: content follows the fingers, so fingers moving
        // left scroll toward the right (a negative offset change in GPUI).
        Some(if self.dx < 0.0 {
            Swipe::Left
        } else {
            Swipe::Right
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;

    #[test]
    fn fires_once_on_the_crossing_move() {
        let mut d = SwipeDetector::default();
        assert_eq!(d.feed_raw(Started, 0.0, 0.0), None);
        assert_eq!(d.feed_raw(Moved, -30.0, 2.0), None);
        assert_eq!(d.feed_raw(Moved, -30.0, 2.0), None);
        assert_eq!(d.feed_raw(Moved, -30.0, 2.0), Some(Swipe::Left));
        assert_eq!(d.feed_raw(Moved, -30.0, 2.0), None);
        assert_eq!(d.feed_raw(Ended, 0.0, 0.0), None);
        // Momentum after the fingers lift.
        assert_eq!(d.feed_raw(Moved, -200.0, 0.0), None);
    }

    #[test]
    fn wheels_and_diagonals_never_fire() {
        let mut d = SwipeDetector::default();
        for _ in 0..10 {
            assert_eq!(d.feed_raw(Moved, 50.0, 0.0), None);
        }
        let mut d = SwipeDetector::default();
        d.feed_raw(Started, 0.0, 0.0);
        assert_eq!(d.feed_raw(Moved, 90.0, 60.0), None);
        assert_eq!(d.feed_raw(Moved, 10.0, 0.0), None);
    }

    #[test]
    fn directions() {
        let mut d = SwipeDetector::default();
        d.feed_raw(Started, 0.0, 0.0);
        assert_eq!(d.feed_raw(Moved, 85.0, 0.0), Some(Swipe::Right));
        d.feed_raw(Ended, 0.0, 0.0);
        d.feed_raw(Started, 0.0, 0.0);
        assert_eq!(d.feed_raw(Moved, -85.0, 0.0), Some(Swipe::Left));
    }
}
