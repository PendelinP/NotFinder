//! A computer's right-click menu in the Network section (spec 40 F34,
//! spec 21 "Sidebar menus").

use gpui::App;
use nf_discovery::Host;
use nf_i18n::tr;

use crate::actions::network as act;
use crate::ui::MenuEntry;

/// The menu for the computer `id` (empty once it left the network).
pub fn entries(id: &str, cx: &App) -> Vec<MenuEntry> {
    match super::host(cx, id) {
        Some(host) => {
            let saved = host.has_ssh()
                && crate::remote::find_server(cx, &super::open::server_for(&host).identity())
                    .is_some();
            host_entries(&host, saved)
        }
        None => Vec::new(),
    }
}

/// Open; Connect As… for file sharing; Open over SFTP when it offers
/// both; then Copy Address and, for SSH computers not saved yet, Add to
/// Servers.
pub fn host_entries(host: &Host, saved: bool) -> Vec<MenuEntry> {
    let id = host.id.clone();
    let mut out = vec![MenuEntry::item(
        tr("Open"),
        act::OpenComputer { id: id.clone() },
    )];
    if host.has_smb() {
        out.push(MenuEntry::item(
            tr("Connect As\u{2026}"),
            act::ConnectAs { id: id.clone() },
        ));
        if host.has_ssh() {
            out.push(MenuEntry::item(
                tr("Open over SFTP"),
                act::OpenOverSftp { id: id.clone() },
            ));
        }
    }
    out.push(MenuEntry::Separator);
    out.push(MenuEntry::item(
        tr("Copy Address"),
        act::CopyAddress { id: id.clone() },
    ));
    if host.has_ssh() && !saved {
        out.push(MenuEntry::item(
            tr("Add to Servers"),
            act::AddToServers { id },
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_discovery::HostKind;

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item(item) => item.label.to_string(),
                MenuEntry::Separator => "-".to_string(),
                MenuEntry::Header(h) => h.to_string(),
                MenuEntry::Submenu { label, .. } => format!("{label} ›"),
            })
            .collect()
    }

    fn host(smb: bool, ssh: bool) -> Host {
        Host {
            id: "bonjour:x.local".into(),
            name: "X".into(),
            address: "x.local".into(),
            smb_port: smb.then_some(445),
            ssh_port: ssh.then_some(22),
            model: None,
            kind: HostKind::Bonjour,
        }
    }

    #[test]
    fn menus_follow_the_services() {
        assert_eq!(
            labels(&host_entries(&host(true, true), false)),
            [
                "Open",
                "Connect As…",
                "Open over SFTP",
                "-",
                "Copy Address",
                "Add to Servers"
            ]
        );
        assert_eq!(
            labels(&host_entries(&host(true, false), false)),
            ["Open", "Connect As…", "-", "Copy Address"]
        );
        assert_eq!(
            labels(&host_entries(&host(false, true), true)),
            ["Open", "-", "Copy Address"]
        );
    }
}
