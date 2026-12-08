//! The saved SFTP servers (`servers.json`) and the Connect to Server
//! history (`connect_history.json`) in the support folder. Neither ever
//! holds a password: those live in the Keychain (`nf_remote::keychain`).

use std::path::PathBuf;

use gpui::{App, Global};
use nf_remote::{ServerConfig, ServerList};
use serde::{Deserialize, Serialize};

pub struct Servers {
    pub list: ServerList,
    pub history: History,
}

impl Global for Servers {}

/// Addresses handed to macOS, most recent first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub addresses: Vec<String>,
}

fn servers_file() -> PathBuf {
    crate::paths::support_dir().join("servers.json")
}

fn history_file() -> PathBuf {
    crate::paths::support_dir().join("connect_history.json")
}

/// Load both files (small; read once at startup).
pub fn init(cx: &mut App) {
    let list: ServerList = crate::paths::read_json(&servers_file()).unwrap_or_default();
    let history: History = crate::paths::read_json(&history_file()).unwrap_or_default();
    cx.set_global(Servers { list, history });
}

pub fn servers(cx: &App) -> &ServerList {
    &cx.global::<Servers>().list
}

pub fn find(cx: &App, identity: &str) -> Option<ServerConfig> {
    servers(cx).find(identity).cloned()
}

/// The last addresses handed to macOS, for the dialog's Recent list.
pub fn recent(cx: &App) -> Vec<String> {
    cx.global::<Servers>()
        .history
        .addresses
        .iter()
        .take(nf_remote::RECENT_SHOWN)
        .cloned()
        .collect()
}

/// Change the saved servers: saves `servers.json` in the background and
/// refreshes the sidebar rows and Settings.
pub fn update<R>(cx: &mut App, change: impl FnOnce(&mut ServerList) -> R) -> R {
    let mut list = servers(cx).clone();
    let result = change(&mut list);
    if &list != servers(cx) {
        cx.global_mut::<Servers>().list = list.clone();
        save(servers_file(), list, cx);
        super::servers::refresh_rows(cx);
    }
    result
}

/// Record an address handed to macOS.
pub fn remember(cx: &mut App, address: &str) {
    let history = &mut cx.global_mut::<Servers>().history;
    nf_remote::remember_address(&mut history.addresses, address);
    let history = history.clone();
    save(history_file(), history, cx);
}

/// Save `server` (replacing the entry `replacing` when editing) and drop
/// the Keychain passwords the edit made stale.
pub fn save_server(cx: &mut App, server: ServerConfig, replacing: Option<&str>) {
    let stale = update(cx, |list| list.upsert(server, replacing));
    forget_passwords(stale, cx);
}

/// Remove a server and its Keychain password.
pub fn remove_server(cx: &mut App, identity: &str) {
    if update(cx, |list| list.remove(identity)).is_some() {
        forget_passwords(vec![identity.to_string()], cx);
    }
}

fn forget_passwords(identities: Vec<String>, cx: &App) {
    if identities.is_empty() {
        return;
    }
    cx.background_executor()
        .spawn(async move {
            for identity in identities {
                if let Err(e) = nf_remote::keychain::delete_password(&identity) {
                    log::warn!("can't remove the password of {identity}: {e}");
                }
            }
        })
        .detach();
}

fn save<T: Serialize + Send + 'static>(path: PathBuf, value: T, cx: &App) {
    cx.background_executor()
        .spawn(async move {
            let result = serde_json::to_vec_pretty(&value)
                .map_err(std::io::Error::other)
                .and_then(|json| crate::paths::write_atomic(&path, &json));
            if let Err(e) = result {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
}
