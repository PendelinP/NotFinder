//! Lists the files in `languages/` for `src/language.rs`, so that a new file
//! there is all that a new language needs.

use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=languages");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("languages");
    let mut files: Vec<_> = fs::read_dir(&folder)
        .expect("languages/ can be read")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "po"))
        .collect();
    files.sort();
    let codes: Vec<_> = files
        .iter()
        .map(|path| path.file_stem().unwrap().to_str().unwrap())
        .collect();
    let texts: String = files
        .iter()
        .map(|path| format!("    include_str!({path:?}),\n"))
        .collect();
    let count = files.len();
    let code = format!(
        "const CODES: [&str; {count}] = {codes:?};\n\
         static FILES: [&str; {count}] = [\n{texts}];\n"
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("languages.rs");
    fs::write(out, code).unwrap();
}
