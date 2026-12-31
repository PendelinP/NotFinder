//! Where the tag picker opens. Pure.

use gpui::{Bounds, Pixels, Size};

/// Keep this far from the window's edges.
const MARGIN: f32 = 8.0;
/// Between the cell and the panel.
const GAP: f32 = 3.0;
/// The list is never taller, and scrolls.
const MAX_LIST: f32 = 316.0;
/// Room for a new tag and its colours, whatever the window's height.
const MIN_LIST: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub list_height: f32,
    /// Above the cell.
    pub above: bool,
}

impl Place {
    /// Out of the way of a cell that was at `before` and is at `now`: one at
    /// the bottom of the window grows upwards when a tag needs another line.
    /// The panel above it gets shorter from below. Its field and the rows of
    /// its list stay where they are, so the next click hits what it aims at.
    pub fn clear_of(self, before: Bounds<Pixels>, now: Bounds<Pixels>) -> Place {
        let up = f32::from(before.top() - now.top());
        if !self.above || up <= 0.0 {
            return self;
        }
        let shortest = self.list_height.min(MIN_LIST);
        Place {
            list_height: (self.list_height - up).max(shortest),
            ..self
        }
    }
}

/// Below `cell`, or above it when the panel fits only there or better.
/// `size` is the panel's width, and its height without the list.
///
/// The side is chosen for the list as it was at first (`list_at_open`), so
/// the panel doesn't jump while the list gets shorter (`list`). Below the
/// cell the panel gets shorter too; above it stays as tall, so that its
/// field stays where it is.
pub fn place(
    cell: Bounds<Pixels>,
    size: (f32, f32),
    list_at_open: f32,
    list: f32,
    window: Size<Pixels>,
) -> Place {
    let (width, chrome) = size;
    let (window_width, window_height) = (f32::from(window.width), f32::from(window.height));
    let below = window_height - MARGIN - f32::from(cell.bottom()) - GAP - chrome;
    let above = f32::from(cell.top()) - GAP - MARGIN - chrome;
    let at_open = list_at_open.clamp(MIN_LIST, MAX_LIST);
    let x = f32::from(cell.left())
        .min(window_width - width - MARGIN)
        .max(MARGIN);
    if at_open <= below || above <= below {
        Place {
            x,
            y: f32::from(cell.bottom()) + GAP,
            list_height: list.min(MAX_LIST).min(below.max(MIN_LIST)),
            above: false,
        }
    } else {
        let list_height = at_open.min(above.max(MIN_LIST));
        Place {
            x,
            y: (f32::from(cell.top()) - GAP - chrome - list_height).max(MARGIN),
            list_height,
            above: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn at(x: f32, y: f32, at_open: f32, list: f32) -> Place {
        let cell = Bounds::new(point(px(x), px(y)), size(px(140.), px(24.)));
        let window = size(px(900.), px(600.));
        place(cell, (256.0, 80.0), at_open, list, window)
    }

    fn placed(x: f32, y: f32, list_height: f32, above: bool) -> Place {
        Place {
            x,
            y,
            list_height,
            above,
        }
    }

    #[test]
    fn below_the_cell_and_as_tall_as_its_list() {
        assert_eq!(at(400., 100., 200., 200.), placed(400., 127., 200., false));
        assert_eq!(at(400., 100., 200., 25.), placed(400., 127., 25., false));
        assert_eq!(
            at(400., 100., 900., 900.),
            placed(400., 127., MAX_LIST, false)
        );
    }

    #[test]
    fn above_the_cell_when_there_is_no_room_below() {
        // The field stays where it is while the list gets shorter.
        assert_eq!(at(400., 500., 200., 200.), placed(400., 217., 200., true));
        assert_eq!(at(400., 500., 200., 25.), placed(400., 217., 200., true));
    }

    #[test]
    fn the_larger_side_when_it_fits_on_neither() {
        // Room for a list of 205 px below, 189 above.
        assert_eq!(at(400., 280., 300., 300.), placed(400., 307., 205., false));
        // 185 below, 209 above.
        assert_eq!(at(400., 300., 300., 300.), placed(400., 8., 209., true));
    }

    #[test]
    fn makes_room_for_a_cell_that_grows_upwards() {
        let cell =
            |y: f32, height: f32| Bounds::new(point(px(400.), px(y)), size(px(140.), px(height)));
        let one_line = cell(500., 20.);
        let above = at(400., 500., 200., 200.);
        // Another line of tags: the top of the panel stays.
        let moved = above.clear_of(one_line, cell(480., 40.));
        assert_eq!(moved, placed(400., 217., 180., true));
        // A tag less, and nothing changed.
        assert_eq!(above.clear_of(one_line, cell(520., 0.)), above);
        assert_eq!(above.clear_of(one_line, one_line), above);
        // There is always some of the list left.
        let far = above.clear_of(one_line, cell(100., 420.));
        assert_eq!(far, placed(400., 217., MIN_LIST, true));
        // Below the cell, the panel stays.
        let below = at(400., 100., 200., 200.);
        assert_eq!(below.clear_of(cell(100., 24.), cell(80., 44.)), below);
    }

    #[test]
    fn inside_the_window() {
        assert_eq!(at(800., 100., 200., 200.).x, 636.);
        assert_eq!(at(-20., 100., 200., 200.).x, 8.);
    }
}
