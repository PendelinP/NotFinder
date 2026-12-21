//! Column view widths (spec 40 F35): every column starts 230 px wide.
//! Dragging a column's right edge sets that column's width, ⌥-dragging sets
//! every column's; double-clicking the edge fits the column to its longest
//! name. A width belongs to the column's position, so clicking through
//! folders doesn't make columns jump. With "Resize columns to fit
//! filenames" on, each column is fitted to its folder instead, and a width
//! set by hand lasts until the column shows another folder.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A column's width until one is set.
pub const DEFAULT_WIDTH: f32 = 230.0;
/// Bounds for dragging an edge.
pub const MIN_WIDTH: f32 = 120.0;
pub const MAX_WIDTH: f32 = 900.0;
/// Bounds for fitting a column to its names, so one very long name doesn't
/// take the whole pane.
pub const FIT_MIN: f32 = 140.0;
pub const FIT_MAX: f32 = 460.0;
/// A row's padding (8 px each side), its 16 px icon and the 8 px gap.
pub const ROW_CHROME: f32 = 40.0;
/// A folder row's "›" and the gap before it.
pub const CHEVRON: f32 = 18.0;
/// Room left over in a fitted column, so its longest name isn't cut by a
/// rounding error.
const FIT_SLACK: f32 = 4.0;

/// The room for a name in a row of a column `width` px wide.
pub fn name_room(width: f32, folder: bool) -> f32 {
    width - ROW_CHROME - if folder { CHEVRON } else { 0.0 }
}

/// The width that shows a name of `widest` px (chevron included) in full,
/// within the fitting bounds.
pub fn fitted(widest: f32) -> f32 {
    (widest + ROW_CHROME + FIT_SLACK)
        .ceil()
        .clamp(FIT_MIN, FIT_MAX)
}

/// A width set by dragging or double-clicking an edge, and the folder the
/// column showed then.
#[derive(Clone, Debug, PartialEq)]
struct SetWidth {
    width: f32,
    folder: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnViewWidths {
    /// The width of columns without one of their own: 230 px, or the last
    /// ⌥-drag.
    default: f32,
    /// Widths set by hand, by position (0 = the first column).
    set: Vec<Option<SetWidth>>,
    /// Whether fitting was on at the last check (None before the first).
    fitting: Option<bool>,
}

impl Default for ColumnViewWidths {
    fn default() -> Self {
        ColumnViewWidths::new(DEFAULT_WIDTH)
    }
}

impl ColumnViewWidths {
    pub fn new(default: f32) -> Self {
        ColumnViewWidths {
            default: default.clamp(MIN_WIDTH, MAX_WIDTH),
            set: Vec::new(),
            fitting: None,
        }
    }

    pub fn default_width(&self) -> f32 {
        self.default
    }

    /// Start over when "Resize columns to fit filenames" was switched, so
    /// the new mode shows at once.
    pub fn sync(&mut self, fitting: bool) {
        if self.fitting.is_some_and(|was| was != fitting) {
            self.set.clear();
        }
        self.fitting = Some(fitting);
    }

    /// The width of the column at `col`, which lists `folder`: the width
    /// set for it, else with `fitting` the one `fit` measures, else the
    /// default. With fitting on, a set width counts only while the column
    /// still shows the folder it was set for.
    pub fn width(
        &self,
        col: usize,
        folder: Option<&Path>,
        fitting: bool,
        fit: impl FnOnce() -> f32,
    ) -> f32 {
        match self.set.get(col).and_then(Option::as_ref) {
            Some(set) if !fitting || set.folder.as_deref() == folder => set.width,
            _ if fitting => fit(),
            _ => self.default,
        }
    }

    /// Set the width of the column at `col`, which lists `folder`.
    pub fn set(&mut self, col: usize, width: f32, folder: Option<PathBuf>) {
        if self.set.len() <= col {
            self.set.resize(col + 1, None);
        }
        self.set[col] = Some(SetWidth {
            width: width.clamp(MIN_WIDTH, MAX_WIDTH),
            folder,
        });
    }

    /// ⌥-drag: every column `width` px wide. Without fitting that is the
    /// new default, for the columns opened later too; with fitting, the
    /// columns on screen (listing `folders`) keep it for their folders.
    pub fn set_all(&mut self, width: f32, folders: Vec<Option<PathBuf>>, fitting: bool) {
        let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        if fitting {
            self.set = folders
                .into_iter()
                .map(|folder| Some(SetWidth { width, folder }))
                .collect();
        } else {
            self.default = width;
            self.set.clear();
        }
    }
}

/// A fitted width and the listing it was measured for.
pub struct FitCache {
    order: Arc<Vec<u32>>,
    text_size: f32,
    width: f32,
}

impl FitCache {
    pub fn new(order: Arc<Vec<u32>>, text_size: f32, width: f32) -> Self {
        FitCache {
            order,
            text_size,
            width,
        }
    }

    /// The width, if it was measured for `order` at `text_size`.
    pub fn get(cache: &Option<FitCache>, order: &Arc<Vec<u32>>, text_size: f32) -> Option<f32> {
        cache
            .as_ref()
            .filter(|c| Arc::ptr_eq(&c.order, order) && c.text_size == text_size)
            .map(|c| c.width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Option<PathBuf> {
        Some(PathBuf::from(format!("/Users/me/{name}")))
    }

    fn width(w: &ColumnViewWidths, col: usize, name: &str, fitting: bool) -> f32 {
        w.width(col, folder(name).as_deref(), fitting, || 333.0)
    }

    #[test]
    fn columns_start_at_the_default() {
        let w = ColumnViewWidths::default();
        assert_eq!(width(&w, 0, "a", false), 230.0);
        assert_eq!(width(&w, 5, "b", false), 230.0);
    }

    #[test]
    fn a_width_belongs_to_its_position() {
        let mut w = ColumnViewWidths::default();
        w.set(1, 300.0, folder("Projects"));
        assert_eq!(width(&w, 1, "Projects", false), 300.0);
        // Another folder in the same column keeps the width.
        assert_eq!(width(&w, 1, "Invoices", false), 300.0);
        assert_eq!(width(&w, 0, "Projects", false), 230.0);
        assert_eq!(width(&w, 2, "Projects", false), 230.0);
    }

    #[test]
    fn dragging_stays_within_bounds() {
        let mut w = ColumnViewWidths::default();
        w.set(0, 20.0, None);
        assert_eq!(w.width(0, None, false, || 0.0), MIN_WIDTH);
        w.set(0, 5000.0, None);
        assert_eq!(w.width(0, None, false, || 0.0), MAX_WIDTH);
    }

    #[test]
    fn option_drag_sets_the_default_for_every_column() {
        let mut w = ColumnViewWidths::default();
        w.set(1, 300.0, folder("Projects"));
        w.set_all(260.0, vec![folder("a"), folder("Projects")], false);
        assert_eq!(width(&w, 0, "a", false), 260.0);
        assert_eq!(width(&w, 1, "Projects", false), 260.0);
        // Columns opened later too.
        assert_eq!(width(&w, 4, "c", false), 260.0);
        assert_eq!(w.default_width(), 260.0);
    }

    #[test]
    fn fitting_measures_each_column() {
        let w = ColumnViewWidths::default();
        assert_eq!(width(&w, 0, "a", true), 333.0);
        assert_eq!(width(&w, 3, "b", true), 333.0);
    }

    #[test]
    fn with_fitting_a_set_width_lasts_until_the_folder_changes() {
        let mut w = ColumnViewWidths::default();
        w.sync(true);
        w.set(1, 300.0, folder("Projects"));
        assert_eq!(width(&w, 1, "Projects", true), 300.0);
        assert_eq!(width(&w, 1, "Invoices", true), 333.0);
    }

    #[test]
    fn with_fitting_option_drag_sets_the_columns_on_screen() {
        let mut w = ColumnViewWidths::default();
        w.set_all(250.0, vec![folder("a"), folder("b")], true);
        assert_eq!(width(&w, 0, "a", true), 250.0);
        assert_eq!(width(&w, 1, "b", true), 250.0);
        assert_eq!(width(&w, 2, "c", true), 333.0);
        assert_eq!(w.default_width(), 230.0);
    }

    #[test]
    fn switching_fitting_starts_over() {
        let mut w = ColumnViewWidths::default();
        w.sync(false);
        w.set(0, 300.0, folder("a"));
        w.sync(false);
        assert_eq!(width(&w, 0, "a", false), 300.0);
        w.sync(true);
        assert_eq!(width(&w, 0, "a", true), 333.0);
        w.sync(false);
        assert_eq!(width(&w, 0, "a", false), 230.0);
    }

    #[test]
    fn the_first_sync_keeps_widths() {
        let mut w = ColumnViewWidths::default();
        w.set(0, 300.0, folder("a"));
        w.sync(true);
        assert_eq!(width(&w, 0, "a", true), 300.0);
    }

    #[test]
    fn fitted_widths_show_the_name_within_bounds() {
        // 200 px of name: padding, icon, gap and slack on top.
        assert_eq!(fitted(200.0), 244.0);
        assert_eq!(name_room(fitted(200.0), false), 204.0);
        assert_eq!(fitted(10.0), FIT_MIN);
        assert_eq!(fitted(2000.0), FIT_MAX);
        assert_eq!(fitted(200.4), 245.0);
    }

    #[test]
    fn folders_leave_room_for_the_chevron() {
        assert_eq!(name_room(230.0, false), 190.0);
        assert_eq!(name_room(230.0, true), 172.0);
    }

    #[test]
    fn the_fit_cache_matches_its_listing() {
        let order = Arc::new(vec![0, 1, 2]);
        let cache = Some(FitCache::new(order.clone(), 13.0, 280.0));
        assert_eq!(FitCache::get(&cache, &order, 13.0), Some(280.0));
        assert_eq!(FitCache::get(&cache, &order, 14.0), None);
        assert_eq!(FitCache::get(&cache, &Arc::new(vec![0, 1, 2]), 13.0), None);
        assert_eq!(FitCache::get(&None, &order, 13.0), None);
    }
}
