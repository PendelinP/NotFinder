//! View modes (spec 12 "View modes"). Each mode renders the listing from
//! its own file. To implement a mode, add `<mode>_view.rs` with a
//! `render(listing, window, cx) -> AnyElement` and switch its arm below.

use gpui::{AnyElement, Context, Window};
use nf_i18n::tr;
use serde::{Deserialize, Serialize};

use super::Listing;
use crate::ui::glyphs::Glyph;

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
    /// In Finder's order, which is also the order of ⌘1–⌘4.
    pub const ALL: [ViewMode; 4] = [
        ViewMode::Icons,
        ViewMode::List,
        ViewMode::Columns,
        ViewMode::Gallery,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::List => tr("List"),
            ViewMode::Icons => tr("Icons"),
            ViewMode::Columns => tr("Columns"),
            ViewMode::Gallery => tr("Gallery"),
        }
    }

    /// The toolbar icon.
    pub fn icon(self) -> Glyph {
        match self {
            ViewMode::List => Glyph::ViewList,
            ViewMode::Icons => Glyph::ViewIcons,
            ViewMode::Columns => Glyph::ViewColumns,
            ViewMode::Gallery => Glyph::ViewGallery,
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
        ViewMode::Gallery => super::gallery_view::render(listing, window, cx),
        ViewMode::Icons => super::icon_view::render(listing, window, cx),
        ViewMode::Columns => super::column_view::render(listing, window, cx),
    }
}
