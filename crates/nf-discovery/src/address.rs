//! Addresses for connecting to a [`Host`], and telling which mounted
//! shares belong to it (spec 40 F34 "Opening a computer"). Pure.

use crate::hosts::{label, Host, SMB_PORT};

/// `smb://<address>[:port]`: the address macOS mounts the computer's
/// shares from (without a share, macOS asks which ones).
pub fn smb_url(host: &Host) -> String {
    let port = host.smb_port.filter(|&p| p != SMB_PORT);
    format!("smb://{}", authority(&host.address, port))
}

/// `sftp://<address>[:port]`, for Copy Address on SSH-only computers.
pub fn sftp_url(host: &Host) -> String {
    let port = host.ssh_port.filter(|&p| p != 22);
    format!("sftp://{}", authority(&host.address, port))
}

/// The address Copy Address puts on the pasteboard: the SMB one when the
/// computer shares files, else the SFTP one.
pub fn copy_address(host: &Host) -> String {
    if host.has_smb() {
        smb_url(host)
    } else {
        sftp_url(host)
    }
}

/// `address[:port]`, with an IPv6 address in brackets.
fn authority(address: &str, port: Option<u16>) -> String {
    let address = if address.contains(':') {
        format!("[{address}]")
    } else {
        address.to_string()
    };
    match port {
        Some(port) => format!("{address}:{port}"),
        None => address,
    }
}

/// The server a mounted SMB share comes from, read from its mount source
/// (`statfs`'s `f_mntfromname`, e.g. `//anna@NAS._smb._tcp.local/Photos`):
/// lowercased, percent-decoded, without user, port and the `.local` /
/// Bonjour service suffixes. `None` if the source isn't `//…/…`.
pub fn mount_server(source: &str) -> Option<String> {
    let rest = source.strip_prefix("//")?;
    let authority = rest.split('/').next()?;
    let server = authority.rsplit('@').next()?;
    let server = if let Some(inner) = server.strip_prefix('[') {
        inner.split(']').next()?
    } else {
        server.split(':').next()?
    };
    let mut server = percent_decode(server).to_lowercase();
    if server.ends_with('.') {
        server.pop();
    }
    for suffix in ["._smb._tcp.local", ".local"] {
        if let Some(stripped) = server.strip_suffix(suffix) {
            server = stripped.to_string();
            break;
        }
    }
    (!server.is_empty()).then_some(server)
}

/// Whether a share mounted from `server` (see [`mount_server`]) belongs
/// to `host`: the server is its host name, its Bonjour name or its IP
/// address.
pub fn is_host_server(host: &Host, server: &str) -> bool {
    let server = server.to_lowercase();
    [
        label(&host.address).to_lowercase(),
        host.address.to_lowercase(),
        host.name.to_lowercase(),
    ]
    .contains(&server)
}

/// The share a mount source or address names, lowercased and
/// percent-decoded: "photos" of `//anna@NAS.local/Photos` or
/// `smb://nas/Photos/2024`. `None` when it names none.
pub fn share_name(source: &str) -> Option<String> {
    let rest = source.split_once("//")?.1;
    let share = rest.split(['?', '#']).next()?.split('/').nth(1)?;
    let share = percent_decode(share).to_lowercase();
    (!share.is_empty()).then_some(share)
}

/// Whether the share mounted from `source` (see [`mount_server`]) is one
/// that Connect to Server's `url` names: the same server and, when the
/// address names a share, the same share.
pub fn is_url_share(url: &str, source: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let wanted = mount_server(&format!("//{rest}"));
    if wanted.is_none() || wanted != mount_server(source) {
        return false;
    }
    match share_name(url) {
        Some(share) => share_name(source) == Some(share),
        None => true,
    }
}

/// Decode `%XX` escapes (UTF-8); anything malformed stays as it is.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::HostKind;

    fn host(name: &str, address: &str, smb: Option<u16>, ssh: Option<u16>) -> Host {
        Host {
            id: "x".into(),
            name: name.into(),
            address: address.into(),
            smb_port: smb,
            ssh_port: ssh,
            model: None,
            kind: HostKind::Bonjour,
        }
    }

    #[test]
    fn urls() {
        let nas = host("NAS", "NAS_Pendelin.local", Some(445), None);
        assert_eq!(smb_url(&nas), "smb://NAS_Pendelin.local");
        assert_eq!(copy_address(&nas), "smb://NAS_Pendelin.local");
        let odd = host("x", "box.local", Some(1445), Some(2222));
        assert_eq!(smb_url(&odd), "smb://box.local:1445");
        assert_eq!(sftp_url(&odd), "sftp://box.local:2222");
        let pi = host("pi", "raspberrypi.local", None, Some(22));
        assert_eq!(copy_address(&pi), "sftp://raspberrypi.local");
        let v6 = host("v6", "fe80::1", Some(1445), None);
        assert_eq!(smb_url(&v6), "smb://[fe80::1]:1445");
        let pc = host("PC", "192.168.0.20", Some(445), None);
        assert_eq!(smb_url(&pc), "smb://192.168.0.20");
    }

    #[test]
    fn mount_servers() {
        let cases = [
            (
                "//anna@NAS_Pendelin._smb._tcp.local/Photos",
                Some("nas_pendelin"),
            ),
            ("//anna@NAS_Pendelin.local/Photos", Some("nas_pendelin")),
            ("//GUEST:@192.168.0.99/Public", Some("192.168.0.99")),
            ("//nas.local./home", Some("nas")),
            ("//anna;WORKGROUP@desktop-4kq:1445/c", Some("desktop-4kq")),
            (
                "//anna@Anna%E2%80%99s%20MacBook%20Air._smb._tcp.local/anna",
                Some("anna’s macbook air"),
            ),
            ("//[fe80::1]:445/x", Some("fe80::1")),
            ("/dev/disk3s1", None),
            ("map auto_home", None),
        ];
        for (source, want) in cases {
            assert_eq!(mount_server(source).as_deref(), want, "{source}");
        }
    }

    #[test]
    fn shares_belong_to_their_host() {
        let mac = host("Anna’s MacBook Air", "Annas-Air.local", Some(445), None);
        assert!(is_host_server(&mac, "annas-air"));
        assert!(is_host_server(&mac, "anna’s macbook air"));
        assert!(!is_host_server(&mac, "nas"));
        let pc = host("DESKTOP-4KQ", "192.168.0.20", Some(445), None);
        assert!(is_host_server(&pc, "192.168.0.20"));
        assert!(is_host_server(&pc, "desktop-4kq"));
    }

    #[test]
    fn shares_named_by_addresses() {
        assert_eq!(
            share_name("//anna@NAS.local/Photos").as_deref(),
            Some("photos")
        );
        assert_eq!(
            share_name("smb://nas/My%20Files/2024").as_deref(),
            Some("my files")
        );
        assert_eq!(
            share_name("smb://nas/Photos?x=1").as_deref(),
            Some("photos")
        );
        assert_eq!(share_name("smb://nas"), None);
        assert_eq!(share_name("smb://nas/"), None);
        let source = "//anna@NAS_Pendelin._smb._tcp.local/Photos";
        assert!(is_url_share("smb://NAS_Pendelin.local/photos", source));
        assert!(is_url_share("smb://guest@nas_pendelin/Photos/2024", source));
        assert!(is_url_share("smb://NAS_Pendelin.local", source));
        assert!(!is_url_share("smb://NAS_Pendelin.local/Music", source));
        assert!(!is_url_share("smb://storage.local/Photos", source));
        assert!(!is_url_share("nas/Photos", source));
    }

    #[test]
    fn percent_decoding_tolerates_junk() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("%E2%80%99"), "’");
    }
}
