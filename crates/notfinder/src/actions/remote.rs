//! Servers and phones (spec 24, spec 41). Handlers: `remote/mod.rs`.
//!
//! The item commands act on the active tab when it shows a server or a
//! phone. They are not rebindable: `remote::fixed_keys` binds them in remote
//! tabs only (context `RemoteTab`), below the general file commands, so the
//! same keys keep their Mac meaning everywhere else.

use gpui::{actions, Action};

actions!(
    remote,
    [
        /// "untitled folder" in the current server/phone folder.
        NewFolder,
        /// "untitled file" in the current server/phone folder.
        NewFile,
        /// Delete the selection from the server or phone (asks first).
        DeleteSelection,
        /// Download the selection into ~/Downloads.
        DownloadToDownloads,
    ]
);

/// Connect to a saved server (sidebar row, Connect menu item).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = remote, no_json)]
pub struct ConnectServer {
    pub identity: String,
}

/// Edit a saved server in the Connect to Server dialog.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = remote, no_json)]
pub struct EditServer {
    pub identity: String,
}

/// Remove a saved server and its Keychain password.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = remote, no_json)]
pub struct RemoveServer {
    pub identity: String,
}

/// Open a phone (its `nf_mtp::DeviceId`) in a new tab.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = remote, no_json)]
pub struct OpenPhone {
    pub id: String,
}
