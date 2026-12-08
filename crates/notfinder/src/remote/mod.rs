//! Remote locations: SFTP servers (docs/specs/24-servers-sftp.md) and
//! Android phones (docs/specs/41-android-phones.md) in ordinary tabs at
//! `TabLocation::Remote`, through `nf_remote` and `nf_mtp`.
//!
//! Files:
//! * `store.rs` — saved servers (`servers.json`) and the Connect history
//! * `servers.rs` — server rows in the sidebar, their menu, edit/remove
//! * `connect.rs` — opening a server in a new tab, reconnect on launch
//! * `phones.rs` — USB polling, phone rows under Devices, opening a phone
//! * `ops.rs` — New Folder/File, Rename, Delete, Open, Download
//! * `prompts.rs` — the rename and delete-confirmation modals
//! * `transfer.rs` — download/upload jobs: the API for paste and drag
//! * `settings.rs` — Settings › General › Connections
//! * `errors.rs` — readable messages and the error banner
//! * `dev.rs` — debug builds: `NF_DEV_REMOTE=<folder>` opens a Mac folder
//!   as if it were a server, for smoke tests
//!
//! The Connect to Server dialog is `dialogs/connect_server.rs`.
//!
//! Hooks elsewhere (one line each): `init` from `app::run`, `register` from
//! `workspace/actions.rs`, `fixed_keys` from `keymap/fixed.rs`, the remote
//! arms in `listing/load.rs` and `Listing::open_index`, and
//! [`leave_for_mac`] from `Tab::navigate`.

mod connect;
#[cfg(debug_assertions)]
mod dev;
mod errors;
mod ops;
mod phones;
mod prompts;
mod servers;
pub mod settings;
mod store;
pub mod transfer;

use gpui::{prelude::*, App, Context, Div, Stateful, WeakEntity};
use nf_core::ListError;

use crate::actions::{file_ops, remote as act};
use crate::keymap::fixed::FixedKey;
use crate::pane::tab::Tab;
use crate::pane::TabLocation;
use crate::workspace::Workspace;

pub use connect::connect;
pub use errors::list_error;
pub use ops::open_file;
pub use store::save_server;
pub use store::{find as find_server, recent as recent_addresses, remember as remember_address};

/// The key context of a server or phone tab's content (see `pane/tab.rs`).
pub const KEY_CONTEXT: &str = "RemoteTab";
/// Where the remote keys apply: a server or phone tab, but never while a
/// text field in it has the keyboard.
const KEY_PREDICATE: &str = "RemoteTab && !TextInput";

/// Load the saved servers, fill the sidebar, start watching for phones and
/// reconnect the servers marked for it once the main window is open.
pub fn init(cx: &mut App) {
    store::init(cx);
    servers::refresh_rows(cx);
    phones::start(cx);
    cx.defer(|cx| {
        connect::reconnect_on_launch(cx);
        #[cfg(debug_assertions)]
        dev::open_if_requested(cx);
    });
}

/// The item commands' keys, in server and phone tabs only. The general
/// file commands bind the same keys more specifically, so when they exist
/// they win, and their handlers come here for remote tabs.
pub fn fixed_keys() -> Vec<FixedKey> {
    let remote = Some(KEY_PREDICATE);
    let key = |keystroke, action: Box<dyn gpui::Action>| FixedKey {
        keystroke,
        context: remote,
        action,
    };
    vec![
        key("cmd-backspace", Box::new(act::DeleteSelection)),
        key("delete", Box::new(act::DeleteSelection)),
        key("cmd-shift-n", Box::new(act::NewFolder)),
        key("alt-cmd-n", Box::new(act::NewFile)),
    ]
}

/// Workspace handlers for the server and phone commands.
pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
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
        .on_action(cx.listener(|ws, _: &act::NewFolder, _, cx| ops::new_item(ws, true, cx)))
        .on_action(cx.listener(|ws, _: &act::NewFile, _, cx| ops::new_item(ws, false, cx)))
        .on_action(cx.listener(|ws, _: &act::DeleteSelection, window, cx| {
            ops::delete_selection(ws, window, cx)
        }))
        .on_action(
            cx.listener(|ws, _: &act::DownloadToDownloads, _, cx| ops::download_selection(ws, cx)),
        )
        // Rename in a remote tab is a rename on the server or phone,
        // whatever handles Rename for Mac folders.
        .capture_action(cx.listener(|ws, _: &file_ops::Rename, window, cx| {
            if ops::active_remote(ws, cx).is_some() {
                cx.stop_propagation();
                ops::rename_focused(ws, window, cx);
            }
        }))
}

/// A listing of `location` finished (the full pass): a remote failure goes
/// to the error banner, a remote success takes a remote banner down.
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
/// view and sort, with a fresh history and no remote banner.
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

    #[test]
    fn remote_keys_live_in_remote_tabs_only() {
        let keys = fixed_keys();
        assert!(keys.iter().all(|k| k.context == Some(KEY_PREDICATE)));
        assert!(keys.iter().any(|k| k.keystroke == "cmd-backspace"));
    }
}
