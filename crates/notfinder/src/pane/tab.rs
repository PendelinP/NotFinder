//! One tab: a location, its back/forward history and its content view
//! (spec 11 "Tab model", "Per-tab history").

use gpui::{
    div, prelude::*, AnyView, Context, Entity, EventEmitter, Focusable, IntoElement, Pixels, Point,
    Render, Subscription, Window,
};

use super::content::{content_for, TabContent};
use super::history::History;
use super::location::TabLocation;
use crate::listing::{Listing, ListingEvent};

/// A place in the history, with the item that was focused there.
#[derive(Clone)]
struct Visit {
    location: TabLocation,
    focused: Option<String>,
}

pub enum TabEvent {
    /// The tab now shows another location.
    LocationChanged,
    /// Its listing changed (selection, contents).
    ContentChanged,
    OpenInNewTab(TabLocation),
    ContextMenu {
        position: Point<Pixels>,
        item: Option<usize>,
    },
}

pub struct Tab {
    location: TabLocation,
    history: History<Visit>,
    content: TabContent,
    _subscription: Option<Subscription>,
}

impl EventEmitter<TabEvent> for Tab {}

impl Tab {
    pub fn new(location: TabLocation, cx: &mut Context<Self>) -> Self {
        let content = content_for(&location, cx);
        let subscription = Self::subscribe(&content, cx);
        Tab {
            location,
            history: History::default(),
            content,
            _subscription: subscription,
        }
    }

    fn set_content(&mut self, content: TabContent, cx: &mut Context<Self>) {
        self._subscription = Self::subscribe(&content, cx);
        self.content = content;
    }

    fn subscribe(content: &TabContent, cx: &mut Context<Self>) -> Option<Subscription> {
        match content {
            TabContent::Listing(listing) => Some(cx.subscribe(
                listing,
                |_, _, event: &ListingEvent, cx| match event {
                    ListingEvent::Navigate { location, reveal } => {
                        let (location, reveal) = (location.clone(), reveal.clone());
                        cx.defer_in_tab(move |tab, cx| tab.navigate(location, reveal, cx));
                    }
                    ListingEvent::OpenInNewTab(location) => {
                        cx.emit(TabEvent::OpenInNewTab(location.clone()))
                    }
                    ListingEvent::ContextMenu { position, item } => {
                        cx.emit(TabEvent::ContextMenu {
                            position: *position,
                            item: *item,
                        })
                    }
                    ListingEvent::Changed => cx.emit(TabEvent::ContentChanged),
                },
            )),
            TabContent::View(_) => None,
        }
    }

    pub fn location(&self) -> &TabLocation {
        &self.location
    }

    pub fn listing(&self) -> Option<&Entity<Listing>> {
        match &self.content {
            TabContent::Listing(listing) => Some(listing),
            TabContent::View(_) => None,
        }
    }

    /// The view to focus when the tab is shown.
    pub fn focus_handle(&self, cx: &gpui::App) -> Option<gpui::FocusHandle> {
        self.listing()
            .map(|l| l.focus_handle(cx))
            .or_else(|| crate::settings::tab_focus_handle(&self.location, cx))
    }

    pub fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    pub fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }

    fn current_visit(&self, cx: &gpui::App) -> Visit {
        let focused = self
            .listing()
            .and_then(|l| l.read(cx).focused_entry().map(|e| e.name.clone()));
        Visit {
            location: self.location.clone(),
            focused,
        }
    }

    /// Go to `location` (a history entry). Navigating to the place already
    /// shown does nothing. `reveal` selects an item once it is listed.
    pub fn navigate(
        &mut self,
        location: TabLocation,
        reveal: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if location == self.location {
            if let (Some(name), Some(listing)) = (reveal, self.listing()) {
                listing.update(cx, |l, cx| l.reveal(name, cx));
            }
            return;
        }
        let visit = self.current_visit(cx);
        self.history.visit(visit);
        self.show(location, reveal, cx);
    }

    fn show(&mut self, location: TabLocation, reveal: Option<String>, cx: &mut Context<Self>) {
        match (&self.content, location.is_folder()) {
            (TabContent::Listing(listing), true) => {
                let target = location.clone();
                listing.update(cx, |l, cx| l.navigate(target, reveal, cx));
            }
            _ => {
                let content = content_for(&location, cx);
                if let (TabContent::Listing(listing), Some(name)) = (&content, reveal) {
                    listing.update(cx, |l, cx| l.reveal(name, cx));
                }
                self.set_content(content, cx);
            }
        }
        self.location = location;
        cx.emit(TabEvent::LocationChanged);
        cx.notify();
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        let current = self.current_visit(cx);
        if let Ok(visit) = self.history.back(current) {
            self.show(visit.location, visit.focused, cx);
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        let current = self.current_visit(cx);
        if let Ok(visit) = self.history.forward(current) {
            self.show(visit.location, visit.focused, cx);
        }
    }

    /// Enclosing folder, then select the folder you came from.
    pub fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.location.parent() {
            let reveal = self.location.name_in_parent();
            self.navigate(parent, reveal, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(listing) = self.listing() {
            listing.update(cx, |l, cx| l.reload(cx));
        }
    }

    fn content_view(&self) -> AnyView {
        match &self.content {
            TabContent::Listing(listing) => listing.clone().into(),
            TabContent::View(view) => view.clone(),
        }
    }
}

/// Defer work on the tab until the current event is handled (a listing
/// can't be updated while it is emitting).
trait DeferInTab {
    fn defer_in_tab(&mut self, f: impl FnOnce(&mut Tab, &mut Context<Tab>) + 'static);
}

impl DeferInTab for Context<'_, Tab> {
    fn defer_in_tab(&mut self, f: impl FnOnce(&mut Tab, &mut Context<Tab>) + 'static) {
        let tab = self.weak_entity();
        self.defer(move |cx| {
            tab.update(cx, f).ok();
        });
    }
}

impl Render for Tab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let show_path_bar = self.location.is_folder();
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(show_path_bar, |d| {
                d.child(super::path_bar::render(self, window, cx))
            })
            .child(div().flex_1().min_h_0().w_full().child(self.content_view()))
    }
}
