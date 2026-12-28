//! Writes `<language>.lproj/InfoPlist.strings` for every language into a
//! folder: the texts of Info.plist for macOS, which also learns from them
//! what languages the app speaks. `packaging/make_app.sh` calls it.
//!
//! ```sh
//! cargo run -p nf-i18n --example infoplist -- NotFinder.app/Contents/Resources
//! ```

use std::path::PathBuf;
use std::{env, fs, io};

use nf_i18n::{infoplist, with_language, Language};

fn main() -> io::Result<()> {
    let folder = PathBuf::from(env::args_os().nth(1).expect("the folder to write into"));
    let plist = include_str!("../../../packaging/Info.plist.in");
    for language in Language::all() {
        let lproj = folder.join(format!("{}.lproj", language.code()));
        fs::create_dir_all(&lproj)?;
        let strings = with_language(language, || infoplist::strings(plist));
        fs::write(lproj.join("InfoPlist.strings"), strings)?;
    }
    Ok(())
}
