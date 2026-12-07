//! Cloud (spec 13, spec 23): iCloud Drive, then the File Provider stores in
//! `~/Library/CloudStorage`, then a legacy `~/Dropbox`. Hidden when there
//! are none. Rows navigate; no right-click menu.

use gpui::{
    div, App, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Window,
};

use super::places::Places;
use super::tree::{rows, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

pub struct Cloud {
    places: Entity<Places>,
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Cloud {}

impl Cloud {
    pub fn new(places: Entity<Places>, cx: &mut Context<Self>) -> Self {
        cx.observe(&places, |_, _, cx| cx.notify()).detach();
        Cloud {
            places,
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for Cloud {
    fn id(&self) -> &'static str {
        "cloud"
    }

    fn title(&self) -> SharedString {
        "Cloud".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        !self.places.read(cx).cloud.is_empty()
    }
}

impl Render for Cloud {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let locations = self.places.read(cx).cloud.clone();
        let home = nf_core::places::home_dir();
        let mut children = Vec::new();
        for location in locations {
            let path_text = nf_core::places::abbreviate_home(&location.path, &home);
            let item = SidebarItem {
                id: SharedString::from(format!("cloud-{}", location.path.display())).into(),
                label: location.label.clone().into(),
                path: Some(location.path.clone()),
                glyph: None,
                location: TabLocation::Local(location.path.clone()),
            };
            let spec = RowSpec::folder("cloud", item, location.path.clone())
                .with_tooltip(format!("{}\n{path_text}", location.label));
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        div().flex().flex_col().gap_px().children(children)
    }
}
