//! What a tab shows for each kind of [`TabLocation`]. Folder locations get
//! a [`Listing`]; other locations get their own view. To support a new
//! location, change only its arm in [`content_for`].

use gpui::{AnyView, App, AppContext, Entity};

use super::location::TabLocation;
use crate::disk_usage::DiskUsageView;
use crate::duplicates::DuplicatesView;
use crate::listing::Listing;

pub enum TabContent {
    Listing(Entity<Listing>),
    /// The disk usage map (spec 40 F28).
    DiskUsage(Entity<DiskUsageView>),
    /// The duplicates of a folder (spec 40 F29).
    Duplicates(Entity<DuplicatesView>),
    View(AnyView),
}

pub fn content_for(location: &TabLocation, cx: &mut App) -> TabContent {
    match location {
        TabLocation::Local(_) | TabLocation::Remote(_) => {
            let location = location.clone();
            TabContent::Listing(cx.new(|cx| Listing::new(location, cx)))
        }
        // A listing whose reader runs the search (listing/results.rs) or
        // the Recents query (listing/recents.rs).
        TabLocation::SearchResults(_) | TabLocation::Recents => {
            let location = location.clone();
            TabContent::Listing(cx.new(|cx| Listing::new(location, cx)))
        }
        TabLocation::Settings => TabContent::View(crate::settings::tab_view(cx).into()),
        TabLocation::DiskUsage(place) => {
            let place = place.clone();
            TabContent::DiskUsage(cx.new(|cx| DiskUsageView::new(place, cx)))
        }
        TabLocation::Duplicates(root) => {
            let root = root.clone();
            TabContent::Duplicates(cx.new(|cx| DuplicatesView::new(root, cx)))
        }
    }
}
