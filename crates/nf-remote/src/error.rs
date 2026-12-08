//! Errors, phrased for the person in front of the screen.
//!
//! Every [`Vfs`](nf_core::vfs::Vfs) call returns `std::io::Error`. Errors
//! about the server carry a [`RemoteError`] inside (get it back with
//! [`RemoteError::from_io`]); its `Display` text is ready for a banner.
//! Local file-system errors (a full disk, an unreadable local file) are
//! passed through unchanged.

use std::io;

/// Something went wrong with a server. `Display` is a complete sentence.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RemoteError {
    #[error("No saved password \u{2014} edit the server to set it.")]
    NoPassword,

    #[error("The server refused the login. Check the username and password.")]
    PasswordRefused,

    #[error(
        "The server refused the login. Check your SSH key or agent, or add the server with a password on the Credentials tab."
    )]
    KeyRefused,

    #[error("The host \u{201c}{host}\u{201d} can't be found.")]
    HostNotFound { host: String },

    #[error("The connection timed out.")]
    TimedOut,

    #[error(
        "The server\u{2019}s host key has changed since the last connection, so NotFinder didn\u{2019}t connect. If the change is expected, remove the server\u{2019}s old line from ~/.ssh/known_hosts."
    )]
    HostKeyChanged,

    #[error("The server doesn\u{2019}t offer SFTP.")]
    NoSftp,

    #[error("Couldn\u{2019}t connect to the server ({detail}).")]
    ConnectFailed { detail: String },

    #[error("The connection to the server was lost. Try again.")]
    ConnectionLost,

    #[error("\u{201c}{name}\u{201d} isn\u{2019}t on the server (any more).")]
    NotFound { name: String },

    #[error("\u{201c}{name}\u{201d} is not a folder.")]
    NotAFolder { name: String },

    #[error(
        "You don\u{2019}t have permission to change or read \u{201c}{name}\u{201d} on the server."
    )]
    PermissionDenied { name: String },

    #[error("An item named \u{201c}{name}\u{201d} already exists there.")]
    AlreadyExists { name: String },

    #[error("\u{201c}{name}\u{201d} can't be used as a name: {reason}")]
    InvalidName { name: String, reason: String },

    #[error("The ssh tools can\u{2019}t be started ({detail}).")]
    ToolsMissing { detail: String },

    /// Anything else: the last line the tool printed.
    #[error("{message}")]
    Other { message: String },
}

impl RemoteError {
    /// The `io::ErrorKind` this error is reported with.
    pub fn kind(&self) -> io::ErrorKind {
        use io::ErrorKind as K;
        match self {
            RemoteError::NoPassword
            | RemoteError::PasswordRefused
            | RemoteError::KeyRefused
            | RemoteError::PermissionDenied { .. } => K::PermissionDenied,
            RemoteError::HostNotFound { .. }
            | RemoteError::HostKeyChanged
            | RemoteError::NoSftp
            | RemoteError::ConnectFailed { .. }
            | RemoteError::ConnectionLost
            | RemoteError::ToolsMissing { .. } => K::NotConnected,
            RemoteError::TimedOut => K::TimedOut,
            RemoteError::NotFound { .. } => K::NotFound,
            RemoteError::NotAFolder { .. } => K::NotADirectory,
            RemoteError::AlreadyExists { .. } => K::AlreadyExists,
            RemoteError::InvalidName { .. } => K::InvalidInput,
            RemoteError::Other { .. } => K::Other,
        }
    }

    /// Whether this is about reaching the server at all (rather than about
    /// one item). The UI reopens Connect to Server for these.
    pub fn is_connection_problem(&self) -> bool {
        self.kind() == io::ErrorKind::NotConnected
            || matches!(
                self,
                RemoteError::NoPassword
                    | RemoteError::PasswordRefused
                    | RemoteError::KeyRefused
                    | RemoteError::TimedOut
            )
    }

    /// The `RemoteError` inside an `io::Error` returned by this crate.
    pub fn from_io(err: &io::Error) -> Option<&RemoteError> {
        err.get_ref()?.downcast_ref::<RemoteError>()
    }

    pub fn into_io(self) -> io::Error {
        io::Error::new(self.kind(), self)
    }
}

impl From<RemoteError> for io::Error {
    fn from(err: RemoteError) -> Self {
        err.into_io()
    }
}

/// The last non-empty line of a tool's error output, without ssh's noise.
pub fn last_line(stderr: &str) -> Option<&str> {
    stderr
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty() && !is_noise(l))
}

/// Lines ssh prints that are never the reason for a failure.
fn is_noise(line: &str) -> bool {
    line.starts_with("Warning: Permanently added")
        || line.starts_with("** ")
        || line.starts_with("Control socket connect")
        || line.starts_with("Connection to ") && line.ends_with(" closed.")
}

/// What went wrong while connecting, from ssh's error output.
pub fn classify_connect(stderr: &str, host: &str, password: bool) -> RemoteError {
    let has = |needle: &str| stderr.contains(needle);
    if has("REMOTE HOST IDENTIFICATION HAS CHANGED") || has("Host key verification failed") {
        RemoteError::HostKeyChanged
    } else if has("Could not resolve hostname") || has("nodename nor servname") {
        RemoteError::HostNotFound {
            host: host.to_string(),
        }
    } else if has("Permission denied") || has("Too many authentication failures") {
        if password {
            RemoteError::PasswordRefused
        } else {
            RemoteError::KeyRefused
        }
    } else if has("timed out") || has("Operation timed out") {
        RemoteError::TimedOut
    } else if has("subsystem request failed") {
        RemoteError::NoSftp
    } else if has("Connection refused") {
        RemoteError::ConnectFailed {
            detail: "the server refused the connection".into(),
        }
    } else if has("No route to host") || has("Network is unreachable") {
        RemoteError::ConnectFailed {
            detail: "the server can\u{2019}t be reached".into(),
        }
    } else {
        RemoteError::ConnectFailed {
            detail: last_line(stderr).unwrap_or("no details").to_string(),
        }
    }
}

/// What went wrong with an sftp command about `path`, from its error
/// output. Connection problems are recognised too, since the master
/// connection can go away at any time.
pub fn classify_sftp(stderr: &str, path: &str, host: &str, password: bool) -> RemoteError {
    if is_connect_failure(stderr) {
        return classify_connect(stderr, host, password);
    }
    let name = nf_core::vfs::file_name(path);
    let name = if name.is_empty() { path } else { name }.to_string();
    let line = last_line(stderr).unwrap_or("");
    let has = |needle: &str| line.contains(needle);
    if has("No such file") || has("not found") || has("Couldn't canonicalize") {
        RemoteError::NotFound { name }
    } else if has("is not a directory") || has("Not a directory") {
        RemoteError::NotAFolder { name }
    } else if has("Permission denied") {
        RemoteError::PermissionDenied { name }
    } else if has("Connection closed")
        || has("Connection reset")
        || has("Broken pipe")
        || has("Timeout, server")
    {
        RemoteError::ConnectionLost
    } else if line.is_empty() {
        RemoteError::Other {
            message: "The server reported an error without details.".into(),
        }
    } else {
        RemoteError::Other {
            message: format!("The server said: {line}"),
        }
    }
}

fn is_connect_failure(stderr: &str) -> bool {
    [
        "Permission denied (",
        "Could not resolve hostname",
        "Host key verification failed",
        "REMOTE HOST IDENTIFICATION",
        "Connection refused",
        "timed out",
        "subsystem request failed",
        "No route to host",
    ]
    .iter()
    .any(|n| stderr.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_errors() {
        let c = |s: &str| classify_connect(s, "example.com", true);
        assert_eq!(
            c("ssh: Could not resolve hostname nope: nodename nor servname provided, or not known\r\nConnection closed"),
            RemoteError::HostNotFound { host: "example.com".into() }
        );
        assert_eq!(
            c("me@h: Permission denied (publickey,password)."),
            RemoteError::PasswordRefused
        );
        assert_eq!(
            classify_connect("Permission denied (publickey).", "h", false),
            RemoteError::KeyRefused
        );
        assert_eq!(
            c("ssh: connect to host h port 22: Operation timed out"),
            RemoteError::TimedOut
        );
        assert_eq!(
            c("@@@@@\n@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nHost key verification failed."),
            RemoteError::HostKeyChanged
        );
        assert_eq!(
            c("subsystem request failed on channel 0"),
            RemoteError::NoSftp
        );
        assert!(matches!(
            c("ssh: connect to host h port 22: Connection refused"),
            RemoteError::ConnectFailed { .. }
        ));
        assert_eq!(
            c("kex_exchange_identification: read: Connection reset by peer\n"),
            RemoteError::ConnectFailed {
                detail: "kex_exchange_identification: read: Connection reset by peer".into()
            }
        );
        assert!(RemoteError::TimedOut.is_connection_problem());
        assert!(!RemoteError::NotFound { name: "x".into() }.is_connection_problem());
    }

    #[test]
    fn sftp_errors() {
        let s = |e: &str| classify_sftp(e, "/srv/www/site", "h", false);
        assert_eq!(
            s("Can't change directory: Couldn't canonicalize: No such file or directory\n"),
            RemoteError::NotFound {
                name: "site".into()
            }
        );
        assert_eq!(
            s("Can't change directory: \"/srv/www/site\" is not a directory"),
            RemoteError::NotAFolder {
                name: "site".into()
            }
        );
        assert_eq!(
            s("remote open(\"/srv/www/site\"): Permission denied"),
            RemoteError::PermissionDenied {
                name: "site".into()
            }
        );
        assert_eq!(
            s("Couldn't rename file \"/a\" to \"/b\": Failure"),
            RemoteError::Other {
                message: "The server said: Couldn't rename file \"/a\" to \"/b\": Failure".into()
            }
        );
        assert_eq!(s("Connection closed\n"), RemoteError::ConnectionLost);
        assert_eq!(
            s("ssh: connect to host 127.0.0.1 port 1: Connection refused\nConnection closed\n"),
            RemoteError::ConnectFailed {
                detail: "the server refused the connection".into()
            }
        );
        assert_eq!(
            s("Control socket connect(/s/x): No such file or directory\nCouldn't read packet: Connection reset by peer\n"),
            RemoteError::ConnectionLost
        );
        assert_eq!(s("Permission denied (publickey)."), RemoteError::KeyRefused);
    }

    #[test]
    fn io_round_trip() {
        let err: io::Error = RemoteError::AlreadyExists { name: "a".into() }.into();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            err.to_string(),
            "An item named \u{201c}a\u{201d} already exists there."
        );
        assert!(matches!(
            RemoteError::from_io(&err),
            Some(RemoteError::AlreadyExists { .. })
        ));
    }

    #[test]
    fn last_lines_skip_noise() {
        let stderr =
            "Warning: Permanently added 'h' (ED25519) to the list of known hosts.\nreal reason\n\n";
        assert_eq!(last_line(stderr), Some("real reason"));
        assert_eq!(last_line("Warning: Permanently added 'h'"), None);
    }
}
