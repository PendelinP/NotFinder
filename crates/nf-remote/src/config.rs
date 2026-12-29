//! Saved SFTP servers (spec 24): what is stored per server, its identity,
//! the Quick Connect address syntax, the saved-server list and the Connect
//! to Server history. Pure; the app persists these as JSON.

use std::path::PathBuf;

use nf_i18n::tr;
use serde::{Deserialize, Serialize};

/// The SSH port used when a server doesn't name one.
pub const DEFAULT_PORT: u16 = 22;
/// The Connect to Server history keeps this many addresses.
pub const HISTORY_LEN: usize = 10;
/// The dialog's Recent list shows this many of them.
pub const RECENT_SHOWN: usize = 5;

/// One saved server. Never contains a password: those live in the Keychain
/// under the server's [`identity`](ServerConfig::identity).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// Shown in the sidebar and on tabs; the host when empty.
    pub name: String,
    /// Host name, address or `~/.ssh/config` alias.
    pub host: String,
    /// Login name; empty means ssh's default (config or the Mac user).
    pub user: String,
    /// `None`: 22, or whatever `~/.ssh/config` says.
    pub port: Option<u16>,
    /// The private key offered when "Use my ~/.ssh configuration" is off.
    pub key_path: Option<PathBuf>,
    /// Log in with the password kept in the Keychain.
    pub password_auth: bool,
    /// Connect automatically when the main window opens.
    pub reconnect_on_launch: bool,
}

impl ServerConfig {
    pub fn new(host: impl Into<String>, user: impl Into<String>, port: Option<u16>) -> Self {
        ServerConfig {
            host: host.into(),
            user: user.into(),
            port,
            ..Default::default()
        }
    }

    /// `[user@]host[:port]` (the port only when it isn't 22): the key for
    /// de-duplication, the Keychain entry and the connection socket.
    pub fn identity(&self) -> String {
        let mut out = String::new();
        if !self.user.is_empty() {
            out.push_str(&self.user);
            out.push('@');
        }
        let bracket = self.host.contains(':') && self.port_shown().is_some();
        if bracket {
            out.push('[');
        }
        out.push_str(&self.host);
        if bracket {
            out.push(']');
        }
        if let Some(port) = self.port_shown() {
            out.push(':');
            out.push_str(&port.to_string());
        }
        out
    }

    fn port_shown(&self) -> Option<u16> {
        self.port.filter(|&p| p != DEFAULT_PORT)
    }

    /// The name for the sidebar and tabs.
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.host
        } else {
            self.name.trim()
        }
    }

    /// `sftp://<identity>`, for tooltips and the title strip.
    pub fn url(&self) -> String {
        format!("sftp://{}", self.identity())
    }

    /// Why this server can't be used, if it can't. Host and user end up on
    /// the ssh command line, so they must not look like options or contain
    /// spaces or control characters.
    pub fn problem(&self) -> Option<&'static str> {
        let bad =
            |s: &str| s.starts_with('-') || s.chars().any(|c| c.is_whitespace() || c.is_control());
        if self.host.trim().is_empty() {
            Some(tr("Enter a host name."))
        } else if bad(&self.host) {
            Some(tr("The host name can't start with “-” or contain spaces."))
        } else if self.host.contains(['/', '@']) {
            Some(tr(
                "Enter just the host name; the user name has its own field.",
            ))
        } else if bad(&self.user) {
            Some(tr("The user name can't start with “-” or contain spaces."))
        } else if self.port == Some(0) {
            Some(tr("The port must be between 1 and 65535."))
        } else {
            None
        }
    }
}

/// What the Quick Connect field holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    /// `sftp://` or `ssh://`: browse the server over SFTP.
    Sftp {
        user: String,
        host: String,
        port: Option<u16>,
    },
    /// Anything else, handed to macOS to mount (`smb://` is added when there
    /// is no scheme).
    System(String),
}

/// Read a Quick Connect address. Empty input gives `None`.
///
/// `sftp://` or `ssh://` followed by `[user@]host[:port]`: anything after
/// the first `/` is ignored and a port is only taken if it is all digits.
pub fn parse_address(input: &str) -> Option<Address> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    let rest = strip_scheme(input, "sftp://").or_else(|| strip_scheme(input, "ssh://"));
    let Some(rest) = rest else {
        let url = if input.contains("://") {
            input.to_string()
        } else {
            format!("smb://{input}")
        };
        return Some(Address::System(url));
    };
    let authority = rest.split('/').next().unwrap_or("");
    let (user, host_port) = match authority.rsplit_once('@') {
        Some((user, host)) => (user.to_string(), host),
        None => (String::new(), authority),
    };
    let (host, port) = split_host_port(host_port);
    if host.is_empty() {
        return None;
    }
    Some(Address::Sftp { user, host, port })
}

fn strip_scheme<'a>(input: &'a str, scheme: &str) -> Option<&'a str> {
    let head = input.get(..scheme.len())?;
    head.eq_ignore_ascii_case(scheme)
        .then(|| &input[scheme.len()..])
}

/// `host`, `host:2222`, `[::1]:2222`, `[::1]`.
fn split_host_port(s: &str) -> (String, Option<u16>) {
    if let Some(inner) = s.strip_prefix('[') {
        if let Some((host, after)) = inner.split_once(']') {
            let port = after.strip_prefix(':').and_then(parse_port);
            return (host.to_string(), port);
        }
    }
    match s.rsplit_once(':') {
        // A bare IPv6 address has several colons and no port.
        Some((host, _)) if host.contains(':') => (s.to_string(), None),
        Some((host, port)) => (host.to_string(), parse_port(port)),
        None => (s.to_string(), None),
    }
}

fn parse_port(s: &str) -> Option<u16> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u16>().ok().filter(|&p| p != 0)
}

/// The saved servers (`servers.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerList {
    pub servers: Vec<ServerConfig>,
}

impl ServerList {
    pub fn find(&self, identity: &str) -> Option<&ServerConfig> {
        self.servers.iter().find(|s| s.identity() == identity)
    }

    /// Save `server`. `replacing` names the entry being edited; it and any
    /// entry with the same identity are replaced, in place of the first of
    /// them. Returns the identities whose Keychain password should go (the
    /// edited entry's old identity, when the edit changed it).
    pub fn upsert(&mut self, server: ServerConfig, replacing: Option<&str>) -> Vec<String> {
        let identity = server.identity();
        let matches = |s: &ServerConfig| {
            let id = s.identity();
            id == identity || Some(id.as_str()) == replacing
        };
        let position = self.servers.iter().position(matches);
        self.servers.retain(|s| !matches(s));
        let at = position
            .unwrap_or(self.servers.len())
            .min(self.servers.len());
        self.servers.insert(at, server);
        match replacing {
            Some(old) if old != identity => vec![old.to_string()],
            _ => Vec::new(),
        }
    }

    /// Remove a server; returns it if it was there.
    pub fn remove(&mut self, identity: &str) -> Option<ServerConfig> {
        let ix = self.servers.iter().position(|s| s.identity() == identity)?;
        Some(self.servers.remove(ix))
    }
}

/// Record an address handed to macOS: most recent first, no duplicates, at
/// most [`HISTORY_LEN`].
pub fn remember_address(history: &mut Vec<String>, address: &str) {
    history.retain(|a| a != address);
    history.insert(0, address.to_string());
    history.truncate(HISTORY_LEN);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sftp(user: &str, host: &str, port: Option<u16>) -> Option<Address> {
        Some(Address::Sftp {
            user: user.into(),
            host: host.into(),
            port,
        })
    }

    #[test]
    fn identities() {
        assert_eq!(ServerConfig::new("h", "", None).identity(), "h");
        assert_eq!(ServerConfig::new("h", "me", Some(22)).identity(), "me@h");
        assert_eq!(
            ServerConfig::new("h", "me", Some(2222)).identity(),
            "me@h:2222"
        );
        assert_eq!(
            ServerConfig::new("::1", "", Some(2222)).identity(),
            "[::1]:2222"
        );
        assert_eq!(ServerConfig::new("::1", "", None).identity(), "::1");
        let mut s = ServerConfig::new("example.com", "deploy", None);
        assert_eq!(s.display_name(), "example.com");
        s.name = "  Web ".into();
        assert_eq!(s.display_name(), "Web");
        assert_eq!(s.url(), "sftp://deploy@example.com");
    }

    #[test]
    fn problems() {
        assert!(ServerConfig::new("", "", None).problem().is_some());
        assert!(ServerConfig::new("-oProxyCommand=x", "", None)
            .problem()
            .is_some());
        assert!(ServerConfig::new("a b", "", None).problem().is_some());
        assert!(ServerConfig::new("smb://nas", "", None).problem().is_some());
        assert!(ServerConfig::new("me@h", "", None).problem().is_some());
        assert!(ServerConfig::new("h", "-x", None).problem().is_some());
        assert!(ServerConfig::new("h", "me", Some(0)).problem().is_some());
        assert!(ServerConfig::new("h", "me", Some(22)).problem().is_none());
    }

    #[test]
    fn quick_connect_addresses() {
        assert_eq!(parse_address("   "), None);
        assert_eq!(parse_address("sftp://host"), sftp("", "host", None));
        assert_eq!(
            parse_address("SFTP://me@host:2222/srv/www"),
            sftp("me", "host", Some(2222))
        );
        assert_eq!(parse_address("ssh://me@host"), sftp("me", "host", None));
        assert_eq!(parse_address("sftp://host:abc"), sftp("", "host", None));
        assert_eq!(parse_address("sftp://host:99999"), sftp("", "host", None));
        assert_eq!(parse_address("sftp://a@b@host"), sftp("a@b", "host", None));
        assert_eq!(
            parse_address("sftp://[::1]:2200"),
            sftp("", "::1", Some(2200))
        );
        assert_eq!(parse_address("sftp://fe80::1"), sftp("", "fe80::1", None));
        assert_eq!(parse_address("sftp://"), None);
        assert_eq!(parse_address("sftp:///x"), None);
        assert_eq!(
            parse_address("nas.local/share"),
            Some(Address::System("smb://nas.local/share".into()))
        );
        assert_eq!(
            parse_address("afp://nas.local"),
            Some(Address::System("afp://nas.local".into()))
        );
    }

    #[test]
    fn upsert_replaces_by_identity_and_edit() {
        let mut list = ServerList::default();
        let a = ServerConfig::new("a", "me", None);
        let b = ServerConfig::new("b", "me", None);
        assert!(list.upsert(a.clone(), None).is_empty());
        assert!(list.upsert(b.clone(), None).is_empty());
        // Same identity again: replaced in place, not duplicated.
        let mut a2 = a.clone();
        a2.reconnect_on_launch = true;
        list.upsert(a2.clone(), None);
        assert_eq!(list.servers, vec![a2.clone(), b.clone()]);
        // Editing "a" into "c": the old entry and its password go.
        let c = ServerConfig::new("c", "me", None);
        assert_eq!(
            list.upsert(c.clone(), Some("me@a")),
            vec!["me@a".to_string()]
        );
        assert_eq!(list.servers, vec![c.clone(), b.clone()]);
        // Editing "c" into "b"'s identity: both collapse into one.
        let mut b2 = b.clone();
        b2.name = "B".into();
        list.upsert(b2.clone(), Some("me@c"));
        assert_eq!(list.servers, vec![b2]);
        assert!(list.remove("me@b").is_some());
        assert!(list.remove("me@b").is_none());
    }

    #[test]
    fn history_is_recent_first_without_duplicates() {
        let mut h = Vec::new();
        for i in 0..12 {
            remember_address(&mut h, &format!("smb://{i}"));
        }
        assert_eq!(h.len(), HISTORY_LEN);
        assert_eq!(h[0], "smb://11");
        remember_address(&mut h, "smb://5");
        assert_eq!(h[0], "smb://5");
        assert_eq!(h.iter().filter(|a| *a == "smb://5").count(), 1);
    }

    #[test]
    fn server_list_tolerates_unknown_and_missing_fields() {
        let json = r#"{"servers":[{"host":"h","future":1}],"x":2}"#;
        let list: ServerList = serde_json::from_str(json).unwrap();
        assert_eq!(list.servers[0].host, "h");
        assert!(!list.servers[0].password_auth);
    }
}
