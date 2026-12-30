//! Empty rows after a listing's last row, so the last rows can scroll clear
//! of the toast column in the bottom-right corner (spec 14 "Toasts").
//!
//! They are extra rows of the `uniform_list` rather than bottom padding:
//! padding would shrink the area the list draws rows into, leaving a blank
//! strip at the bottom even when the list isn't scrolled to its end.

use std::ops::Range;

use gpui::{div, prelude::*, AnyElement, App, Pixels, Window};

/// The listing's row count with the spacer rows the toast column needs.
pub fn row_count(real: usize, row_height: Pixels, window: &Window, cx: &App) -> usize {
    real + crate::toasts::spacer_rows(row_height, window, cx)
}

/// Rows `range` of a list whose first `real` rows come from `render` and
/// whose remaining rows are empty spacers `row_height` tall.
pub fn rows(
    range: Range<usize>,
    real: usize,
    row_height: Pixels,
    render: impl FnOnce(Range<usize>) -> Vec<AnyElement>,
) -> Vec<AnyElement> {
    let (real_range, spacers) = split(range, real);
    let mut rows = if real_range.is_empty() {
        Vec::new()
    } else {
        render(real_range)
    };
    rows.extend((0..spacers).map(|_| div().h(row_height).into_any_element()));
    rows
}

/// The part of `range` that holds real rows, and how many spacers follow.
fn split(range: Range<usize>, real: usize) -> (Range<usize>, usize) {
    let real_range = range.start.min(real)..range.end.min(real);
    let spacers = range.end.saturating_sub(range.start.max(real));
    (real_range, spacers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_of_real_rows_has_no_spacers() {
        assert_eq!(split(3..8, 10), (3..8, 0));
    }

    #[test]
    fn a_range_over_the_end_adds_spacers() {
        assert_eq!(split(7..13, 10), (7..10, 3));
    }

    #[test]
    fn a_range_of_only_spacers_renders_no_real_rows() {
        assert_eq!(split(11..13, 10), (10..10, 2));
    }
}
