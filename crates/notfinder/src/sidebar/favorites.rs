//! Favorites (spec 13): Home and the standard folders, each shown only if
//! it exists. Click navigates; no menu, no editing.

use std::path::PathBuf;

use gpui::{
    div, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};
use nf_core::places::StandardPlace;

use super::{render_item, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

const PLACES: [StandardPlace; 8] = [
    StandardPlace::Home,
    StandardPlace::Applications,
    StandardPlace::Desktop,
    StandardPlace::Documents,
    StandardPlace::Downloads,
    StandardPlace::Pictures,
    StandardPlace::Music,
    StandardPlace::Movies,
];

pub struct Favorites {
    items: Vec<SidebarItem>,
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Favorites {}

fn item(place: StandardPlace, path: PathBuf) -> SidebarItem {
    let label = match place {
        StandardPlace::Home => nf_core::entry::display_name(&path),
        other => other.label().to_string(),
    };
    SidebarItem {
        id: SharedString::from(format!("fav-{}", place.label())).into(),
        label: label.into(),
        path: Some(path.clone()),
        glyph: None,
        location: TabLocation::Local(path),
    }
}

impl Favorites {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let places: Vec<(StandardPlace, PathBuf)> = PLACES.iter().map(|p| (*p, p.path())).collect();
        let items = places
            .iter()
            .cloned()
            .map(|(p, path)| item(p, path))
            .collect();
        // Drop folders that don't exist, off the main thread.
        let check = cx.background_executor().spawn(async move {
            places
                .into_iter()
                .filter(|(_, path)| path.is_dir())
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let existing = check.await;
            this.update(cx, |this, cx| {
                this.items = existing
                    .into_iter()
                    .map(|(p, path)| item(p, path))
                    .collect();
                cx.notify();
            })
            .ok();
        })
        .detach();
        Favorites {
            items,
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for Favorites {
    fn id(&self) -> &'static str {
        "favorites"
    }

    fn title(&self) -> SharedString {
        "Favorites".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, _cx: &App) -> bool {
        !self.items.is_empty()
    }
}

impl Render for Favorites {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .items
            .clone()
            .into_iter()
            .map(|item| {
                let location = item.location.clone();
                let on_click = cx
                    .listener(move |_, _, _, cx| cx.emit(SidebarEvent::Navigate(location.clone())));
                render_item(&item, &self.context, cx, on_click)
            })
            .collect();
        div().flex().flex_col().gap_px().children(rows)
    }
}
