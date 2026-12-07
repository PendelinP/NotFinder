//! View modes (spec 12 "View modes"). Each mode renders the listing from
//! its own file. To implement a mode, add `<mode>_view.rs` with a
//! `render(listing, window, cx) -> AnyElement` and switch its arm below.

use gpui::{AnyElement, Context, Window};
use serde::{Deserialize, Serialize};

use super::Listing;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    List,
    Icons,
    Columns,
    Gallery,
}

impl ViewMode {
    pub const ALL: [ViewMode; 4] = [
        ViewMode::List,
        ViewMode::Icons,
        ViewMode::Columns,
        ViewMode::Gallery,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::List => "List",
            ViewMode::Icons => "Icons",
            ViewMode::Columns => "Columns",
            ViewMode::Gallery => "Gallery",
        }
    }

    /// A small glyph for the toolbar.
    pub fn glyph(self) -> &'static str {
        match self {
            ViewMode::List => "☰",
            ViewMode::Icons => "▦",
            ViewMode::Columns => "▥",
            ViewMode::Gallery => "▭",
        }
    }
}

pub(super) fn render(
    listing: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    match listing.view_mode {
        ViewMode::List => super::list_view::render(listing, window, cx),
        ViewMode::Icons => super::icon_view::render(listing, window, cx),
        ViewMode::Columns => super::column_view::render(listing, window, cx),
        // Not built yet: falls back to the List view.
        ViewMode::Gallery => super::list_view::render(listing, window, cx),
    }
}
