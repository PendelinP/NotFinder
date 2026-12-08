//! Servers (spec 13, spec 24, spec 40 F11): mounted network shares (with
//! ⏏ and Open / Eject), the rows other areas add (saved SFTP servers, see
//! `extra.rs`), then "Connect to Server…".

use std::rc::Rc;

use gpui::{
    div, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};

use super::devices::volume_spec;
use super::extra::{self, Slot};
use super::places::Places;
use super::tree::{rows, RowAction, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

pub struct Servers {
    places: Entity<Places>,
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Servers {}

impl Servers {
    pub fn new(places: Entity<Places>, cx: &mut Context<Self>) -> Self {
        cx.observe(&places, |_, _, cx| cx.notify()).detach();
        Servers {
            places,
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for Servers {
    fn id(&self) -> &'static str {
        "servers"
    }

    fn title(&self) -> SharedString {
        "Servers".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }
}

impl Render for Servers {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let shares = self.places.read(cx).shares.clone();
        let mut specs: Vec<RowSpec> = shares
            .iter()
            .map(|v| volume_spec("servers", v, &emit, cx))
            .collect();
        specs.extend(extra::specs(cx, Slot::Servers, "servers"));
        let connect = SidebarItem {
            id: "servers-connect".into(),
            label: "Connect to Server…".into(),
            path: None,
            glyph: Some("🌐"),
            location: TabLocation::Settings,
        };
        let run = Rc::new(|window: &mut gpui::Window, cx: &mut gpui::App| {
            window.dispatch_action(Box::new(crate::actions::sidebar::ConnectToServer), cx);
        });
        specs.push(
            RowSpec::new("servers", connect, RowAction::Run(run))
                .never_current()
                .with_tooltip("Connect to Server…"),
        );
        let mut children = Vec::new();
        for spec in specs {
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        div().flex().flex_col().gap_px().children(children)
    }
}
