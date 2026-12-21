//! Print the computers on the local network, like the sidebar's Network
//! section would list them: `cargo run -p nf-discovery --example browse [seconds]`.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use nf_discovery::{Discovery, Event, Table};

fn main() {
    let seconds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let (tx, rx) = mpsc::channel::<Event>();
    let _discovery = Discovery::start(move |event| {
        tx.send(event).ok();
    });
    let mut table = Table::new(nf_discovery::own_host_label());
    let until = Instant::now() + Duration::from_secs(seconds);
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(event) => {
                println!("event: {event:?}");
                table.apply(event);
            }
            Err(_) => break,
        }
    }
    if table.denied() {
        println!("Local network access is off.");
    }
    for host in table.hosts() {
        println!(
            "{:<24} {:<28} {:<10} model={:?} ({:?})",
            host.name,
            host.address,
            host.services_text(),
            host.model,
            host.kind
        );
    }
}
