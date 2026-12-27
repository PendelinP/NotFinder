//! Saved servers in the sidebar's Servers section (spec 24 "Saved servers
//! and the sidebar"): a row per server, its right-click menu, and what the
//! row and menu commands do.

use std::rc::Rc;

use gpui::{App, Context, SharedString, Window};
use nf_i18n::{tf, tr};
use nf_remote::ServerConfig;

use crate::actions::remote::{ConnectServer, EditServer, RemoveServer};
use crate::sidebar::extra::{set_extra_rows, ExtraRow, Slot};
use crate::ui::MenuEntry;
use crate::workspace::Workspace;

/// The glyph of a saved server.
pub const SERVER_GLYPH: &str = "🖥";

/// Put the saved servers into the sidebar (after a change of the list).
pub fn refresh_rows(cx: &mut App) {
    let rows = super::store::servers(cx).servers.iter().map(row).collect();
    set_extra_rows(cx, Slot::Servers, rows);
}

fn row(server: &ServerConfig) -> ExtraRow {
    let identity = server.identity();
    let click = identity.clone();
    let menu_identity = identity.clone();
    ExtraRow {
        id: SharedString::from(format!("server-{identity}")),
        label: server.display_name().to_string().into(),
        glyph: SERVER_GLYPH,
        tooltip: format!("{}\n{}", server.display_name(), server.url()).into(),
        on_click: Rc::new(move |window: &mut Window, cx: &mut App| {
            let identity = click.clone();
            window.dispatch_action(Box::new(ConnectServer { identity }), cx);
        }),
        menu: Some(Rc::new(move |_: &App| menu(&menu_identity))),
    }
}

/// Connect, Edit…, Remove (spec 21).
pub fn menu(identity: &str) -> Vec<MenuEntry> {
    let identity = identity.to_string();
    vec![
        MenuEntry::item(
            tr("Connect"),
            ConnectServer {
                identity: identity.clone(),
            },
        ),
        MenuEntry::item(
            tr("Edit…"),
            EditServer {
                identity: identity.clone(),
            },
        ),
        MenuEntry::Separator,
        MenuEntry::item(tr("Remove"), RemoveServer { identity }),
    ]
}

/// The sidebar row or the Connect menu item.
pub fn connect(
    ws: &mut Workspace,
    identity: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match super::store::find(cx, identity) {
        Some(server) => super::connect::connect(ws, server, None, true, window, cx),
        None => crate::notices::show(cx, tr("That server isn\u{2019}t saved any more.")),
    }
}

/// Edit…: the Credentials tab for a password server, Quick Connect with
/// `sftp://<identity>` for a key/agent server.
pub fn edit(ws: &mut Workspace, identity: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    if let Some(server) = super::store::find(cx, identity) {
        crate::dialogs::connect_server::show(ws, Some(server), window, cx);
    }
}

pub fn remove(identity: &str, cx: &mut App) {
    let name = super::store::find(cx, identity).map(|s| s.display_name().to_string());
    super::store::remove_server(cx, identity);
    if let Some(name) = name {
        crate::notices::show(cx, tf!("Removed \u{201c}{name}\u{201d}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_name_the_server_and_its_url() {
        let mut server = ServerConfig::new("example.com", "deploy", Some(2200));
        server.name = "Web".into();
        let row = row(&server);
        assert_eq!(row.label.as_ref(), "Web");
        assert_eq!(row.tooltip.as_ref(), "Web\nsftp://deploy@example.com:2200");
        assert_eq!(row.id.as_ref(), "server-deploy@example.com:2200");
        assert!(row.menu.is_some());
        let labels: Vec<_> = menu("x")
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(item) => Some(item.label.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["Connect", "Edit…", "Remove"]);
    }
}
