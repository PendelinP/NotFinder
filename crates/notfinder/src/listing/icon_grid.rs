//! The geometry of Icon view (spec 12 "Icon view"): everything that depends
//! on the icon size. Rendering, the marquee, the keyboard and the tag picker
//! all take it from here. Pure.

use std::ops::Range;

use gpui::Point;

/// Side padding of each grid row.
pub const PADDING: f32 = 8.0;
pub const CELL_PADDING: f32 = 8.0;
/// Between the icon's area and the name.
pub const LABEL_GAP: f32 = 4.0;
pub const LABEL_HEIGHT: f32 = 16.0;
/// How much wider a cell is than its icon.
const CELL_EXTRA: f32 = 56.0;
/// Names keep this much room below small icons.
const CELL_MIN_WIDTH: f32 = 108.0;

/// The grid for one icon size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconGrid {
    pub icon: f32,
}

impl IconGrid {
    pub fn new(icon_size: u16) -> Self {
        IconGrid {
            icon: icon_size as f32,
        }
    }

    pub fn cell_width(&self) -> f32 {
        (self.icon + CELL_EXTRA).max(CELL_MIN_WIDTH)
    }

    pub fn cell_height(&self) -> f32 {
        CELL_PADDING + self.icon_area() + LABEL_GAP + LABEL_HEIGHT + CELL_PADDING
    }

    /// The height the icon is centred in.
    pub fn icon_area(&self) -> f32 {
        self.icon + 4.0
    }

    /// The room for the name.
    pub fn label_width(&self) -> f32 {
        self.cell_width() - 2.0 * CELL_PADDING
    }

    /// The diameter of the cloud badge: 16 px on a 52 px icon.
    pub fn badge(&self) -> f32 {
        (self.icon * 4.0 / 13.0).clamp(11.0, 24.0)
    }

    /// Cells per grid row for a list `width` px wide (treated as at least
    /// 240 px), at least one.
    pub fn columns_for(&self, width: f32) -> usize {
        let usable = width.max(240.0) - 2.0 * PADDING;
        ((usable / self.cell_width()).floor() as usize).max(1)
    }

    /// The top left corner of the cell at display index `ix`, in content
    /// coordinates.
    pub fn cell_origin(&self, ix: usize, columns: usize) -> (f32, f32) {
        let columns = columns.max(1);
        (
            PADDING + (ix % columns) as f32 * self.cell_width(),
            (ix / columns) as f32 * self.cell_height(),
        )
    }

    /// The display indices of the cells a content rectangle covers.
    pub fn cells_in_rect(
        &self,
        lo: Point<f32>,
        hi: Point<f32>,
        columns: usize,
        len: usize,
    ) -> Vec<usize> {
        let (width, height) = (self.cell_width(), self.cell_height());
        let grid_right = PADDING + columns as f32 * width;
        if hi.y < 0.0 || hi.x < PADDING || lo.x >= grid_right || len == 0 {
            return Vec::new();
        }
        let col = |x: f32| (((x - PADDING) / width).floor().max(0.0) as usize).min(columns - 1);
        let (c0, c1) = (col(lo.x), col(hi.x));
        let r0 = (lo.y.max(0.0) / height).floor() as usize;
        let r1 = (hi.y / height).floor() as usize;
        let last_row = (len - 1) / columns;
        (r0..=r1.min(last_row))
            .flat_map(|r| (c0..=c1).map(move |c| r * columns + c))
            .filter(|&ix| ix < len)
            .collect()
    }
}

/// Grid rows needed for `len` items.
pub fn rows_for(len: usize, columns: usize) -> usize {
    len.div_ceil(columns.max(1))
}

/// A grid on screen: how many columns fit, and what is scrolled into view.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub grid: IconGrid,
    pub columns: usize,
    pub len: usize,
    /// How far it is scrolled down.
    pub top: f32,
    /// The height of the view.
    pub height: f32,
}

impl Shown {
    /// The middle of the item's row, from the top of the view.
    fn middle(&self, ix: usize) -> f32 {
        let (_, y) = self.grid.cell_origin(ix, self.columns);
        y + self.grid.cell_height() / 2.0 - self.top
    }

    fn is_visible(&self, ix: usize) -> bool {
        ix < self.len && (0.0..=self.height).contains(&self.middle(ix))
    }

    /// The item that stays in its place while the icon size changes: the
    /// focused one if it is in view, else the first in view.
    fn anchor(&self, focused: Option<usize>) -> Anchor {
        let ix = focused
            .filter(|&ix| self.is_visible(ix))
            .unwrap_or_else(|| {
                let row = ((self.top / self.grid.cell_height()).round()).max(0.0) as usize;
                (row * self.columns).min(self.len.saturating_sub(1))
            });
        Anchor {
            ix,
            middle: self.middle(ix),
        }
    }

    /// How far to scroll so that `anchor` is where it was, and whole.
    fn top_for(&self, anchor: Anchor) -> f32 {
        let height = self.grid.cell_height();
        let room = (self.height - height).max(0.0);
        let cell_top = (anchor.middle - height / 2.0).clamp(0.0, room);
        let (_, y) = self.grid.cell_origin(anchor.ix, self.columns);
        let content = rows_for(self.len, self.columns) as f32 * height;
        (y - cell_top).clamp(0.0, (content - self.height).max(0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    ix: usize,
    middle: f32,
}

/// Keeps an item in its place while the icon size changes. The slider
/// changes it in many small steps: they all share one anchor, or the view
/// would wander off a little with each.
#[derive(Clone, Copy, Debug, Default)]
pub struct Zoom(Option<Step>);

#[derive(Clone, Copy, Debug)]
struct Step {
    anchor: Anchor,
    focused: Option<usize>,
    /// Where the last step scrolled to.
    top: f32,
}

impl Zoom {
    /// The icon size changed: how far to scroll `new` down. `old` is the
    /// grid as it was, scrolled to where it is now.
    pub fn step(&mut self, old: Shown, new: Shown, focused: Option<usize>) -> f32 {
        // Scrolled or selected something since: that starts a new zoom.
        let anchor = match self.0 {
            Some(s) if s.focused == focused && (s.top - old.top).abs() < 1.0 => s.anchor,
            _ => old.anchor(focused),
        };
        let top = new.top_for(anchor);
        self.0 = Some(Step {
            anchor,
            focused,
            top,
        });
        top
    }
}

/// The display indices in grid row `row`.
pub fn cells_of_row(row: usize, columns: usize, len: usize) -> Range<usize> {
    let start = row * columns;
    start..(start + columns).min(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: IconGrid = IconGrid { icon: 52.0 };
    const SIZES: [u16; 5] = [32, 52, 64, 96, 128];

    #[test]
    fn the_default_grid() {
        assert_eq!((DEFAULT.cell_width(), DEFAULT.cell_height()), (108.0, 92.0));
        assert_eq!(DEFAULT.label_width(), 92.0);
        assert_eq!(DEFAULT.badge(), 16.0);
    }

    #[test]
    fn grid_columns() {
        assert_eq!(DEFAULT.columns_for(0.0), 2);
        assert_eq!(DEFAULT.columns_for(240.0), 2);
        assert_eq!(DEFAULT.columns_for(1000.0), 9);
        assert_eq!(DEFAULT.columns_for(50.0), 2);
        assert_eq!(rows_for(10, 3), 4);
        assert_eq!(rows_for(0, 3), 0);
        assert_eq!(rows_for(9, 9), 1);
    }

    #[test]
    fn larger_icons_make_fewer_columns() {
        let columns = SIZES.map(|size| IconGrid::new(size).columns_for(960.0));
        assert_eq!(columns, [8, 8, 7, 6, 5]);
        // The narrowest pane still shows one.
        assert_eq!(IconGrid::new(128).columns_for(240.0), 1);
    }

    #[test]
    fn small_icons_leave_the_names_their_room() {
        let small = IconGrid::new(32);
        assert_eq!(small.label_width(), DEFAULT.label_width());
        // They save height only.
        assert_eq!(small.cell_height(), 72.0);
    }

    #[test]
    fn cells_under_a_rectangle() {
        // 3 columns, 7 items: rows [0 1 2] [3 4 5] [6], at every size.
        for grid in SIZES.map(IconGrid::new) {
            let cell = |c: usize, r: usize| {
                let (x, y) = grid.cell_origin(r * 3 + c, 3);
                Point::new(x + 5.0, y + 5.0)
            };
            let cells = |lo, hi, len| grid.cells_in_rect(lo, hi, 3, len);
            assert_eq!(cells(cell(0, 0), cell(0, 0), 7), vec![0]);
            assert_eq!(cells(cell(1, 0), cell(2, 1), 7), vec![1, 2, 4, 5]);
            assert_eq!(cells(cell(0, 2), cell(2, 5), 7), vec![6]);
            // Left of the grid, right of it, or an empty listing.
            assert!(cells(Point::new(0.0, 0.0), Point::new(4.0, 50.0), 7).is_empty());
            let right = PADDING + 3.0 * grid.cell_width() + 1.0;
            assert!(cells(Point::new(right, 5.0), Point::new(right + 9.0, 50.0), 7).is_empty());
            assert!(cells(cell(0, 0), cell(1, 1), 0).is_empty());
        }
    }

    #[test]
    fn rows_of_cells() {
        assert_eq!(cells_of_row(0, 3, 7), 0..3);
        assert_eq!(cells_of_row(2, 3, 7), 6..7);
    }

    /// 500 items in a view of 960 × 640 px.
    fn shown(size: u16, top: f32) -> Shown {
        let grid = IconGrid::new(size);
        Shown {
            grid,
            columns: grid.columns_for(960.0),
            len: 500,
            top,
            height: 640.0,
        }
    }

    #[test]
    fn the_top_stays_the_top() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.step(shown(52, 0.0), shown(128, 0.0), None), 0.0);
        // An item selected at the top doesn't scroll it away.
        let mut zoom = Zoom::default();
        assert_eq!(zoom.step(shown(52, 0.0), shown(128, 0.0), Some(3)), 0.0);
    }

    #[test]
    fn the_focused_item_stays_in_its_place() {
        let old = shown(52, 2000.0);
        let focused = 26 * old.columns + 3;
        for size in SIZES {
            let new = shown(size, 0.0);
            let top = Zoom::default().step(old, new, Some(focused));
            let moved = Shown { top, ..new }.middle(focused) - old.middle(focused);
            assert!(moved.abs() < 1.0, "moved by {moved} at {size}");
        }
    }

    #[test]
    fn an_item_at_the_edge_stays_whole() {
        let old = shown(52, 2000.0);
        // The last row that is at least half in view.
        let focused = 28 * old.columns;
        assert!(old.is_visible(focused));
        let new = shown(128, 0.0);
        let top = Zoom::default().step(old, new, Some(focused));
        let (_, y) = new.grid.cell_origin(focused, new.columns);
        assert!(y >= top && y + new.grid.cell_height() <= top + new.height);
    }

    #[test]
    fn a_focused_item_out_of_view_is_ignored() {
        let old = shown(52, 2000.0);
        let new = shown(64, 0.0);
        let top = Zoom::default().step(old, new, Some(0));
        assert_eq!(top, Zoom::default().step(old, new, None));
        assert!(top > 1000.0);
    }

    #[test]
    fn dragging_the_slider_there_and_back_ends_where_it_started() {
        for focused in [None, Some(215)] {
            let mut zoom = Zoom::default();
            // At the start of a row, as after a page down.
            let start = 22.0 * 92.0;
            let mut view = shown(52, start);
            let sizes = (13..=32).chain((8..32).rev()).chain(9..=13);
            for size in sizes.map(|quarter| quarter * 4) {
                let new = shown(size, 0.0);
                let top = zoom.step(view, new, focused);
                view = Shown { top, ..new };
            }
            assert!(
                (view.top - start).abs() < 1.0,
                "{} at {focused:?}",
                view.top
            );
        }
    }

    #[test]
    fn scrolling_or_selecting_starts_over() {
        let mut zoom = Zoom::default();
        let top = zoom.step(shown(52, 2000.0), shown(64, 0.0), None);
        // Scrolled away: what is in view now stays.
        let scrolled = shown(64, top + 900.0);
        let next = zoom.step(scrolled, shown(68, 0.0), None);
        assert_eq!(next, Zoom::default().step(scrolled, shown(68, 0.0), None));
    }

    #[test]
    fn a_short_listing_never_scrolls() {
        let few = |size| Shown {
            len: 4,
            ..shown(size, 0.0)
        };
        assert_eq!(Zoom::default().step(few(52), few(128), Some(3)), 0.0);
        let none = |size| Shown {
            len: 0,
            ..shown(size, 0.0)
        };
        assert_eq!(Zoom::default().step(none(52), none(128), None), 0.0);
    }
}
