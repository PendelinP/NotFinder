//! Package detection (docs/specs/40-extended-features.md F23): folders that
//! macOS shows as a single item, such as apps, `.rtfd` documents and Pages
//! files. They are listed as files.
//!
//! The authority is macOS itself (the "is package" resource value). This
//! crate doesn't link AppKit, so the app installs that check once at startup
//! with [`set_probe`]; without it (tests, other platforms) a list of known
//! package extensions decides.

use std::path::Path;
use std::sync::OnceLock;

use crate::entry::extension_of;
use crate::kind::is_package_extension;

/// Asks the system whether the folder at a path is a package.
pub type Probe = fn(&Path) -> bool;

static PROBE: OnceLock<Probe> = OnceLock::new();

/// Install the system check. Only the first call has an effect.
pub fn set_probe(probe: Probe) {
    let _ = PROBE.set(probe);
}

/// Whether the folder `name` at `path` is a package. Folders without an
/// extension skip the system call: packages practically always have one,
/// and a plain folder such as `release.v2` stays a folder because the
/// system says so.
///
/// Blocking (the system check may consult LaunchServices): call it off the
/// UI thread, as the listing does.
pub fn is_package_dir(path: &Path, name: &str) -> bool {
    let Some(ext) = extension_of(name) else {
        return false;
    };
    match PROBE.get() {
        // The system check doesn't follow links; ask about the target.
        Some(probe) if path.is_symlink() => match std::fs::canonicalize(path) {
            Ok(target) => probe(&target),
            Err(_) => false,
        },
        Some(probe) => probe(path),
        None => is_package_extension(&ext),
    }
}

/// Whether a package with this extension is an app (or another bundle that
/// carries its own icon). Their icons are cached per path; other packages
/// share the icon of their document type (cached per extension).
pub fn has_own_icon(ext: &str) -> bool {
    const OWN_ICON: &[&str] = &["app", "appex", "prefpane", "saver", "wdgt"];
    OWN_ICON.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_fallback() {
        assert!(is_package_dir(Path::new("/x/Tool.app"), "Tool.app"));
        assert!(is_package_dir(Path::new("/x/Notes.rtfd"), "Notes.rtfd"));
        assert!(!is_package_dir(Path::new("/x/release.v2"), "release.v2"));
        assert!(!is_package_dir(Path::new("/x/Plain"), "Plain"));
    }

    #[test]
    fn own_icons() {
        assert!(has_own_icon("app"));
        assert!(has_own_icon("APP"));
        assert!(!has_own_icon("rtfd"));
        assert!(!has_own_icon("pages"));
    }
}
