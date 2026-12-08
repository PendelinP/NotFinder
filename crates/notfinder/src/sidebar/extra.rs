//! Extension point: rows other areas add to the sidebar without touching
//! it. Android phones (doc 41) go into Devices after the drives; saved
//! SFTP servers (spec 24) go into Servers after the network shares and
//! before "Connect to Server…".
//!
//! ```ignore
//! sidebar::extra::set_extra_rows(cx, Slot::Devices, vec![ExtraRow {
//!     id: "phone-ABC123".into(),
//!     label: "Pixel 8".into(),
//!     glyph: "📱",
//!     tooltip: "Pixel 8\nAndroid phone (MTP) on USB".into(),
//!     on_click: Rc::new(|window, cx| window.dispatch_action(Box::new(OpenPhone { .. }), cx)),
//!     menu: None,
//! }]);
//! ```
//!
//! Extra rows are never highlighted, have no eject button, get the F01
//! spacer (never a triangle), and show only their glyph in the rail.

use std::rc::Rc;

use gpui::{App, Global, SharedString};

use super::item::Handler;
use crate::ui::MenuEntry;

/// Builds a row's right-click menu when it is opened.
pub type MenuBuilder = Rc<dyn Fn(&App) -> Vec<MenuEntry>>;

#[derive(Clone)]
pub struct ExtraRow {
    /// Unique among the slot's rows; also the right-click target id.
    pub id: SharedString,
    pub label: SharedString,
    pub glyph: &'static str,
    pub tooltip: SharedString,
    /// What a click does (open a phone or a server in a new tab, ...).
    pub on_click: Handler,
    /// The row's right-click menu, if it has one.
    pub menu: Option<MenuBuilder>,
}

/// Where extra rows go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// After the drives in Devices (phones).
    Devices,
    /// After the network shares in Servers (saved SFTP servers).
    Servers,
}

#[derive(Default)]
struct ExtraRows {
    devices: Vec<ExtraRow>,
    servers: Vec<ExtraRow>,
}

impl Global for ExtraRows {}

/// Replace the rows of `slot` (an empty list removes them) and redraw.
#[allow(dead_code)] // phones (nf-mtp) and SFTP servers fill these
pub fn set_extra_rows(cx: &mut App, slot: Slot, rows: Vec<ExtraRow>) {
    if !cx.has_global::<ExtraRows>() {
        cx.set_global(ExtraRows::default());
    }
    let global = cx.global_mut::<ExtraRows>();
    match slot {
        Slot::Devices => global.devices = rows,
        Slot::Servers => global.servers = rows,
    }
    cx.refresh_windows();
}

/// The extra rows of `slot`.
pub fn extra_rows(cx: &App, slot: Slot) -> Vec<ExtraRow> {
    cx.try_global::<ExtraRows>()
        .map(|g| match slot {
            Slot::Devices => g.devices.clone(),
            Slot::Servers => g.servers.clone(),
        })
        .unwrap_or_default()
}

/// The right-click menu of the extra row `id`.
pub fn extra_menu(cx: &App, id: &str) -> Vec<MenuEntry> {
    let Some(global) = cx.try_global::<ExtraRows>() else {
        return Vec::new();
    };
    global
        .devices
        .iter()
        .chain(global.servers.iter())
        .find(|row| row.id.as_ref() == id)
        .and_then(|row| row.menu.clone())
        .map(|menu| menu(cx))
        .unwrap_or_default()
}

/// Rows for `slot` as row specs for a section.
pub fn specs(cx: &App, slot: Slot, section: &'static str) -> Vec<super::tree::RowSpec> {
    use super::tree::{RowAction, RowSpec};
    use super::{SidebarItem, SidebarTarget};
    extra_rows(cx, slot)
        .into_iter()
        .map(|row| {
            let item = SidebarItem {
                id: SharedString::from(format!("{section}-extra-{}", row.id)).into(),
                label: row.label.clone(),
                path: None,
                glyph: Some(row.glyph),
                location: crate::pane::TabLocation::Settings,
            };
            let mut spec = RowSpec::new(section, item, RowAction::Run(row.on_click.clone()))
                .never_current()
                .with_tooltip(row.tooltip.clone());
            if row.menu.is_some() {
                spec = spec.with_menu(SidebarTarget::Extra(row.id.clone()));
            }
            spec
        })
        .collect()
}
