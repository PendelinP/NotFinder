//! Computers on the local network (docs/specs/40-extended-features.md
//! F34): what the sidebar's Network section lists.
//!
//! Two sources, each on its own thread:
//! * `bonjour.rs`: Bonjour (DNS-SD) for Macs with file sharing or remote
//!   login, NAS drives and Linux machines (`_smb._tcp`, `_sftp-ssh._tcp`,
//!   `_ssh._tcp`, and `_device-info._tcp` for the model, hence the icon).
//! * `wsd.rs`: WS-Discovery for Windows PCs, which don't use Bonjour.
//!
//! Both report [`Event`]s; [`Table`] (`hosts.rs`, pure) folds them into
//! one [`Host`] per computer. `address.rs` (pure) builds the `smb://` and
//! `sftp://` addresses and tells which mounted shares belong to a host;
//! `xml.rs` is the small SOAP reader WS-Discovery needs.
//!
//! ```ignore
//! let discovery = Discovery::start(|event| sender.send(event).ok());
//! // … feed the events into a Table, show table.hosts() …
//! drop(discovery); // stops both threads within half a second
//! ```

pub mod address;
mod bonjour;
pub mod hosts;
pub mod wsd;
mod xml;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub use address::{copy_address, is_host_server, is_url_share, mount_server, sftp_url, smb_url};
pub use hosts::{Event, Host, HostKind, Service, Table};

/// Receives events on the browser threads.
pub(crate) type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// Running discovery. Dropping it stops the browsers.
pub struct Discovery {
    stop: Arc<AtomicBool>,
}

impl Discovery {
    /// Start browsing. `on_event` is called on the browser threads.
    pub fn start(on_event: impl Fn(Event) + Send + Sync + 'static) -> Discovery {
        let stop = Arc::new(AtomicBool::new(false));
        let sink: Sink = Arc::new(on_event);
        bonjour::spawn(sink.clone(), stop.clone());
        wsd::spawn(sink, stop.clone());
        Discovery { stop }
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// This Mac's host name up to the first dot ("Annas-Air" of
/// "Annas-Air.local"), so it can leave itself out of the list.
pub fn own_host_label() -> Option<String> {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is writable for its whole length.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
    if rc != 0 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = String::from_utf8_lossy(&buf[..end]);
    let label = hosts::label(&name).trim();
    (!label.is_empty() && !label.eq_ignore_ascii_case("localhost")).then(|| label.to_string())
}
