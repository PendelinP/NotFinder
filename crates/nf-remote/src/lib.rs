//! SFTP servers behind the nf-core [`Vfs`](nf_core::vfs::Vfs) trait, spoken
//! through the system's OpenSSH tools (`ssh`, `sftp`), so the user's keys,
//! agent, `~/.ssh/config` aliases and `known_hosts` just work. See
//! docs/specs/24-servers-sftp.md.
//!
//! # Using it from the UI
//!
//! 1. Keep the saved servers as a [`ServerList`] (`servers.json`); the
//!    Quick Connect field is read with [`parse_address`].
//! 2. To open a server, make an [`SftpVfs`] (no I/O) and call
//!    [`SftpVfs::home`] off the main thread: it connects (logging in with
//!    the Keychain password for password servers) and returns the folder a
//!    new tab starts in.
//! 3. Errors come back as `std::io::Error`; those about the server carry a
//!    [`RemoteError`] with a sentence ready for a banner
//!    ([`RemoteError::from_io`]).
//! 4. Passwords: [`keychain`]. The app must call
//!    [`askpass::run_if_requested`] first thing in `main` and pass its own
//!    executable as [`Options::askpass`].
//!
//! Every call blocks; run it on a background thread.

pub mod askpass;
mod command;
mod config;
mod error;
pub mod keychain;
mod local;
mod ls;
mod names;
mod process;
mod quote;
mod session;
mod sftp;
pub mod transfer;
mod walk;

pub use command::Options;
pub use config::{
    parse_address, remember_address, Address, ServerConfig, ServerList, DEFAULT_PORT, HISTORY_LEN,
    RECENT_SHOWN,
};
pub use error::RemoteError;
pub use names::{keep_both_name, name_problem, untitled_name};
pub use sftp::SftpVfs;
