//! What a tab shows for each kind of [`TabLocation`]. Folder locations get
//! a [`Listing`]; other locations get their own view. To support a new
//! location, change only its arm in [`content_for`].

use gpui::{
    div, px, AnyView, App, AppContext, Context, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};

use super::location::TabLocation;
use crate::listing::Listing;
use crate::theme::ActiveTheme;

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
        // A listing whose reader runs the search (listing/results.rs).
        TabLocation::SearchResults(_) => {
            let location = location.clone();
            TabContent::Listing(cx.new(|cx| Listing::new(location, cx)))
        }
        TabLocation::Settings => placeholder("Settings will appear here.".to_string(), cx),
    }
}

fn placeholder(text: String, cx: &mut App) -> TabContent {
    TabContent::View(cx.new(|_| Placeholder { text: text.into() }).into())
}

/// A centered message for locations whose view isn't built yet.
struct Placeholder {
    text: SharedString,
}

impl Render for Placeholder {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(cx.theme().text_dim)
            .child(self.text.clone())
    }
}
