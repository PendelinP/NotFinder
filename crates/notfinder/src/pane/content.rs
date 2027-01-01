//! What a tab shows for each kind of [`TabLocation`]. Folder locations get
//! a [`Listing`]; other locations get their own view. To support a new
//! location, change only its arm in [`content_for`].

use gpui::{AnyView, App, AppContext, Entity};

use super::location::TabLocation;
use crate::disk_usage::DiskUsageView;
use crate::duplicates::DuplicatesView;
use crate::find::FindView;
use crate::listing::Listing;

pub enum TabContent {
    Listing(Entity<Listing>),
    /// The disk usage map (spec 40 F28).
    DiskUsage(Entity<DiskUsageView>),
    /// The duplicates of a folder (spec 40 F29).
    Duplicates(Entity<DuplicatesView>),
    /// Find Files: its form, and the listing of its hits (spec 40 F32).
    Find {
        view: Entity<FindView>,
        listing: Entity<Listing>,
    },
    View(AnyView),
}

pub fn content_for(location: &TabLocation, cx: &mut App) -> TabContent {
    match location {
        TabLocation::Local(_) | TabLocation::Remote(_) => {
            let location = location.clone();
            TabContent::Listing(cx.new(|cx| Listing::new(location, cx)))
        }
        TabLocation::SearchResults(query) if query.find.is_some() => {
            let handle = query.find.clone().unwrap_or_default();
            let location = location.clone();
            let listing = cx.new(|cx| Listing::new(location, cx));
            let view = cx.new(|cx| FindView::new(handle, listing.clone(), cx));
            TabContent::Find { view, listing }
        }
        // A listing whose reader runs the search (listing/results.rs) or
        // the Recents query (listing/recents.rs), or joins the Trash of
        // every drive (listing/trash.rs), or asks Spotlight for a Smart
        // Folder (listing/smart_folder.rs).
        TabLocation::SearchResults(_)
        | TabLocation::Recents
        | TabLocation::Trash
        | TabLocation::SmartFolder(_) => {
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
