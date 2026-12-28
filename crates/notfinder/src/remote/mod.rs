//! Remote locations: SFTP servers (docs/specs/24-servers-sftp.md) and
//! Android phones (docs/specs/41-android-phones.md) in ordinary tabs at
//! `TabLocation::Remote`, through `nf_remote` and `nf_mtp`.
//!
//! Files:
//! * `store.rs` — saved servers (`servers.json`) and the Connect history
//! * `servers.rs` — server rows in the sidebar, their menu, edit/remove
//! * `connect.rs` — opening a server in a new tab, reconnect on launch
//! * `phones.rs` — USB polling, phone rows under Devices, opening a phone
//! * `guard.rs` — the safety net: remote entries' paths live under
//!   `/dev/null` (they can never be Mac files), and the routing table that
//!   says what each file command does in a remote tab
//! * `intercept.rs` — catches every file command before the Mac code
//! * `ops.rs` — Open, Download, Copy, Copy Path, Rename, Delete, New
//!   Folder/File, Copy to the other pane
//! * `clipboard.rs` — ⌘C in remote tabs and the paste decision
//! * `paste.rs` — uploads and downloads by paste and drop, then selection
//! * `drag.rs` — dragging remote items, dropping Mac files on remote panes
//! * `menu.rs` — the item and background menus of remote tabs
//! * `prompts.rs` — the delete confirmation
//! * `transfer.rs` — download/upload jobs with progress notices
//! * `settings.rs` — Settings › General › Connections
//! * `errors.rs` — readable messages and the error toast
//! * `dev.rs` — debug builds: `NF_DEV_REMOTE=<folder>` opens a Mac folder
//!   as if it were a server, for smoke tests
//!
//! The Connect to Server dialog is `dialogs/connect_server.rs`.
//!
//! Hooks elsewhere (a line or two each): `init` from `app::run`, `register`
//! from `workspace/actions.rs`, the remote arms in `listing/load.rs`,
//! `Listing::open_index`, `listing/rename.rs` and `listing/drag_drop.rs`,
//! the remote menu in `workspace/file_ops_menu.rs`, [`leave_for_mac`] from
//! `Tab::navigate`, and `guard::remote_path` in `preview/remote.rs`.

#[cfg(test)]
mod checks;
mod clipboard;
mod connect;
#[cfg(debug_assertions)]
mod dev;
pub mod drag;
mod errors;
pub mod guard;
mod intercept;
pub mod menu;
mod ops;
mod paste;
mod phones;
mod prompts;
mod servers;
pub mod settings;
mod store;
pub mod transfer;

use gpui::{prelude::*, App, Context, Div, Stateful, WeakEntity};
use nf_core::ListError;
use nf_i18n::tr;

use crate::actions::remote as act;
use crate::listing::Listing;
use crate::pane::tab::Tab;
use crate::pane::TabLocation;
use crate::workspace::Workspace;

pub use connect::connect;
pub use errors::list_error;
pub use guard::RemoteOp;
pub use ops::open_file;
pub use store::save_server;
pub use store::{find as find_server, recent as recent_addresses, remember as remember_address};

/// Load the saved servers, fill the sidebar, start watching for phones and
/// reconnect the servers marked for it once the main window is open.
pub fn init(cx: &mut App) {
    store::init(cx);
    servers::refresh_rows(cx);
    phones::start(cx);
    // Once the first main window's workspace exists (and has its panes).
    let launched = std::cell::Cell::new(false);
    cx.observe_new::<Workspace>(move |_, window, cx| {
        let Some(window) = window else {
            return;
        };
        if launched.replace(true) {
            return;
        }
        cx.defer_in(window, |ws, window, cx| {
            connect::reconnect_on_launch(ws, window, cx);
            #[cfg(debug_assertions)]
            dev::open_if_requested(ws, window, cx);
        });
    })
    .detach();
}

/// Workspace handlers for the server and phone commands.
pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let element = element
        .on_action(cx.listener(
            |ws, _: &crate::actions::sidebar::ConnectToServer, window, cx| {
                crate::dialogs::connect_server::show(ws, None, window, cx);
            },
        ))
        .on_action(cx.listener(|ws, a: &act::ConnectServer, window, cx| {
            servers::connect(ws, &a.identity, window, cx)
        }))
        .on_action(cx.listener(|ws, a: &act::EditServer, window, cx| {
            servers::edit(ws, &a.identity, window, cx)
        }))
        .on_action(|a: &act::RemoveServer, _, cx| servers::remove(&a.identity, cx))
        .on_action(cx.listener(|_, a: &act::OpenPhone, window, cx| phones::open(&a.id, window, cx)))
        .on_action(cx.listener(|ws, a: &act::RemoteCommand, window, cx| {
            ops::run_op(ws, a.op, Some(a.names.clone()), window, cx)
        }));
    intercept::register(element, cx)
}

/// The remote tab's context menu (from `Workspace::show_file_menu`).
pub fn show_menu(
    ws: &mut Workspace,
    pane: &gpui::Entity<crate::pane::Pane>,
    position: gpui::Point<gpui::Pixels>,
    item: Option<usize>,
    window: &mut gpui::Window,
    cx: &mut Context<Workspace>,
) {
    menu::show(ws, pane, position, item, window, cx);
}

/// Why an item of `location` can't be renamed, if it can't (a phone's
/// storages).
pub fn rename_refusal(location: &TabLocation) -> Option<&'static str> {
    match location {
        TabLocation::Remote(remote) if transfer::is_phone_root(remote) => Some(tr(
            "Storages are fixed by the phone and can\u{2019}t be renamed.",
        )),
        _ => None,
    }
}

/// Commit an inline rename in a remote tab (`location`: the listing's,
/// which is being updated and can't be read).
pub fn rename_inline(
    listing: gpui::Entity<Listing>,
    location: TabLocation,
    old: String,
    new_name: String,
    cx: &mut App,
) {
    if let TabLocation::Remote(remote) = location {
        ops::rename(listing, remote, old, new_name, cx);
    }
}

/// A listing of `location` finished (the full pass): a remote failure goes
/// to the error toast, a remote success takes a remote error toast down.
pub fn listing_finished(location: &TabLocation, error: Option<&ListError>, cx: &mut App) {
    let TabLocation::Remote(remote) = location else {
        return;
    };
    match error {
        None => errors::clear(cx),
        Some(error) => {
            let folder = location.title(&remote.vfs.display_name());
            let text = match error {
                ListError::Other(reason) => reason.clone(),
                other => other.message(&folder),
            };
            errors::show_text(cx, format!("{}: {text}", remote.vfs.display_name()));
        }
    }
}

/// A Mac location was chosen while `tab` shows a server or phone (spec 41
/// §8.1): if the folder exists, the tab becomes a Mac tab there, keeping
/// view and sort, with a fresh history and no remote error toast.
pub fn leave_for_mac(tab: WeakEntity<Tab>, location: TabLocation, cx: &mut App) {
    let Some(path) = location.local_path().map(|p| p.to_path_buf()) else {
        return;
    };
    let exists = cx.background_executor().spawn(async move { path.is_dir() });
    cx.spawn(async move |cx| {
        if !exists.await {
            return;
        }
        cx.update(|cx| {
            errors::clear(cx);
            tab.update(cx, |tab, cx| tab.reset_to(location, cx)).ok();
        })
        .ok();
    })
    .detach();
}

/// Recents or Disk Usage was chosen while `tab` shows a server or phone:
/// they are always there, so the tab turns into a Mac tab right away
/// (spec 40 F27, F28, spec 41), and the caller can focus the new view.
pub fn leave_for(tab: &mut Tab, location: TabLocation, cx: &mut gpui::Context<Tab>) {
    errors::clear(cx);
    tab.reset_to(location, cx);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::pane::location::RemoteLocation;

    fn remote_at(path: &str) -> TabLocation {
        let server = nf_remote::ServerConfig::new("h", "", None);
        TabLocation::Remote(RemoteLocation {
            vfs: Arc::new(connect::Connecting::new(&server)),
            path: path.into(),
        })
    }

    #[test]
    fn remote_tabs_highlight_no_sidebar_row() {
        // The sidebar highlights the row whose location equals the tab's.
        assert_ne!(remote_at("/"), TabLocation::local("/"));
        assert_ne!(remote_at("/Users"), TabLocation::local("/Users"));
        assert_eq!(remote_at("/").title("Macintosh HD"), "h");
        assert_eq!(remote_at("/srv/www").title("Macintosh HD"), "www");
    }
}
