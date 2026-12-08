//! The frame rate meter (docs/specs/34-settings.md §4.8, General ›
//! Developer): "N fps" on a dark pill in the top right of the explorer
//! window, 8 px below the title strip and 12 px from the right; green at
//! 55 or more, yellow at 30 or more, red below. N counts the frames drawn
//! in the last second. While it is on, the window redraws continuously.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnyElement, App, Window};

const WINDOW: Duration = Duration::from_secs(1);

/// Frame times of the last second.
#[derive(Default)]
pub struct FpsMeter {
    frames: VecDeque<Instant>,
}

impl FpsMeter {
    /// Note a frame drawn at `now`; returns the frames of the last second.
    pub fn tick(&mut self, now: Instant) -> usize {
        self.frames.push_back(now);
        while self
            .frames
            .front()
            .is_some_and(|&t| now.duration_since(t) >= WINDOW)
        {
            self.frames.pop_front();
        }
        self.frames.len()
    }

    fn reset(&mut self) {
        self.frames.clear();
    }
}

/// How healthy a frame rate is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Good,
    Fair,
    Poor,
}

pub fn health(fps: usize) -> Health {
    match fps {
        55.. => Health::Good,
        30.. => Health::Fair,
        _ => Health::Poor,
    }
}

/// The pill, when the meter is on (it then asks for the next frame).
pub fn render(meter: &mut FpsMeter, window: &mut Window, cx: &App) -> Option<AnyElement> {
    if !crate::prefs::prefs(cx).developer.fps_meter {
        meter.reset();
        return None;
    }
    let fps = meter.tick(Instant::now());
    window.request_animation_frame();
    let color = match health(fps) {
        Health::Good => gpui::rgb(0x34c759),
        Health::Fair => gpui::rgb(0xffcc00),
        Health::Poor => gpui::rgb(0xff453a),
    };
    Some(
        div()
            .absolute()
            .top(crate::title_strip::HEIGHT + px(8.))
            .right(px(12.))
            .px(px(8.))
            .py(px(2.))
            .rounded(px(10.))
            .bg(gpui::rgba(0x000000c0))
            .text_size(px(11.))
            .text_color(color)
            .child(format!("{fps} fps"))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_last_second() {
        let mut meter = FpsMeter::default();
        let start = Instant::now();
        for i in 0..60 {
            meter.tick(start + Duration::from_millis(i * 10));
        }
        assert_eq!(meter.tick(start + Duration::from_millis(600)), 61);
        // 1.5 s later only the frames of the last second count.
        assert_eq!(meter.tick(start + Duration::from_millis(1_550)), 6);
    }

    #[test]
    fn health_levels() {
        assert_eq!(health(60), Health::Good);
        assert_eq!(health(55), Health::Good);
        assert_eq!(health(54), Health::Fair);
        assert_eq!(health(30), Health::Fair);
        assert_eq!(health(29), Health::Poor);
    }
}
