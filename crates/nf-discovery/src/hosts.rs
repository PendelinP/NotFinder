//! One row per computer: merging what Bonjour and WS-Discovery announce
//! (spec 40 F34 "What is listed"). Pure.
//!
//! Bonjour announces services, not computers: a Mac with file sharing and
//! remote login shows up as `_smb._tcp`, `_sftp-ssh._tcp`, `_ssh._tcp` and
//! `_device-info._tcp` instances that all resolve to the same host name.
//! [`Table`] collects those announcements and [`Table::hosts`] folds them
//! into one [`Host`] per host name. Computers found by WS-Discovery
//! (Windows PCs, Samba servers running wsdd) are added unless Bonjour
//! already lists a computer of the same name.

use std::collections::{BTreeMap, HashMap, HashSet};

/// A Bonjour service type NotFinder browses for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Service {
    /// `_smb._tcp`: file sharing over SMB.
    Smb,
    /// `_sftp-ssh._tcp`: SFTP.
    Sftp,
    /// `_ssh._tcp`: remote login (SFTP works over it too).
    Ssh,
    /// `_device-info._tcp`: the model code, for the icon.
    DeviceInfo,
}

impl Service {
    pub const ALL: [Service; 4] = [
        Service::Smb,
        Service::Sftp,
        Service::Ssh,
        Service::DeviceInfo,
    ];

    /// The DNS-SD service type, as Bonjour browses for it.
    pub fn type_name(self) -> &'static str {
        match self {
            Service::Smb => "_smb._tcp",
            Service::Sftp => "_sftp-ssh._tcp",
            Service::Ssh => "_ssh._tcp",
            Service::DeviceInfo => "_device-info._tcp",
        }
    }
}

/// What the browsers report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A Bonjour service instance was resolved: `instance` is its name
    /// ("Anna’s MacBook Air"), `host` the host it runs on
    /// ("Annas-MacBook-Air.local", no trailing dot).
    ServiceUp {
        service: Service,
        instance: String,
        host: String,
        port: u16,
        txt: Vec<(String, String)>,
    },
    /// The instance left the network (on every interface).
    ServiceDown { service: Service, instance: String },
    /// WS-Discovery found a computer: `endpoint` is its stable id, `name`
    /// its computer name, `address` the IP address it answered from.
    ComputerUp {
        endpoint: String,
        name: String,
        address: String,
    },
    /// A WS-Discovery computer stopped answering.
    ComputerDown { endpoint: String },
    /// macOS doesn't allow NotFinder to look at the local network
    /// (System Settings › Privacy & Security › Local Network).
    Denied,
}

/// How a computer was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    /// Announced over Bonjour: Macs, NAS drives, Linux machines.
    Bonjour,
    /// Found by WS-Discovery only: Windows PCs.
    Windows,
}

/// One computer on the local network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    /// Stable while the computer is on the network: `bonjour:<host name>`
    /// or `wsd:<endpoint>`.
    pub id: String,
    /// What the sidebar shows.
    pub name: String,
    /// Where to connect: a host name ("NAS.local") or an IP address.
    pub address: String,
    /// File sharing (SMB) and its port.
    pub smb_port: Option<u16>,
    /// SFTP / SSH and its port.
    pub ssh_port: Option<u16>,
    /// The model code from `_device-info._tcp` ("MacBookAir10,1", "Xserve").
    pub model: Option<String>,
    pub kind: HostKind,
}

impl Host {
    pub fn has_smb(&self) -> bool {
        self.smb_port.is_some()
    }

    pub fn has_ssh(&self) -> bool {
        self.ssh_port.is_some()
    }

    /// "SMB", "SFTP" or "SMB, SFTP", for the tooltip.
    pub fn services_text(&self) -> String {
        let mut parts = Vec::new();
        if self.has_smb() {
            parts.push("SMB");
        }
        if self.has_ssh() {
            parts.push("SFTP");
        }
        parts.join(", ")
    }
}

/// The SMB port, which needs no `:port` in an address.
pub const SMB_PORT: u16 = 445;

/// A resolved Bonjour instance.
#[derive(Clone, Debug)]
struct Announced {
    instance: String,
    host: String,
    port: u16,
    model: Option<String>,
}

/// A computer WS-Discovery found.
#[derive(Clone, Debug)]
struct Computer {
    name: String,
    address: String,
}

/// Everything announced so far. Feed it [`Event`]s, read [`Table::hosts`].
#[derive(Debug, Default)]
pub struct Table {
    /// By service and lowercased instance name.
    bonjour: HashMap<(Service, String), Announced>,
    /// By endpoint, sorted so the result doesn't depend on arrival order.
    computers: BTreeMap<String, Computer>,
    /// This Mac's host label, lowercased: it isn't listed.
    own_label: Option<String>,
    denied: bool,
}

impl Table {
    /// `own_host_label`: this Mac's host name (first label), which is left
    /// out of the list.
    pub fn new(own_host_label: Option<String>) -> Self {
        Table {
            own_label: own_host_label.map(|l| l.to_lowercase()),
            ..Table::default()
        }
    }

    /// Apply one event. Returns whether [`Table::hosts`] or
    /// [`Table::denied`] may have changed.
    pub fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::ServiceUp {
                service,
                instance,
                host,
                port,
                txt,
            } => {
                self.denied = false;
                let model = (service == Service::DeviceInfo)
                    .then(|| txt_value(&txt, "model"))
                    .flatten();
                let key = (service, instance.to_lowercase());
                let announced = Announced {
                    instance,
                    host: trim_host(&host).to_string(),
                    port,
                    model,
                };
                self.bonjour.insert(key, announced);
                true
            }
            Event::ServiceDown { service, instance } => self
                .bonjour
                .remove(&(service, instance.to_lowercase()))
                .is_some(),
            Event::ComputerUp {
                endpoint,
                name,
                address,
            } => {
                self.denied = false;
                self.computers.insert(endpoint, Computer { name, address });
                true
            }
            Event::ComputerDown { endpoint } => self.computers.remove(&endpoint).is_some(),
            Event::Denied => !std::mem::replace(&mut self.denied, true),
        }
    }

    /// macOS refused to browse and nothing was found.
    pub fn denied(&self) -> bool {
        self.denied && self.bonjour.is_empty() && self.computers.is_empty()
    }

    /// One host per computer, sorted by name (case-insensitively).
    /// Computers that offer neither file sharing nor SSH are left out.
    pub fn hosts(&self) -> Vec<Host> {
        let mut builds: BTreeMap<String, Build> = BTreeMap::new();
        for ((service, _), announced) in &self.bonjour {
            let key = announced.host.to_lowercase();
            let build = builds.entry(key).or_default();
            build.address = announced.host.clone();
            let named = Some((announced.instance.clone(), announced.port));
            match service {
                Service::Smb => build.smb = named,
                Service::Sftp => build.sftp = named,
                Service::Ssh => build.ssh = named,
                Service::DeviceInfo => build.model = announced.model.clone(),
            }
        }
        let mut hosts: Vec<Host> = builds
            .into_iter()
            .filter(|(key, _)| self.own_label.as_deref() != Some(label(key)))
            .filter_map(|(key, build)| build.into_host(key))
            .collect();
        let taken: HashSet<String> = hosts
            .iter()
            .flat_map(|h| [h.name.to_lowercase(), label(&h.address).to_lowercase()])
            .collect();
        for (endpoint, computer) in &self.computers {
            let lower = computer.name.to_lowercase();
            if taken.contains(&lower) || self.own_label.as_deref() == Some(lower.as_str()) {
                continue;
            }
            hosts.push(Host {
                id: format!("wsd:{endpoint}"),
                name: computer.name.clone(),
                address: computer.address.clone(),
                smb_port: Some(SMB_PORT),
                ssh_port: None,
                model: None,
                kind: HostKind::Windows,
            });
        }
        hosts.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        hosts
    }
}

/// The Bonjour services of one host name, while merging.
#[derive(Default)]
struct Build {
    address: String,
    /// (instance name, port) of each service.
    smb: Option<(String, u16)>,
    sftp: Option<(String, u16)>,
    ssh: Option<(String, u16)>,
    model: Option<String>,
}

impl Build {
    fn into_host(self, key: String) -> Option<Host> {
        // SFTP's own announcement wins over plain SSH (same server, but
        // its port is the one for file transfer).
        let ssh = self.sftp.or(self.ssh);
        let name = self
            .smb
            .as_ref()
            .or(ssh.as_ref())
            .map(|(instance, _)| instance.clone())?;
        Some(Host {
            id: format!("bonjour:{key}"),
            name,
            address: self.address,
            smb_port: self.smb.map(|(_, port)| port),
            ssh_port: ssh.map(|(_, port)| port),
            model: self.model,
            kind: HostKind::Bonjour,
        })
    }
}

/// A host name without the trailing dot of a fully qualified name.
pub fn trim_host(host: &str) -> &str {
    host.strip_suffix('.').unwrap_or(host)
}

/// The first label of a host name ("nas" of "nas.local"); an IP address
/// stays whole.
pub fn label(host: &str) -> &str {
    if host.parse::<std::net::IpAddr>().is_ok() {
        return host;
    }
    host.split('.').next().unwrap_or(host)
}

/// The value of `key` in a TXT record (keys compare case-insensitively).
pub fn txt_value(txt: &[(String, String)], key: &str) -> Option<String> {
    txt.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(service: Service, instance: &str, host: &str, port: u16) -> Event {
        Event::ServiceUp {
            service,
            instance: instance.into(),
            host: host.into(),
            port,
            txt: Vec::new(),
        }
    }

    fn model(instance: &str, host: &str, model: &str) -> Event {
        Event::ServiceUp {
            service: Service::DeviceInfo,
            instance: instance.into(),
            host: host.into(),
            port: 0,
            txt: vec![("model".into(), model.into())],
        }
    }

    fn computer(endpoint: &str, name: &str, address: &str) -> Event {
        Event::ComputerUp {
            endpoint: endpoint.into(),
            name: name.into(),
            address: address.into(),
        }
    }

    #[test]
    fn services_of_one_host_make_one_row() {
        let mut table = Table::new(None);
        table.apply(up(
            Service::Smb,
            "Anna’s MacBook Air",
            "Annas-Air.local.",
            445,
        ));
        table.apply(up(
            Service::Ssh,
            "Anna’s MacBook Air",
            "Annas-Air.local.",
            22,
        ));
        table.apply(model(
            "Anna’s MacBook Air",
            "Annas-Air.local.",
            "MacBookAir10,1",
        ));
        let hosts = table.hosts();
        assert_eq!(hosts.len(), 1);
        let host = &hosts[0];
        assert_eq!(host.name, "Anna’s MacBook Air");
        assert_eq!(host.address, "Annas-Air.local");
        assert_eq!(host.id, "bonjour:annas-air.local");
        assert_eq!(host.smb_port, Some(445));
        assert_eq!(host.ssh_port, Some(22));
        assert_eq!(host.model.as_deref(), Some("MacBookAir10,1"));
        assert_eq!(host.services_text(), "SMB, SFTP");
        assert_eq!(host.kind, HostKind::Bonjour);
    }

    #[test]
    fn sftp_port_wins_over_ssh() {
        let mut table = Table::new(None);
        table.apply(up(Service::Ssh, "pi", "raspberrypi.local", 22));
        table.apply(up(Service::Sftp, "pi", "raspberrypi.local", 2222));
        assert_eq!(table.hosts()[0].ssh_port, Some(2222));
    }

    #[test]
    fn the_smb_name_wins_over_the_ssh_name() {
        let mut table = Table::new(None);
        table.apply(up(Service::Ssh, "studio", "studio.local", 22));
        table.apply(up(Service::Smb, "Studio Mac", "studio.local", 445));
        assert_eq!(table.hosts()[0].name, "Studio Mac");
    }

    #[test]
    fn device_info_alone_is_not_listed() {
        let mut table = Table::new(None);
        table.apply(model("Printer", "printer.local", "Xserve"));
        assert!(table.hosts().is_empty());
    }

    #[test]
    fn this_mac_is_left_out() {
        let mut table = Table::new(Some("My-Mac".into()));
        table.apply(up(Service::Smb, "My Mac", "my-mac.local.", 445));
        table.apply(up(Service::Smb, "NAS", "nas.local.", 445));
        let names: Vec<_> = table.hosts().into_iter().map(|h| h.name).collect();
        assert_eq!(names, ["NAS"]);
    }

    #[test]
    fn a_service_going_down_removes_it() {
        let mut table = Table::new(None);
        table.apply(up(Service::Smb, "NAS", "nas.local", 445));
        table.apply(up(Service::Ssh, "NAS", "nas.local", 22));
        assert!(table.apply(Event::ServiceDown {
            service: Service::Smb,
            instance: "nas".into(),
        }));
        let hosts = table.hosts();
        assert_eq!(hosts[0].smb_port, None);
        assert_eq!(hosts[0].ssh_port, Some(22));
        table.apply(Event::ServiceDown {
            service: Service::Ssh,
            instance: "NAS".into(),
        });
        assert!(table.hosts().is_empty());
    }

    #[test]
    fn windows_pcs_are_added_unless_bonjour_has_them() {
        let mut table = Table::new(None);
        table.apply(up(Service::Smb, "NAS_Pendelin", "NAS_Pendelin.local.", 445));
        table.apply(computer("urn:uuid:1", "NAS_PENDELIN", "192.168.0.99"));
        table.apply(computer("urn:uuid:2", "DESKTOP-4KQ", "192.168.0.20"));
        let hosts = table.hosts();
        assert_eq!(hosts.len(), 2);
        let pc = hosts.iter().find(|h| h.kind == HostKind::Windows).unwrap();
        assert_eq!(pc.name, "DESKTOP-4KQ");
        assert_eq!(pc.address, "192.168.0.20");
        assert_eq!(pc.id, "wsd:urn:uuid:2");
        assert_eq!(pc.smb_port, Some(SMB_PORT));
        assert!(!pc.has_ssh());
        assert!(table.apply(Event::ComputerDown {
            endpoint: "urn:uuid:2".into()
        }));
        assert_eq!(table.hosts().len(), 1);
    }

    #[test]
    fn hosts_are_sorted_by_name() {
        let mut table = Table::new(None);
        table.apply(up(Service::Smb, "zeta", "z.local", 445));
        table.apply(computer("urn:uuid:9", "beta", "10.0.0.2"));
        table.apply(up(Service::Smb, "Alpha", "a.local", 445));
        let names: Vec<_> = table.hosts().into_iter().map(|h| h.name).collect();
        assert_eq!(names, ["Alpha", "beta", "zeta"]);
    }

    #[test]
    fn denied_until_something_is_found() {
        let mut table = Table::new(None);
        assert!(!table.denied());
        assert!(table.apply(Event::Denied));
        assert!(!table.apply(Event::Denied));
        assert!(table.denied());
        table.apply(up(Service::Smb, "NAS", "nas.local", 445));
        assert!(!table.denied());
    }

    #[test]
    fn labels_and_txt_values() {
        assert_eq!(label("nas.local"), "nas");
        assert_eq!(label("192.168.0.9"), "192.168.0.9");
        assert_eq!(label("fe80::1"), "fe80::1");
        assert_eq!(trim_host("nas.local."), "nas.local");
        let txt = vec![
            ("Model".into(), "Xserve".into()),
            ("x".into(), String::new()),
        ];
        assert_eq!(txt_value(&txt, "model").as_deref(), Some("Xserve"));
        assert_eq!(txt_value(&txt, "x"), None);
    }
}
