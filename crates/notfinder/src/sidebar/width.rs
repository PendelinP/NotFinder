//! The resizable sidebar's width rules (spec 40 F02): 160–480 px, never
//! more than 40 % of the window (a cap that itself never drops below
//! 160 px). The stored width is what the user chose; the displayed width
//! shrinks with a narrow window and comes back when it grows.

use crate::prefs::SidebarPrefs;

/// The share of the window the expanded sidebar may take.
pub const MAX_SHARE: f32 = 0.4;

/// The widest the sidebar may be in a window this wide.
pub fn cap(window_width: f32) -> f32 {
    (window_width * MAX_SHARE).clamp(SidebarPrefs::MIN_WIDTH, SidebarPrefs::MAX_WIDTH)
}

/// The width to draw for a stored width.
pub fn displayed(stored: f32, window_width: f32) -> f32 {
    SidebarPrefs::sanitize_width(stored).min(cap(window_width))
}

/// The width a drag to `x` (pointer distance from the sidebar's left edge)
/// asks for, within the limits.
pub fn from_drag(x: f32, window_width: f32) -> f32 {
    if !x.is_finite() {
        return SidebarPrefs::DEFAULT_WIDTH.min(cap(window_width));
    }
    x.clamp(SidebarPrefs::MIN_WIDTH, cap(window_width))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayed_width_follows_the_window() {
        assert_eq!(displayed(400.0, 800.0), 320.0);
        assert_eq!(displayed(400.0, 1200.0), 400.0);
        // The cap never drops below the minimum.
        assert_eq!(displayed(400.0, 300.0), 160.0);
        assert_eq!(displayed(220.0, 1200.0), 220.0);
        assert_eq!(displayed(f32::NAN, 1200.0), 220.0);
        assert_eq!(displayed(9999.0, 4000.0), 480.0);
    }

    #[test]
    fn drags_stop_at_the_limits() {
        assert_eq!(from_drag(50.0, 1200.0), 160.0);
        assert_eq!(from_drag(300.0, 1200.0), 300.0);
        assert_eq!(from_drag(700.0, 1200.0), 480.0);
        assert_eq!(from_drag(700.0, 800.0), 320.0);
        assert_eq!(from_drag(f32::NAN, 1200.0), 220.0);
    }
}
