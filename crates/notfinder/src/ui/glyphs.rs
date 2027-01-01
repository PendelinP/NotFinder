//! Monochrome UI icons: small SVGs in `crates/notfinder/icons/`, built
//! into the binary and drawn in a text colour, so the toolbar reads as one
//! set whatever fonts are installed (a glyph such as 🗑 would come from
//! the colour emoji font).
//!
//! [`Assets`] serves them to GPUI (`Application::with_assets`); draw one
//! with [`glyph`]. To add an icon: a 16 × 16 stroke SVG in `icons/`, a
//! [`Glyph`] variant and its two match arms.

use std::borrow::Cow;

use gpui::{prelude::*, px, svg, AssetSource, Hsla, SharedString, Svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    NewFolder,
    Share,
    Trash,
    Search,
    ViewList,
    ViewIcons,
    ViewColumns,
    ViewGallery,
    Sort,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ArrowUp,
    /// The button that copies to the other side (spec 44).
    ArrowRight,
    /// Recents in the sidebar (spec 40 F27).
    Clock,
    /// Disk Usage in the sidebar (spec 40 F28): a treemap.
    DiskUsage,
    /// Find Duplicates in the palette (spec 40 F29): two documents.
    Duplicates,
    /// The date fields of Find Files (spec 40 F32).
    Calendar,
    /// Find Computers… in the sidebar's Network section (spec 40 F34).
    Network,
    /// The triangle of a closed folder or section in the sidebar, which
    /// turns as it opens (spec 13). Filled, unlike the others.
    Disclosure,
    /// The Drop Stack in the collapsed sidebar (spec 43): stacked sheets.
    Stack,
    /// Compare Folders (spec 44): two panes, one with a minus, one with a
    /// plus.
    Compare,
    /// Swap Sides (spec 44).
    Swap,
    /// The results of a comparison (spec 44), bolder than the other icons.
    MarkSame,
    MarkDiffers,
    MarkMissing,
    MarkExtra,
    MarkUnknown,
    MarkUnchecked,
    /// ✕ at the end of a bar (spec 44).
    Close,
}

macro_rules! icon {
    ($file:literal) => {
        (
            concat!("icons/", $file),
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/", $file)),
        )
    };
}

impl Glyph {
    pub const ALL: [Glyph; 30] = [
        Glyph::NewFolder,
        Glyph::Share,
        Glyph::Trash,
        Glyph::Search,
        Glyph::ViewList,
        Glyph::ViewIcons,
        Glyph::ViewColumns,
        Glyph::ViewGallery,
        Glyph::Sort,
        Glyph::ChevronDown,
        Glyph::ChevronLeft,
        Glyph::ChevronRight,
        Glyph::ArrowUp,
        Glyph::ArrowRight,
        Glyph::Clock,
        Glyph::DiskUsage,
        Glyph::Duplicates,
        Glyph::Calendar,
        Glyph::Network,
        Glyph::Disclosure,
        Glyph::Stack,
        Glyph::Compare,
        Glyph::Swap,
        Glyph::MarkSame,
        Glyph::MarkDiffers,
        Glyph::MarkMissing,
        Glyph::MarkExtra,
        Glyph::MarkUnknown,
        Glyph::MarkUnchecked,
        Glyph::Close,
    ];

    /// The asset path and the SVG source.
    fn source(self) -> (&'static str, &'static [u8]) {
        match self {
            Glyph::NewFolder => icon!("new-folder.svg"),
            Glyph::Share => icon!("share.svg"),
            Glyph::Trash => icon!("trash.svg"),
            Glyph::Search => icon!("search.svg"),
            Glyph::ViewList => icon!("view-list.svg"),
            Glyph::ViewIcons => icon!("view-icons.svg"),
            Glyph::ViewColumns => icon!("view-columns.svg"),
            Glyph::ViewGallery => icon!("view-gallery.svg"),
            Glyph::Sort => icon!("sort.svg"),
            Glyph::ChevronDown => icon!("chevron-down.svg"),
            Glyph::ChevronLeft => icon!("chevron-left.svg"),
            Glyph::ChevronRight => icon!("chevron-right.svg"),
            Glyph::ArrowUp => icon!("arrow-up.svg"),
            Glyph::ArrowRight => icon!("arrow-right.svg"),
            Glyph::Clock => icon!("clock.svg"),
            Glyph::DiskUsage => icon!("disk-usage.svg"),
            Glyph::Duplicates => icon!("duplicates.svg"),
            Glyph::Calendar => icon!("calendar.svg"),
            Glyph::Network => icon!("network.svg"),
            Glyph::Disclosure => icon!("disclosure.svg"),
            Glyph::Stack => icon!("stack.svg"),
            Glyph::Compare => icon!("compare.svg"),
            Glyph::Swap => icon!("swap.svg"),
            Glyph::MarkSame => icon!("mark-same.svg"),
            Glyph::MarkDiffers => icon!("mark-differs.svg"),
            Glyph::MarkMissing => icon!("mark-missing.svg"),
            Glyph::MarkExtra => icon!("mark-extra.svg"),
            Glyph::MarkUnknown => icon!("mark-unknown.svg"),
            Glyph::MarkUnchecked => icon!("mark-unchecked.svg"),
            Glyph::Close => icon!("close.svg"),
        }
    }

    pub fn path(self) -> &'static str {
        self.source().0
    }
}

/// `glyph` at `size` px in `color`.
pub fn glyph(glyph: Glyph, size: f32, color: Hsla) -> Svg {
    svg()
        .path(glyph.path())
        .flex_none()
        .size(px(size))
        .text_color(color)
}

/// The app's built-in assets: the UI icons.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(Glyph::ALL
            .iter()
            .map(|g| g.source())
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Glyph::ALL
            .iter()
            .map(|g| g.path())
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_is_served() {
        for glyph in Glyph::ALL {
            let bytes = Assets.load(glyph.path()).unwrap().unwrap();
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(text.starts_with("<svg") && text.contains("viewBox=\"0 0 16 16\""));
        }
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
        assert_eq!(Assets.list("icons/").unwrap().len(), Glyph::ALL.len());
    }
}
