//! What a tab shows for each kind of [`TabLocation`]. Folder locations get
//! a [`Listing`]; other locations get their own view. To support a new
//! location, change only its arm in [`content_for`].

use gpui::{AnyView, App, AppContext, Entity};

use super::location::TabLocation;
use crate::listing::Listing;

pub enum TabContent {
    Listing(Entity<Listing>),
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
    }
}
