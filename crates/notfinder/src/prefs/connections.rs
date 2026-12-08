//! General › Connections (docs/specs/24-servers-sftp.md).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionsPrefs {
    /// "Use my ~/.ssh configuration": keys, agent, config aliases and
    /// known_hosts; nothing stored in NotFinder. Off: each server's own
    /// private-key path.
    pub use_ssh_config: bool,
    /// The first-run "Connect over SSH" question was answered (or the
    /// toggle above was touched).
    pub ssh_choice_made: bool,
}

impl Default for ConnectionsPrefs {
    fn default() -> Self {
        ConnectionsPrefs {
            use_ssh_config: true,
            ssh_choice_made: false,
        }
    }
}
