//! Opening a computer from the Network section (spec 40 F34 "Opening a
//! computer") and mounting Connect to Server's addresses (spec 24).
//!
//! A computer that shares files is mounted with NetFS: macOS shows its
//! own sign-in dialog and, since the address names no share, its list of
//! shares. The first mounted share opens in the active tab; all of them
//! appear under Servers. A share of the computer that is mounted already
//! opens directly. A computer that only offers SSH opens as a server tab
//! (spec 24) without being saved.

use std::path::PathBuf;

use gpui::{App, Context, SharedString, Window};
use nf_discovery::Host;
use nf_i18n::{tf, tr};
use nf_macos::netfs::{self, Mounted};
use nf_remote::ServerConfig;

use crate::pane::TabLocation;
use crate::sidebar::SidebarEvent;
use crate::workspace::Workspace;

/// The row's click and the menu's Open.
pub fn open(ws: &mut Workspace, id: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(host) = present(id, cx) else {
        return;
    };
    if host.has_smb() {
        open_shares(host, false, window, cx);
    } else if host.has_ssh() {
        open_sftp(ws, &host, window, cx);
    }
}

/// Connect As…: macOS's sign-in dialog even when a share is mounted.
pub fn connect_as(id: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    if let Some(host) = present(id, cx).filter(Host::has_smb) {
        open_shares(host, true, window, cx);
    }
}

pub fn open_over_sftp(
    ws: &mut Workspace,
    id: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if let Some(host) = present(id, cx).filter(Host::has_ssh) {
        open_sftp(ws, &host, window, cx);
    }
}

pub fn copy_address(id: &str, cx: &mut App) {
    if let Some(host) = present(id, cx) {
        nf_macos::pasteboard::write_text(&nf_discovery::copy_address(&host));
        crate::notices::show(cx, tr("Address copied"));
    }
}

pub fn add_to_servers(id: &str, cx: &mut App) {
    if let Some(host) = present(id, cx).filter(Host::has_ssh) {
        let server = server_for(&host);
        crate::remote::save_server(cx, server, None);
        crate::notices::show(cx, tf!("Added \u{201c}{}\u{201d} to Servers", host.name));
    }
}

/// Connect to Server's `smb://`, `afp://`, `ftp://` … addresses.
pub fn mount_address(url: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    mount_and_open(url.to_string(), label_of(url), None, false, window, cx);
}

/// The computer `id`, or a notice that it left the network.
fn present(id: &str, cx: &mut App) -> Option<Host> {
    let host = super::host(cx, id);
    if host.is_none() {
        crate::notices::show(
            cx,
            tr("That computer isn\u{2019}t on the network any more."),
        );
    }
    host
}

/// The server entry an SSH computer is opened (or saved) as.
pub fn server_for(host: &Host) -> ServerConfig {
    let port = host.ssh_port.filter(|&p| p != 22);
    let mut server = ServerConfig::new(host.address.clone(), "", port);
    server.name = host.name.clone();
    server
}

fn open_sftp(ws: &mut Workspace, host: &Host, window: &mut Window, cx: &mut Context<Workspace>) {
    // On failure the Connect to Server dialog opens for it, so a user
    // name or password can be added.
    crate::remote::connect(ws, server_for(host), None, true, window, cx);
}

fn open_shares(host: Host, sign_in_again: bool, window: &mut Window, cx: &mut Context<Workspace>) {
    let url = nf_discovery::smb_url(&host);
    let name = host.name.clone();
    mount_and_open(url, name, Some(host), sign_in_again, window, cx);
}

/// Mount `url` and open the (first) share in the active tab. `host`, when
/// known, lets an already mounted share of it open without NetFS. A share
/// that macOS says is mounted already opens too.
fn mount_and_open(
    url: String,
    name: String,
    host: Option<Host>,
    sign_in_again: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let notice =
        crate::notices::show_sticky(cx, tf!("Connecting to \u{201c}{name}\u{201d}\u{2026}"));
    cx.spawn_in(window, async move |ws, cx| {
        let mounted_host = host.clone().filter(|_| !sign_in_again);
        let existing = cx
            .background_executor()
            .spawn(async move { mounted_host.and_then(|h| mounted_share(&h)) })
            .await;
        let outcome = match existing {
            Some(path) => Mounted::At(vec![path]),
            None => mount_on_thread(url.clone(), sign_in_again).await,
        };
        // macOS mounts a share only once: open the mounted one instead.
        let outcome = match outcome {
            Mounted::AlreadyMounted => cx
                .background_executor()
                .spawn(async move {
                    match host {
                        Some(host) => mounted_share(&host),
                        None => first_mounted(|source| nf_discovery::is_url_share(&url, source)),
                    }
                })
                .await
                .map(|path| Mounted::At(vec![path]))
                .unwrap_or(Mounted::AlreadyMounted),
            outcome => outcome,
        };
        ws.update_in(cx, |ws, window, cx| {
            crate::notices::clear(cx, notice);
            finish(ws, &name, outcome, window, cx);
        })
        .ok();
    })
    .detach();
}

/// Run NetFS on a thread of its own: it blocks while macOS's dialogs are
/// up, which may be minutes.
async fn mount_on_thread(url: String, sign_in_again: bool) -> Mounted {
    let (sender, receiver) = futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("nf-mount".into())
        .spawn(move || {
            log::info!("network: mounting {url}");
            sender.send(netfs::mount(&url, sign_in_again)).ok();
        });
    if spawned.is_err() {
        return Mounted::Failed(libc::EAGAIN);
    }
    receiver.await.unwrap_or(Mounted::Failed(libc::EIO))
}

fn finish(
    ws: &mut Workspace,
    name: &str,
    outcome: Mounted,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    log::info!("network: mounting {name}: {outcome:?}");
    match outcome {
        Mounted::At(paths) => {
            ws.sidebar().update(cx, |s, cx| s.rescan_places(cx));
            if let Some(first) = paths.into_iter().next() {
                let location = TabLocation::Local(first);
                ws.sidebar()
                    .update(cx, |_, cx| cx.emit(SidebarEvent::Navigate(location)));
                ws.active_pane().read(cx).focus_active(window, cx);
            }
        }
        Mounted::AlreadyMounted => {
            crate::notices::show(cx, tf!("\u{201c}{name}\u{201d} is connected already."))
        }
        Mounted::Cancelled => {}
        Mounted::Failed(code) => {
            let text = SharedString::from(tf!(
                "Couldn\u{2019}t connect to \u{201c}{name}\u{201d}: {}",
                netfs::error_text(code)
            ));
            crate::notices::show_error(cx, text);
        }
    }
}

/// The first mounted share (by name) that comes from `host`. Blocks.
fn mounted_share(host: &Host) -> Option<PathBuf> {
    first_mounted(|source| {
        nf_discovery::mount_server(source)
            .is_some_and(|server| nf_discovery::is_host_server(host, &server))
    })
}

/// The first mounted volume (by name) whose mount source passes
/// `belongs`. Blocks.
fn first_mounted(belongs: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut shares: Vec<PathBuf> = nf_core::volumes::list_volumes()
        .into_iter()
        .filter(|v| !v.is_boot)
        .filter(|v| nf_core::volumes::mount_source(&v.path).is_some_and(|s| belongs(&s)))
        .map(|v| v.path)
        .collect();
    shares.sort();
    shares.into_iter().next()
}

/// A name for the notices about `url`: its host ("nas" of
/// "smb://anna@nas/Photos").
fn label_of(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let authority = rest.split('/').next().unwrap_or(rest);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    if host.is_empty() {
        url.to_string()
    } else {
        host.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_discovery::HostKind;

    #[test]
    fn labels_name_the_server() {
        assert_eq!(label_of("smb://anna@nas.local/Photos"), "nas.local");
        assert_eq!(label_of("afp://mac"), "mac");
        assert_eq!(label_of("ftp://"), "ftp://");
    }

    #[test]
    fn ssh_computers_become_unsaved_servers() {
        let host = Host {
            id: "bonjour:raspberrypi.local".into(),
            name: "raspberrypi".into(),
            address: "raspberrypi.local".into(),
            smb_port: None,
            ssh_port: Some(22),
            model: None,
            kind: HostKind::Bonjour,
        };
        let server = server_for(&host);
        assert_eq!(server.host, "raspberrypi.local");
        assert_eq!(server.user, "");
        assert_eq!(server.port, None);
        assert_eq!(server.display_name(), "raspberrypi");
        let odd = Host {
            ssh_port: Some(2222),
            ..host
        };
        assert_eq!(server_for(&odd).port, Some(2222));
    }
}
