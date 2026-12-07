//! System command-line tools used for item details: `codesign` (signature)
//! and Spotlight's `mdls` / `mdimport` (media metadata). Blocking: run them
//! off the UI thread. Parsing lives in `nf_core::info`.

use std::path::Path;
use std::process::{Command, Stdio};

/// `codesign -dv --verbose=2 <path>`: its combined output and whether it
/// succeeded. `None` if the tool couldn't run.
pub fn codesign_details(path: &Path) -> Option<(String, bool)> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    Some((text, output.status.success()))
}

/// Spotlight metadata for `attributes` of a media file, as `mdls` prints
/// it. If Spotlight hasn't indexed the file (temporary folders, some
/// volumes: no duration known), the importer is run directly (`mdimport -t
/// -d2`), which prints every attribute in a similar form. Returns the raw
/// text.
pub fn media_metadata(path: &Path, attributes: &[&str]) -> String {
    let mut mdls = Command::new("/usr/bin/mdls");
    for name in attributes {
        mdls.arg("-name").arg(name);
    }
    let indexed = mdls
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // Unindexed files still get a few file-system attributes (the title
    // falls back to the file name), so require the duration.
    let known = indexed.lines().any(|line| {
        line.starts_with("kMDItemDurationSeconds") && !line.trim_end().ends_with("(null)")
    });
    if known {
        return indexed;
    }
    Command::new("/usr/bin/mdimport")
        .args(["-t", "-d2"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map(|o| {
            let mut text = String::from_utf8_lossy(&o.stderr).into_owned();
            text.push_str(&String::from_utf8_lossy(&o.stdout));
            text
        })
        .unwrap_or(indexed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codesign_runs() {
        let (text, ok) = codesign_details(Path::new("/bin/ls")).expect("codesign");
        assert!(ok, "{text}");
        assert!(text.contains("Authority=") || text.contains("Signature"));
    }
}
