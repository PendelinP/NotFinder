//! Computers on the local network (docs/specs/40-extended-features.md
//! F34): the discovery behind the sidebar's Network section, and what its
//! rows and menus do.
//!
//! Files:
//! * `mod.rs`: the [`Network`] model (whether discovery runs, what it
//!   found, the section's [`Status`]) and the command handlers
//! * `open.rs`: opening a computer (mounting its shares with macOS's own
//!   dialogs, or SFTP), Connect As…, Copy Address, Add to Servers, and
//!   mounting Connect to Server's addresses
//! * `menu.rs`: a computer's right-click menu
//!
//! Discovery itself (Bonjour, WS-Discovery, merging) is `nf_discovery`;
//! the section is `sidebar/network.rs`.

pub mod menu;
mod open;

use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{prelude::*, App, Context, Div, Entity, Global, Stateful, Task};
use nf_discovery::{Discovery, Event, Host, Table};

use crate::actions::network as act;
use crate::workspace::Workspace;

/// How long "Searching…" shows before "No computers found".
const SEARCHING: Duration = Duration::from_secs(4);
/// While macOS refuses, discovery restarts this often (so allowing it in
/// System Settings takes effect without a relaunch).
const DENIED_RETRY: Duration = Duration::from_secs(15);

/// System Settings › Privacy & Security › Local Network.
const LOCAL_NETWORK_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork";

/// What the Network section shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// "Show computers on the network" is off: no section at all.
    Off,
    /// Not searched yet: the Find Computers… row.
    NotStarted,
    /// Searching, nothing found yet.
    Searching,
    /// macOS doesn't allow NotFinder on the local network.
    Denied,
    /// Searching; the hosts are listed ("No computers found" when none).
    Ready,
}

/// Discovery's state for the whole app (one per process).
pub struct Network {
    table: Table,
    hosts: Vec<Host>,
    discovery: Option<Discovery>,
    started_at: Option<Instant>,
    _receive: Option<Task<()>>,
    _timer: Option<Task<()>>,
}

struct NetworkGlobal(Entity<Network>);

impl Global for NetworkGlobal {}

/// Create the model; discovery starts once the prefs ask for it.
pub fn init(cx: &mut App) {
    let network = cx.new(Network::new);
    cx.set_global(NetworkGlobal(network));
}

/// The app's network model.
pub fn model(cx: &App) -> Entity<Network> {
    cx.global::<NetworkGlobal>().0.clone()
}

impl Network {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<crate::prefs::PrefsGlobal>(|this, cx| this.apply_prefs(cx))
            .detach();
        let mut network = Network {
            table: Table::default(),
            hosts: Vec::new(),
            discovery: None,
            started_at: None,
            _receive: None,
            _timer: None,
        };
        network.apply_prefs(cx);
        network
    }

    /// Discovery runs while the section is on and the user has asked
    /// for it once.
    fn apply_prefs(&mut self, cx: &mut Context<Self>) {
        let sidebar = &crate::prefs::prefs(cx).sidebar;
        let wanted = sidebar.network && sidebar.find_computers;
        match (wanted, self.discovery.is_some()) {
            (true, false) => self.start(cx),
            (false, true) => self.stop(cx),
            _ => {}
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let (sender, mut events) = futures::channel::mpsc::unbounded::<Event>();
        self.discovery = Some(Discovery::start(move |event| {
            sender.unbounded_send(event).ok();
        }));
        self.table = Table::new(nf_discovery::own_host_label());
        self.hosts.clear();
        self.started_at = Some(Instant::now());
        log::info!("network: looking for computers");
        self._receive = Some(cx.spawn(async move |this, cx| {
            while let Some(first) = events.next().await {
                let mut batch = vec![first];
                while let Ok(event) = events.try_recv() {
                    batch.push(event);
                }
                if this.update(cx, |this, cx| this.apply(batch, cx)).is_err() {
                    break;
                }
            }
        }));
        self._timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCHING).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
            loop {
                cx.background_executor().timer(DENIED_RETRY).await;
                let retry = this.update(cx, |this, cx| {
                    if this.table.denied() {
                        log::info!("network: local network access is off, trying again");
                        this.stop(cx);
                        this.start(cx);
                        true
                    } else {
                        false
                    }
                });
                // A restart brings its own timer.
                if retry.unwrap_or(true) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.discovery = None;
        self._receive = None;
        self._timer = None;
        self.started_at = None;
        self.hosts.clear();
        cx.notify();
    }

    fn apply(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        let mut changed = false;
        for event in events {
            log::debug!("network: {event:?}");
            changed |= self.table.apply(event);
        }
        if changed {
            let hosts = self.table.hosts();
            if hosts != self.hosts {
                log::info!(
                    "network: {} computer(s): {}",
                    hosts.len(),
                    hosts
                        .iter()
                        .map(|h| h.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                self.hosts = hosts;
            }
            cx.notify();
        }
    }

    /// What the section shows now.
    pub fn status(&self, cx: &App) -> Status {
        let sidebar = &crate::prefs::prefs(cx).sidebar;
        if !sidebar.network {
            Status::Off
        } else if !sidebar.find_computers {
            Status::NotStarted
        } else if !self.hosts.is_empty() {
            Status::Ready
        } else if self.table.denied() {
            Status::Denied
        } else if self.started_at.is_some_and(|t| t.elapsed() < SEARCHING) {
            Status::Searching
        } else {
            Status::Ready
        }
    }

    /// The computers found, sorted by name.
    pub fn hosts(&self) -> &[Host] {
        &self.hosts
    }

    pub fn host(&self, id: &str) -> Option<&Host> {
        self.hosts.iter().find(|h| h.id == id)
    }
}

/// The computer `id`, if it is still on the network.
pub fn host(cx: &App, id: &str) -> Option<Host> {
    model(cx).read(cx).host(id).cloned()
}

/// Workspace handlers for the network commands.
pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(|_: &act::FindComputers, _, cx| {
            crate::prefs::update(cx, |p| {
                p.sidebar.network = true;
                p.sidebar.find_computers = true;
            });
        })
        .on_action(|_: &act::OpenLocalNetworkSettings, _, cx| {
            cx.open_url(LOCAL_NETWORK_SETTINGS);
        })
        .on_action(
            cx.listener(|ws, a: &act::OpenComputer, window, cx| open::open(ws, &a.id, window, cx)),
        )
        .on_action(
            cx.listener(|_, a: &act::ConnectAs, window, cx| open::connect_as(&a.id, window, cx)),
        )
        .on_action(cx.listener(|ws, a: &act::OpenOverSftp, window, cx| {
            open::open_over_sftp(ws, &a.id, window, cx)
        }))
        .on_action(|a: &act::CopyAddress, _, cx| open::copy_address(&a.id, cx))
        .on_action(|a: &act::AddToServers, _, cx| open::add_to_servers(&a.id, cx))
        .on_action(cx.listener(|_, a: &act::MountAddress, window, cx| {
            open::mount_address(&a.url, window, cx)
        }))
}
