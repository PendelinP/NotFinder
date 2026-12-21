//! Network (spec 40 F34): the computers on the local network, below
//! Servers. Before the first search a single Find Computers… row; then
//! "Searching…", the computers, "No computers found", or "Network access
//! is off" with a way to System Settings. What the rows do is
//! `crate::network`.

use std::rc::Rc;

use gpui::{
    div, App, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Window,
};
use nf_discovery::{Host, HostKind};

use super::header::empty_hint;
use super::tree::{rows, RowAction, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection, SidebarTarget};
use crate::actions::network as act;
use crate::network::{Network, Status};
use crate::pane::TabLocation;
use crate::ui::glyphs::Glyph;

pub struct NetworkSection {
    network: Entity<Network>,
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for NetworkSection {}

impl NetworkSection {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let network = crate::network::model(cx);
        cx.observe(&network, |_, _, cx| cx.notify()).detach();
        NetworkSection {
            network,
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for NetworkSection {
    fn id(&self) -> &'static str {
        "network"
    }

    fn title(&self) -> SharedString {
        "Network".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        self.network.read(cx).status(cx) != Status::Off
    }
}

/// A row that runs `action` (Find Computers…, Open System Settings…).
fn action_row(id: &str, label: &str, tooltip: &str, action: impl gpui::Action + Clone) -> RowSpec {
    let item = SidebarItem {
        id: SharedString::from(format!("network-{id}")).into(),
        label: label.to_string().into(),
        path: None,
        glyph: None,
        location: TabLocation::Settings,
    };
    let run = Rc::new(move |window: &mut Window, cx: &mut App| {
        window.dispatch_action(Box::new(action.clone()), cx);
    });
    RowSpec::new("network", item, RowAction::Run(run))
        .never_current()
        .with_tooltip(tooltip.to_string())
}

/// A computer's row: its icon and name; a click opens it, a right-click
/// shows its menu.
fn host_row(host: &Host, cx: &mut App) -> RowSpec {
    let item = SidebarItem {
        id: SharedString::from(format!("network-host-{}", host.id)).into(),
        label: host.name.clone().into(),
        path: None,
        glyph: None,
        location: TabLocation::Settings,
    };
    let id = host.id.clone();
    let run = Rc::new(move |window: &mut Window, cx: &mut App| {
        let id = id.clone();
        window.dispatch_action(Box::new(act::OpenComputer { id }), cx);
    });
    RowSpec::new("network", item, RowAction::Run(run))
        .never_current()
        .with_tooltip(tooltip(host))
        .with_image(crate::icons::computer_icon(host.model.as_deref(), cx))
        .with_menu(SidebarTarget::Computer(host.id.clone()))
}

/// "NAS\nNAS.local · SMB" or "DESKTOP-4KQ\n192.168.0.20 · Windows · SMB".
fn tooltip(host: &Host) -> String {
    let windows = if host.kind == HostKind::Windows {
        " · Windows"
    } else {
        ""
    };
    format!(
        "{}\n{}{windows} · {}",
        host.name,
        host.address,
        host.services_text()
    )
}

impl Render for NetworkSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let rail = self.context.rail;
        let network = self.network.read(cx);
        let status = network.status(cx);
        let hosts = network.hosts().to_vec();
        let mut specs = Vec::new();
        let mut hint: Option<&'static str> = None;
        match status {
            Status::Off => {}
            Status::NotStarted => specs.push(
                action_row(
                    "find",
                    "Find Computers\u{2026}",
                    "Find Macs, file servers, NAS drives and Windows PCs on your network",
                    act::FindComputers,
                )
                .with_glyph_icon(Glyph::Network),
            ),
            Status::Searching => hint = Some("Searching\u{2026}"),
            Status::Denied => {
                hint = Some("Network access is off");
                specs.push(action_row(
                    "settings",
                    "Open System Settings\u{2026}",
                    "Allow NotFinder under Privacy & Security › Local Network",
                    act::OpenLocalNetworkSettings,
                ));
            }
            Status::Ready if hosts.is_empty() => hint = Some("No computers found"),
            Status::Ready => specs.extend(hosts.iter().map(|host| host_row(host, cx))),
        }
        let mut children = Vec::new();
        if let (Some(text), false) = (hint, rail) {
            children.push(empty_hint(text, cx).into_any_element());
        }
        for spec in specs {
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        div().flex().flex_col().gap_px().children(children)
    }
}
