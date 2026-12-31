//! Split canvas state and rules (spec 11 "Creating a split", "Divider
//! resize", "Closing a side"): at most two panes, a 6 px divider whose
//! ratio stays within 0.2–0.8, 220 ms ease-out animations, and the drag
//! payloads for tabs and the divider.
//!
//! The workspace owns a [`SplitState`]; `workspace/layout.rs` draws the
//! canvas from it and `workspace/panes.rs` moves tabs and panes.

use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, Context, EntityId, IntoElement, Pixels, Render, SharedString, Window,
};

use crate::theme::ActiveTheme;

/// Width of the divider between two panes.
pub const DIVIDER_WIDTH: Pixels = px(6.);
/// Height of the line above the active pane.
pub const ACTIVE_LINE: Pixels = px(2.);
/// The left pane's share of the canvas is kept within these bounds.
pub const MIN_RATIO: f32 = 0.2;
pub const MAX_RATIO: f32 = 0.8;
pub const DEFAULT_RATIO: f32 = 0.5;
/// Share of the canvas (from the right) that accepts a tab to split.
pub const SPLIT_ZONE: f32 = 0.32;
/// Opening and closing animations.
pub const ANIMATION: Duration = Duration::from_millis(220);
/// The canvas holds at most this many panes.
pub const MAX_PANES: usize = 2;

/// What is animating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitAnimation {
    /// A right pane appeared: the left pane shrinks from the full canvas to
    /// the ratio.
    Opening { started: Instant },
    /// A pane closed: the survivor grows from `from_share` to the full
    /// canvas, growing leftward when `anchored_right`.
    Closing {
        started: Instant,
        from_share: f32,
        anchored_right: bool,
    },
}

impl SplitAnimation {
    fn started(&self) -> Instant {
        match self {
            SplitAnimation::Opening { started } | SplitAnimation::Closing { started, .. } => {
                *started
            }
        }
    }

    /// Progress from 0 to 1.
    pub fn progress(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.started());
        (elapsed.as_secs_f32() / ANIMATION.as_secs_f32()).clamp(0.0, 1.0)
    }
}

/// The canvas layout state the workspace keeps.
#[derive(Debug)]
pub struct SplitState {
    /// The left pane's share of the canvas (0.2–0.8).
    pub ratio: f32,
    pub animation: Option<SplitAnimation>,
    /// Pointer offset inside the divider while it is dragged.
    pub divider_grab: Option<Pixels>,
    /// A tab is being dragged (shows the split zone).
    pub tab_drag: bool,
}

impl Default for SplitState {
    fn default() -> Self {
        SplitState {
            ratio: DEFAULT_RATIO,
            animation: None,
            divider_grab: None,
            tab_drag: false,
        }
    }
}

impl SplitState {
    /// The left pane's share of the canvas now, with an opening animation
    /// applied. Also clears a finished animation.
    pub fn left_share(&mut self, now: Instant) -> f32 {
        match self.animation {
            Some(anim @ SplitAnimation::Opening { .. }) => {
                let t = anim.progress(now);
                if t >= 1.0 {
                    self.animation = None;
                }
                lerp(1.0, self.ratio, ease_out(t))
            }
            _ => self.ratio,
        }
    }

    /// The single remaining pane's share while a closing animation runs:
    /// `Some((share, anchored_right))`, or `None` when nothing animates.
    pub fn survivor_share(&mut self, now: Instant) -> Option<(f32, bool)> {
        match self.animation {
            Some(
                anim @ SplitAnimation::Closing {
                    from_share,
                    anchored_right,
                    ..
                },
            ) => {
                let t = anim.progress(now);
                if t >= 1.0 {
                    self.animation = None;
                    return None;
                }
                Some((lerp(from_share, 1.0, ease_out(t)), anchored_right))
            }
            _ => None,
        }
    }

    pub fn is_animating(&self) -> bool {
        self.animation.is_some()
    }
}

/// Cubic ease-out.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// Keep a ratio within 0.2–0.8 (NaN gives the default).
pub fn clamp_ratio(ratio: f32) -> f32 {
    if ratio.is_nan() {
        DEFAULT_RATIO
    } else {
        ratio.clamp(MIN_RATIO, MAX_RATIO)
    }
}

/// The ratio for a divider whose left edge is at `divider_left`, in a canvas
/// starting at `canvas_left` and `canvas_width` wide.
pub fn ratio_for_divider(divider_left: f32, canvas_left: f32, canvas_width: f32) -> f32 {
    if canvas_width <= 0.0 {
        return DEFAULT_RATIO;
    }
    clamp_ratio((divider_left - canvas_left) / canvas_width)
}

/// A tab being dragged: where it comes from and what the floating chip shows.
#[derive(Clone, Debug)]
pub struct TabDrag {
    pub pane: EntityId,
    pub index: usize,
    pub title: SharedString,
}

/// The floating chip that follows the pointer while a tab is dragged.
pub struct TabDragChip {
    pub title: SharedString,
}

impl Render for TabDragChip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .h(px(24.))
            .max_w(px(180.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(div().truncate().child(self.title.clone()))
    }
}

/// The divider being dragged (payload of the divider's drag).
#[derive(Clone, Copy, Debug)]
pub struct DividerDrag;

/// Divider drags draw nothing under the pointer.
pub struct NoDragView;

impl Render for NoDragView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_is_clamped() {
        assert_eq!(clamp_ratio(0.1), MIN_RATIO);
        assert_eq!(clamp_ratio(0.95), MAX_RATIO);
        assert_eq!(clamp_ratio(0.4), 0.4);
        assert_eq!(clamp_ratio(f32::NAN), DEFAULT_RATIO);
        assert_eq!(ratio_for_divider(600.0, 200.0, 800.0), 0.5);
        assert_eq!(ratio_for_divider(210.0, 200.0, 800.0), MIN_RATIO);
        assert_eq!(ratio_for_divider(990.0, 200.0, 800.0), MAX_RATIO);
        assert_eq!(ratio_for_divider(10.0, 0.0, 0.0), DEFAULT_RATIO);
    }

    #[test]
    fn ease_out_ends_at_one() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.5, "ease-out is ahead of linear");
        assert_eq!(ease_out(2.0), 1.0);
    }

    #[test]
    fn opening_shrinks_the_left_pane() {
        let start = Instant::now();
        let mut state = SplitState {
            animation: Some(SplitAnimation::Opening { started: start }),
            ..Default::default()
        };
        assert_eq!(state.left_share(start), 1.0);
        let mid = state.left_share(start + ANIMATION / 2);
        assert!(mid > 0.5 && mid < 1.0);
        assert_eq!(state.left_share(start + ANIMATION), 0.5);
        assert!(!state.is_animating());
    }

    #[test]
    fn closing_grows_the_survivor() {
        let start = Instant::now();
        let mut state = SplitState {
            animation: Some(SplitAnimation::Closing {
                started: start,
                from_share: 0.3,
                anchored_right: true,
            }),
            ..Default::default()
        };
        assert_eq!(state.survivor_share(start), Some((0.3, true)));
        let (mid, _) = state.survivor_share(start + ANIMATION / 2).unwrap();
        assert!(mid > 0.3 && mid < 1.0);
        assert_eq!(state.survivor_share(start + ANIMATION), None);
        assert!(!state.is_animating());
    }
}
