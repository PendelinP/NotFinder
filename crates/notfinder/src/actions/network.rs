//! The Network section's commands (spec 40 F34): its rows, a computer's
//! right-click menu, and mounting an address from Connect to Server.
//! Handlers: `network/mod.rs`. None has a default shortcut.

use gpui::{actions, Action};

actions!(
    network,
    [
        /// Start looking for computers (the Find Computers… row).
        FindComputers,
        /// Open System Settings › Privacy & Security › Local Network.
        OpenLocalNetworkSettings,
    ]
);

/// Open a computer: its shared folders (SMB), else SFTP.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct OpenComputer {
    pub id: String,
}

/// Sign in to a computer's shares again, as another user.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct ConnectAs {
    pub id: String,
}

/// Browse a computer that also shares files over SFTP.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct OpenOverSftp {
    pub id: String,
}

/// Put the computer's `smb://` (or `sftp://`) address on the pasteboard.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct CopyAddress {
    pub id: String,
}

/// Save an SSH computer as a server (spec 24).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct AddToServers {
    pub id: String,
}

/// Mount a network address with macOS's dialogs and open the share
/// (Connect to Server's `smb://`, `afp://`, `ftp://` addresses).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = network, no_json)]
pub struct MountAddress {
    pub url: String,
}
