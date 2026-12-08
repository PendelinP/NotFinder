//! Opening a server in a tab (spec 24 "Connecting and browsing").
//!
//! A new tab opens at once, labelled with the server's name and empty
//! while NotFinder connects in the background and asks for the login
//! folder. On success the tab starts there with a one-entry history. On
//! failure the tab closes, the error banner says why, and the Connect to
//! Server dialog reopens for the server so it can be fixed.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use std::sync::{Condvar, Mutex};

use gpui::{App, Context, Entity, Window};
use nf_core::vfs::{Progress, Vfs, VfsEntry, VfsKind};
use nf_remote::{Options, ServerConfig, SftpVfs};

use crate::pane::location::RemoteLocation;
use crate::pane::tab::Tab;
use crate::pane::TabLocation;
use crate::workspace::Workspace;

/// The settings every server connection uses.
pub fn options(cx: &App) -> Options {
    Options {
        use_ssh_config: crate::prefs::prefs(cx).connections.use_ssh_config,
        socket_dir: crate::paths::support_dir().join("ssh"),
        askpass: std::env::current_exe().ok(),
        sftp_server: None,
    }
}

/// Connect to `server` in a new tab of the active pane. A `password` typed
/// in the dialog is stored in the Keychain first. `reopen_dialog`: on
/// failure, show Connect to Server again for this server.
pub fn connect(
    ws: &mut Workspace,
    server: ServerConfig,
    password: Option<String>,
    reopen_dialog: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let name = server.display_name().to_string();
    let vfs = Arc::new(SftpVfs::new(server.clone(), options(cx)));
    let placeholder = Arc::new(Connecting::new(&server));
    let location = TabLocation::Remote(RemoteLocation {
        vfs: placeholder.clone(),
        path: "/".into(),
    });
    ws.open_in_new_tab(location, None, window, cx);
    let tab = ws.active_tab(cx).downgrade();
    let work = vfs.clone();
    let home = cx.background_executor().spawn(async move {
        if let Some(password) = password {
            let identity = work.server().identity();
            nf_remote::keychain::save_password(&identity, &password)?;
        }
        work.home()
    });
    cx.spawn_in(window, async move |ws, cx| {
        let result = home.await;
        placeholder.finish();
        ws.update_in(cx, |ws, window, cx| {
            let tab = tab.upgrade();
            match result {
                Ok(home) => {
                    log::info!("connected to {name}, starting at {home}");
                    super::errors::clear(cx);
                    if let Some(tab) = tab.filter(|t| shows(t, &placeholder, cx)) {
                        let location = TabLocation::Remote(RemoteLocation { vfs, path: home });
                        tab.update(cx, |tab, cx| tab.reset_to(location, cx));
                    }
                }
                Err(err) => {
                    if let Some(tab) = tab.filter(|t| shows(t, &placeholder, cx)) {
                        close_tab(ws, &tab, window, cx);
                    }
                    super::errors::show(cx, &name, &err);
                    if reopen_dialog {
                        crate::dialogs::connect_server::show(ws, Some(server), window, cx);
                    }
                }
            }
        })
        .ok();
    })
    .detach();
}

/// Whether `tab` still shows the placeholder (the user may have navigated
/// elsewhere meanwhile).
fn shows(tab: &Entity<Tab>, placeholder: &Arc<Connecting>, cx: &App) -> bool {
    match tab.read(cx).location() {
        TabLocation::Remote(remote) => {
            let vfs: Arc<dyn Vfs> = placeholder.clone();
            Arc::ptr_eq(&remote.vfs, &vfs)
        }
        _ => false,
    }
}

/// Close `tab` wherever it is; the window's very last tab goes home
/// instead.
fn close_tab(
    ws: &mut Workspace,
    tab: &Entity<Tab>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let position = ws
        .panes()
        .iter()
        .enumerate()
        .find_map(|(p, pane)| pane.read(cx).tabs().position(|t| t == tab).map(|i| (p, i)));
    let Some((pane_ix, tab_ix)) = position else {
        return;
    };
    let only_tab = ws.panes().len() == 1 && ws.panes()[0].read(cx).tab_count() == 1;
    if only_tab {
        let home = TabLocation::local(nf_core::places::home_dir());
        tab.update(cx, |tab, cx| tab.reset_to(home, cx));
    } else {
        ws.close_tab_at(pane_ix, tab_ix, window, cx);
    }
}

/// Servers marked "Reconnect on launch", each in its own new tab of the
/// main window. A failure only shows the banner (no dialog at launch).
pub fn reconnect_on_launch(cx: &mut App) {
    let servers: Vec<ServerConfig> = super::store::servers(cx)
        .servers
        .iter()
        .filter(|s| s.reconnect_on_launch)
        .cloned()
        .collect();
    if servers.is_empty() {
        return;
    }
    let Some(window) = cx
        .windows()
        .into_iter()
        .find_map(|w| w.downcast::<Workspace>())
    else {
        return;
    };
    window
        .update(cx, |ws, window, cx| {
            for server in servers {
                connect(ws, server, None, false, window, cx);
            }
        })
        .ok();
}

/// What a server's tab shows while it connects: an empty folder with the
/// server's name. Its listing waits until the connection is settled, so
/// the tab says "Loading…" meanwhile.
pub struct Connecting {
    name: String,
    url: String,
    done: Mutex<bool>,
    finished: Condvar,
}

/// A listing of the placeholder never waits longer than this.
const LONGEST_WAIT: Duration = Duration::from_secs(40);

impl Connecting {
    pub fn new(server: &ServerConfig) -> Self {
        Connecting {
            name: server.display_name().to_string(),
            url: server.url(),
            done: Mutex::new(false),
            finished: Condvar::new(),
        }
    }

    fn finish(&self) {
        *self.done.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.finished.notify_all();
    }

    fn still_connecting() -> io::Error {
        io::Error::new(
            io::ErrorKind::NotConnected,
            "Still connecting to the server.",
        )
    }
}

impl Vfs for Connecting {
    fn kind(&self) -> VfsKind {
        VfsKind::Sftp
    }

    fn display_name(&self) -> String {
        self.name.clone()
    }

    fn display_url(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    fn list(&self, _path: &str) -> io::Result<Vec<VfsEntry>> {
        let done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self
            .finished
            .wait_timeout_while(done, LONGEST_WAIT, |done| !*done);
        Ok(Vec::new())
    }

    fn stat(&self, _: &str) -> io::Result<VfsEntry> {
        Err(Self::still_connecting())
    }

    fn download(&self, _: &str, _: &Path, _: Progress<'_>) -> io::Result<std::path::PathBuf> {
        Err(Self::still_connecting())
    }

    fn upload(&self, _: &Path, _: &str, _: Progress<'_>) -> io::Result<String> {
        Err(Self::still_connecting())
    }

    fn create_dir(&self, _: &str, _: &str) -> io::Result<String> {
        Err(Self::still_connecting())
    }

    fn create_file(&self, _: &str, _: &str) -> io::Result<String> {
        Err(Self::still_connecting())
    }

    fn rename(&self, _: &str, _: &str) -> io::Result<String> {
        Err(Self::still_connecting())
    }

    fn delete(&self, _: &str) -> io::Result<()> {
        Err(Self::still_connecting())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_waits_for_the_connection() {
        let server = ServerConfig::new("example.com", "me", None);
        let placeholder = Arc::new(Connecting::new(&server));
        assert_eq!(placeholder.display_name(), "example.com");
        assert_eq!(placeholder.display_url("/"), "sftp://me@example.com/");
        let waiting = placeholder.clone();
        let listing = std::thread::spawn(move || waiting.list("/"));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!listing.is_finished());
        placeholder.finish();
        assert_eq!(listing.join().unwrap().unwrap(), Vec::new());
        // Once settled, listings return at once.
        assert!(placeholder.list("/").unwrap().is_empty());
    }
}
