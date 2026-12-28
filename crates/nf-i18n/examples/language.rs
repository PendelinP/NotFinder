//! Makes the file of a new language, or brings an existing one up to date:
//! it gets every text of de.po, keeps its translations and loses the texts
//! that are no longer in the app.
//!
//! ```sh
//! cargo run -p nf-i18n --example language -- fr
//! ```

use std::path::Path;
use std::{env, fs, io};

use nf_i18n::po;

fn main() -> io::Result<()> {
    let code = env::args().nth(1).expect("a language, for example fr");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("languages");
    let file = folder.join(format!("{code}.po"));
    let old = match fs::read_to_string(&file) {
        Ok(old) => Some(old),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let german = fs::read_to_string(folder.join("de.po"))?;
    let new = po::updated(old.as_deref(), &german, &code).map_err(io::Error::other)?;
    let entries = po::parse(&new).map_err(io::Error::other)?;
    fs::write(&file, new)?;
    let empty = entries.iter().filter(|e| e.translation.is_empty()).count();
    println!(
        "{}: {} of {} texts are translated",
        file.display(),
        entries.len() - empty,
        entries.len()
    );
    Ok(())
}
