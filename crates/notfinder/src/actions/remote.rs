//! Servers and phones (spec 24, spec 41). Handlers: `remote/mod.rs`.
//!
//! The file commands (Copy, Paste, Move to Trash, New Folder, …) keep their
//! usual actions and keys; in a server or phone tab `remote/intercept.rs`
//! routes them to the remote operations.

use gpui::Action;

pub use crate::remote::RemoteOp;

/// A remote operation from a context menu, on the named items of the
/// active remote folder (empty: the selection).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = remote, no_json)]
pub struct RemoteCommand {
    pub op: RemoteOp,
    pub names: Vec<String>,
}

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
