//! WS-Discovery: how Windows PCs (and Samba servers running wsdd) show up
//! in Explorer's Network (spec 40 F34 "Windows PCs").
//!
//! Every [`PROBE_INTERVAL`] a Probe for devices goes to the multicast
//! group `239.255.255.250:3702`. Computers answer with a ProbeMatch that
//! carries their endpoint id, their types (`pub:Computer` for computers;
//! printers and scanners answer too and are ignored) and the URL of their
//! metadata. One WS-Transfer Get to that URL gives the computer name
//! (`<pub:Computer>NAME/Workgroup:WORKGROUP</pub:Computer>`). A computer
//! that misses [`MISSES_ALLOWED`] probes in a row is gone.
//!
//! The message parsing is pure and tested; the socket loop runs on its
//! own thread.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::hosts::Event;
use crate::xml;
use crate::Sink;

const GROUP: (&str, u16) = ("239.255.255.250", 3702);
const PROBE_INTERVAL: Duration = Duration::from_secs(30);
/// A computer that doesn't answer this many probes in a row is removed.
const MISSES_ALLOWED: u32 = 2;
const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
/// Responses larger than this are cut off (metadata is a few KB).
const MAX_RESPONSE: usize = 256 * 1024;

const PROBE_MATCHES: &str = "http://schemas.xmlsoap.org/ws/2005/04/discovery/ProbeMatches";

pub(crate) fn spawn(sink: Sink, stop: Arc<AtomicBool>) {
    let spawned = std::thread::Builder::new()
        .name("nf-wsd".into())
        .spawn(move || run(&sink, &stop));
    if let Err(err) = spawned {
        log::warn!("WS-Discovery: can't start: {err}");
    }
}

/// A computer seen in an earlier round.
struct Known {
    misses: u32,
}

fn run(sink: &Sink, stop: &AtomicBool) {
    let socket = match open_socket() {
        Ok(socket) => socket,
        Err(err) => {
            log::warn!("WS-Discovery: no socket: {err}");
            return;
        }
    };
    let mut known: HashMap<String, Known> = HashMap::new();
    let mut answered: HashSet<String> = HashSet::new();
    let mut first_round = true;
    let mut next_probe = Instant::now();
    let mut buf = vec![0u8; 65536];
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next_probe {
            if !first_round {
                for endpoint in end_round(&mut known, &answered) {
                    sink(Event::ComputerDown { endpoint });
                }
            }
            first_round = false;
            answered.clear();
            send_probe(&socket);
            next_probe = Instant::now() + PROBE_INTERVAL;
        }
        let (len, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(err) => {
                log::debug!("WS-Discovery: receive failed: {err}");
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        let message = String::from_utf8_lossy(&buf[..len]);
        for found in probe_matches(&message) {
            answered.insert(found.endpoint.clone());
            if known.contains_key(&found.endpoint) {
                continue;
            }
            let address = from.ip();
            let name = fetch_name(&found, address).unwrap_or_else(|| address.to_string());
            log::info!("WS-Discovery: found {name} at {address}");
            known.insert(found.endpoint.clone(), Known { misses: 0 });
            sink(Event::ComputerUp {
                endpoint: found.endpoint,
                name,
                address: address.to_string(),
            });
        }
    }
}

fn open_socket() -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.set_multicast_ttl_v4(1)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(socket)
}

/// Count a miss for every known computer that didn't answer this round;
/// returns those that missed too many (and forgets them).
fn end_round(known: &mut HashMap<String, Known>, answered: &HashSet<String>) -> Vec<String> {
    let mut gone = Vec::new();
    known.retain(|endpoint, k| {
        if answered.contains(endpoint) {
            k.misses = 0;
        } else {
            k.misses += 1;
        }
        let keep = k.misses < MISSES_ALLOWED;
        if !keep {
            gone.push(endpoint.clone());
        }
        keep
    });
    gone.sort();
    gone
}

fn send_probe(socket: &UdpSocket) {
    let message = probe_message(&new_uuid());
    // Twice, as the spec recommends for UDP (multicast gets lost).
    for _ in 0..2 {
        if let Err(err) = socket.send_to(message.as_bytes(), GROUP) {
            log::debug!("WS-Discovery: probe not sent: {err}");
            return;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// A Probe for every device type (the computer filter happens on the
/// answers: Windows only answers `wsdp:Device` probes).
pub fn probe_message(message_id: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" "#,
            r#"xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing" "#,
            r#"xmlns:wsd="http://schemas.xmlsoap.org/ws/2005/04/discovery" "#,
            r#"xmlns:wsdp="http://schemas.xmlsoap.org/ws/2006/02/devprof">"#,
            "<soap:Header>",
            "<wsa:To>urn:schemas-xmlsoap-org:ws:2005:04:discovery</wsa:To>",
            "<wsa:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</wsa:Action>",
            "<wsa:MessageID>urn:uuid:{id}</wsa:MessageID>",
            "</soap:Header>",
            "<soap:Body><wsd:Probe><wsd:Types>wsdp:Device</wsd:Types></wsd:Probe></soap:Body>",
            "</soap:Envelope>"
        ),
        id = message_id
    )
}

/// The WS-Transfer Get that asks `endpoint` for its metadata.
pub fn get_message(endpoint: &str, message_id: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" "#,
            r#"xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">"#,
            "<soap:Header>",
            "<wsa:To>{to}</wsa:To>",
            "<wsa:Action>http://schemas.xmlsoap.org/ws/2004/09/transfer/Get</wsa:Action>",
            "<wsa:MessageID>urn:uuid:{id}</wsa:MessageID>",
            "<wsa:ReplyTo><wsa:Address>",
            "http://schemas.xmlsoap.org/ws/2004/08/addressing/role/anonymous",
            "</wsa:Address></wsa:ReplyTo>",
            "</soap:Header><soap:Body/></soap:Envelope>"
        ),
        to = xml::escape(endpoint),
        id = message_id
    )
}

/// A computer from a ProbeMatches message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub endpoint: String,
    /// Metadata URLs (`XAddrs`), in the order given.
    pub xaddrs: Vec<String>,
}

/// The computers in a ProbeMatches message (printers and other devices
/// are skipped). Any other message gives nothing.
pub fn probe_matches(message: &str) -> Vec<Found> {
    let is_matches = xml::texts(message, "Action")
        .first()
        .is_some_and(|a| a == PROBE_MATCHES);
    if !is_matches {
        return Vec::new();
    }
    xml::elements(message, "ProbeMatch")
        .into_iter()
        .filter(|m| {
            xml::texts(m, "Types")
                .first()
                .is_some_and(|types| is_computer(types))
        })
        .filter_map(|m| {
            let endpoint = xml::texts(m, "Address").into_iter().next()?;
            let xaddrs = xml::texts(m, "XAddrs")
                .first()
                .map(|x| x.split_whitespace().map(str::to_string).collect())
                .unwrap_or_default();
            (!endpoint.is_empty()).then_some(Found { endpoint, xaddrs })
        })
        .collect()
}

/// Whether a `Types` list names a computer (`pub:Computer`, whatever the
/// prefix).
fn is_computer(types: &str) -> bool {
    types
        .split_whitespace()
        .any(|t| t.rsplit(':').next() == Some("Computer"))
}

/// The computer name from a metadata response: the part of
/// `<pub:Computer>` before the `/`, else the device's friendly name.
pub fn computer_name(metadata: &str) -> Option<String> {
    let from_computer = xml::texts(metadata, "Computer")
        .into_iter()
        .filter_map(|c| c.split('/').next().map(|n| n.trim().to_string()))
        .find(|n| !n.is_empty());
    from_computer.or_else(|| {
        xml::texts(metadata, "FriendlyName")
            .into_iter()
            .find(|n| !n.is_empty())
    })
}

/// Ask a found computer for its name over HTTP (blocking, a few seconds
/// at most). `None` if it doesn't answer.
fn fetch_name(found: &Found, from: IpAddr) -> Option<String> {
    let url = metadata_url(&found.xaddrs, from)?;
    let body = get_message(&found.endpoint, &new_uuid());
    match http_post(&url, &body) {
        Ok(response) => computer_name(&response),
        Err(err) => {
            log::debug!("WS-Discovery: no metadata from {from}: {err}");
            None
        }
    }
}

/// Where to send the Get, as (socket address, Host header, path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataUrl {
    pub socket: SocketAddr,
    pub host: String,
    pub path: String,
}

/// The metadata URL to use: the first `http://` one whose host is the
/// address the answer came from, else the first one with its host
/// replaced by that address (computers often name themselves by a host
/// name the Mac can't resolve).
pub fn metadata_url(xaddrs: &[String], from: IpAddr) -> Option<MetadataUrl> {
    let parsed: Vec<(String, u16, String)> = xaddrs.iter().filter_map(|u| parse_http(u)).collect();
    let (_, port, path) = parsed
        .iter()
        .find(|(host, _, _)| host.parse::<IpAddr>().ok() == Some(from))
        .or_else(|| parsed.first())?
        .clone();
    let host_header = match from {
        IpAddr::V6(v6) => format!("[{v6}]:{port}"),
        IpAddr::V4(v4) => format!("{v4}:{port}"),
    };
    Some(MetadataUrl {
        socket: SocketAddr::new(from, port),
        host: host_header,
        path,
    })
}

/// `http://host[:port]/path` → (host, port, path). IPv6 hosts lose their
/// brackets.
fn parse_http(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(slash) => (&rest[..slash], &rest[slash..]),
        None => (rest, "/"),
    };
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let (host, after) = inner.split_once(']')?;
        let port = after
            .strip_prefix(':')
            .map(|p| p.parse().ok())
            .unwrap_or(Some(80))?;
        (host.to_string(), port)
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host.to_string(), port.parse().ok()?),
            None => (authority.to_string(), 80),
        }
    };
    (!host.is_empty()).then_some((host, port, path.to_string()))
}

/// POST `body` as SOAP and return the response body.
fn http_post(url: &MetadataUrl, body: &str) -> io::Result<String> {
    let mut stream = TcpStream::connect_timeout(&url.socket, HTTP_TIMEOUT)?;
    stream.set_read_timeout(Some(HTTP_TIMEOUT))?;
    stream.set_write_timeout(Some(HTTP_TIMEOUT))?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/soap+xml; \
         charset=utf-8\r\nUser-Agent: NotFinder\r\nContent-Length: {len}\r\n\
         Connection: close\r\n\r\n{body}",
        path = url.path,
        host = url.host,
        len = body.len(),
    );
    stream.write_all(request.as_bytes())?;
    let mut response = Vec::new();
    stream
        .take(MAX_RESPONSE as u64)
        .read_to_end(&mut response)?;
    http_body(&response)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not an HTTP 200 response"))
}

/// The body of a raw HTTP 200 response, de-chunked if needed.
pub fn http_body(response: &[u8]) -> Option<String> {
    let split = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&response[..split]);
    let body = &response[split + 4..];
    let status = head.lines().next()?;
    if status.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    let chunked = head.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });
    let body = if chunked {
        dechunk(body)
    } else {
        body.to_vec()
    };
    Some(String::from_utf8_lossy(&body).into_owned())
}

/// Join the chunks of a chunked body (stops at the last chunk or at
/// anything malformed).
fn dechunk(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(line_end) = rest.windows(2).position(|w| w == b"\r\n") {
        let size_line = String::from_utf8_lossy(&rest[..line_end]);
        let size_text = size_line.split(';').next().unwrap_or("").trim().to_string();
        let Ok(size) = usize::from_str_radix(&size_text, 16) else {
            break;
        };
        let data = &rest[line_end + 2..];
        let take = size.min(data.len());
        out.extend_from_slice(&data[..take]);
        if size == 0 || take < size {
            break;
        }
        rest = data[size..].strip_prefix(b"\r\n").unwrap_or(&data[size..]);
    }
    out
}

/// A random version 4 UUID (message ids only need to be unique).
fn new_uuid() -> String {
    // SAFETY: arc4random takes no arguments and can't fail.
    let words: [u32; 4] = std::array::from_fn(|_| unsafe { libc::arc4random() });
    let mut bytes = [0u8; 16];
    for (i, word) in words.iter().enumerate() {
        bytes[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS_MATCH: &str = r#"<?xml version="1.0" encoding="utf-8" ?><soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing" xmlns:wsd="http://schemas.xmlsoap.org/ws/2005/04/discovery" xmlns:wsdp="http://schemas.xmlsoap.org/ws/2006/02/devprof" xmlns:pub="http://schemas.microsoft.com/windows/pub/2005/07"><soap:Header><wsa:To>http://schemas.xmlsoap.org/ws/2004/08/addressing/role/anonymous</wsa:To><wsa:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/ProbeMatches</wsa:Action><wsa:MessageID>urn:uuid:9</wsa:MessageID></soap:Header><soap:Body><wsd:ProbeMatches><wsd:ProbeMatch><wsa:EndpointReference><wsa:Address>urn:uuid:303b4aa2</wsa:Address></wsa:EndpointReference><wsd:Types>wsdp:Device pub:Computer</wsd:Types><wsd:XAddrs>http://NAS_Pendelin:5357/303b4aa2</wsd:XAddrs><wsd:MetadataVersion>1</wsd:MetadataVersion></wsd:ProbeMatch></wsd:ProbeMatches></soap:Body></soap:Envelope>"#;

    const PRINTER_MATCH: &str = r#"<s:Envelope xmlns:s="x"><s:Header><a:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/ProbeMatches</a:Action></s:Header><s:Body><d:ProbeMatches><d:ProbeMatch><a:EndpointReference><a:Address>urn:uuid:5648</a:Address></a:EndpointReference><d:Types>wsdp:Device wprt:PrintDeviceType wscn:ScanDeviceType</d:Types><d:XAddrs>http://192.168.0.130:3911/</d:XAddrs></d:ProbeMatch></d:ProbeMatches></s:Body></s:Envelope>"#;

    const METADATA: &str = r#"<soap:Envelope><soap:Body><wsx:Metadata><wsx:MetadataSection Dialect="http://schemas.xmlsoap.org/ws/2006/02/devprof/ThisDevice"><wsdp:ThisDevice><wsdp:FriendlyName>Synology DiskStation</wsdp:FriendlyName></wsdp:ThisDevice></wsx:MetadataSection><wsx:MetadataSection Dialect="http://schemas.xmlsoap.org/ws/2006/02/devprof/Relationship"><wsdp:Relationship Type="http://schemas.xmlsoap.org/ws/2006/02/devprof/host"><wsdp:Host><wsa:EndpointReference><wsa:Address>urn:uuid:303b4aa2</wsa:Address></wsa:EndpointReference><wsdp:Types>pub:Computer</wsdp:Types><pub:Computer>NAS_Pendelin/Workgroup:WORKGROUP</pub:Computer></wsdp:Host></wsdp:Relationship></wsx:MetadataSection></wsx:Metadata></soap:Body></soap:Envelope>"#;

    #[test]
    fn computers_are_found_and_printers_skipped() {
        assert_eq!(
            probe_matches(WINDOWS_MATCH),
            [Found {
                endpoint: "urn:uuid:303b4aa2".into(),
                xaddrs: vec!["http://NAS_Pendelin:5357/303b4aa2".into()],
            }]
        );
        assert!(probe_matches(PRINTER_MATCH).is_empty());
        assert!(probe_matches(&probe_message("x")).is_empty());
    }

    #[test]
    fn the_name_comes_from_the_computer_element() {
        assert_eq!(computer_name(METADATA).as_deref(), Some("NAS_Pendelin"));
        let domain = "<pub:Computer>DESKTOP-4KQ/Domain:corp.example</pub:Computer>";
        assert_eq!(computer_name(domain).as_deref(), Some("DESKTOP-4KQ"));
        let friendly = "<wsdp:FriendlyName>Office PC</wsdp:FriendlyName>";
        assert_eq!(computer_name(friendly).as_deref(), Some("Office PC"));
        assert_eq!(computer_name("<x/>"), None);
    }

    #[test]
    fn metadata_goes_to_the_answering_address() {
        let from: IpAddr = "192.168.0.99".parse().unwrap();
        let url = metadata_url(&["http://NAS_Pendelin:5357/303b".into()], from).unwrap();
        assert_eq!(url.socket, "192.168.0.99:5357".parse().unwrap());
        assert_eq!(url.host, "192.168.0.99:5357");
        assert_eq!(url.path, "/303b");
        let several = [
            "http://[fe80::1]:5357/a".to_string(),
            "http://192.168.0.99:5358/b".to_string(),
        ];
        let url = metadata_url(&several, from).unwrap();
        assert_eq!(url.socket.port(), 5358);
        assert_eq!(url.path, "/b");
        assert_eq!(metadata_url(&["ftp://x/".into()], from), None);
        assert_eq!(metadata_url(&[], from), None);
    }

    #[test]
    fn parses_http_urls() {
        assert_eq!(
            parse_http("http://h:81/p/q"),
            Some(("h".into(), 81, "/p/q".into()))
        );
        assert_eq!(parse_http("http://h"), Some(("h".into(), 80, "/".into())));
        assert_eq!(
            parse_http("http://[fe80::1]/x"),
            Some(("fe80::1".into(), 80, "/x".into()))
        );
        assert_eq!(parse_http("http://h:bad/"), None);
        assert_eq!(parse_http("https://h/"), None);
    }

    #[test]
    fn http_bodies() {
        let plain = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        assert_eq!(http_body(plain).as_deref(), Some("hello"));
        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(http_body(chunked).as_deref(), Some("hello world"));
        assert_eq!(http_body(b"HTTP/1.1 500 Oops\r\n\r\nx"), None);
        assert_eq!(http_body(b"garbage"), None);
    }

    #[test]
    fn rounds_forget_silent_computers() {
        let mut known = HashMap::from([
            ("a".to_string(), Known { misses: 0 }),
            ("b".to_string(), Known { misses: 1 }),
        ]);
        let answered = HashSet::from(["a".to_string()]);
        assert_eq!(end_round(&mut known, &answered), ["b"]);
        assert_eq!(end_round(&mut known, &HashSet::new()), Vec::<String>::new());
        assert_eq!(end_round(&mut known, &HashSet::new()), ["a"]);
    }

    #[test]
    fn messages_carry_their_ids() {
        assert!(probe_message("abc").contains("urn:uuid:abc"));
        let get = get_message("urn:uuid:1&2", "def");
        assert!(get.contains("<wsa:To>urn:uuid:1&amp;2</wsa:To>"));
        let uuid = new_uuid();
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "4");
    }
}
