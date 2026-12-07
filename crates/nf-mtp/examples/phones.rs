//! Try nf-mtp with a real phone, without the app.
//!
//! ```sh
//! cargo run -p nf-mtp --example phones                          # list phones
//! cargo run -p nf-mtp --example phones -- ls  <id> [path]       # list a folder
//! cargo run -p nf-mtp --example phones -- get <id> <path> <dir> # copy to the Mac
//! cargo run -p nf-mtp --example phones -- put <id> <file> <dir> # copy to the phone
//! ```

use std::path::Path;
use std::time::Instant;

use nf_core::vfs::Vfs;
use nf_mtp::{DeviceId, PhoneError};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let progress = |bytes: u64| eprint!("\r{bytes} bytes");
    let result = match args.as_slice() {
        [] => {
            let started = Instant::now();
            let phones = nf_mtp::list_devices();
            println!("{} phone(s) in {:?}", phones.len(), started.elapsed());
            for p in phones {
                println!("{}  {} ({}), {:?}", p.id, p.name, p.vendor, p.mode);
            }
            Ok(())
        }
        ["ls", id, rest @ ..] => open(id).and_then(|phone| {
            let path = rest.first().copied().unwrap_or("/");
            println!("{}", phone.display_url(path));
            for e in phone.list(path)? {
                let kind = if e.is_dir { "dir " } else { "file" };
                println!("{kind} {:>12} {}", e.size.unwrap_or(0), e.name);
            }
            Ok(())
        }),
        ["get", id, path, dir] => open(id).and_then(|phone| {
            let local = phone.download(path, Path::new(dir), &progress)?;
            eprintln!("\ncopied to {}", local.display());
            Ok(())
        }),
        ["put", id, file, dir] => open(id).and_then(|phone| {
            let remote = phone.upload(Path::new(file), dir, &progress)?;
            eprintln!("\ncopied to {remote}");
            Ok(())
        }),
        _ => {
            eprintln!(
                "usage: phones [ls <id> [path] | get <id> <path> <dir> | put <id> <file> <dir>]"
            );
            std::process::exit(2);
        }
    };
    if let Err(err) = result {
        let banner = PhoneError::from_io(&err).is_some_and(PhoneError::is_connection_problem);
        eprintln!("{}{err}", if banner { "[phone] " } else { "" });
        std::process::exit(1);
    }
}

fn open(id: &str) -> std::io::Result<std::sync::Arc<nf_mtp::PhoneVfs>> {
    Ok(nf_mtp::open(&DeviceId::new(id))?)
}
