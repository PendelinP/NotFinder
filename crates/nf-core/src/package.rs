//! Package detection (docs/specs/40-extended-features.md F23): folders that
//! macOS shows as a single item, such as apps, `.rtfd` documents and Pages
//! files. They are listed as files.
//!
//! The authority is macOS itself (the "is package" resource value). This
//! crate doesn't link AppKit, so the app installs that check once at startup
//! with [`set_probe`]; without it (tests, other platforms) a list of known
//! package extensions decides.

use std::path::{Path, PathBuf};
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

/// What macOS says in this crate's tests: besides the known extensions it
/// knows `.newdoc`, the document type of an app this crate never heard of.
#[cfg(test)]
pub(crate) fn probe_for_tests() {
    set_probe(|path| {
        extension_of(&crate::entry::display_name(path))
            .is_some_and(|ext| ext == "newdoc" || is_package_extension(&ext))
    });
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

/// Where a path typed into the path editor (or handed over from outside)
/// leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GoTarget {
    /// A folder to open.
    Folder(PathBuf),
    /// A package or a file: show it selected in its folder (packages
    /// behave like files, F23).
    Reveal { folder: PathBuf, name: String },
    /// Nothing is there.
    Missing,
}

/// Classify `path` for navigation. Blocking: call it off the UI thread.
pub fn go_target(path: &Path) -> GoTarget {
    let name = crate::entry::display_name(path);
    let reveal = || match path.parent() {
        Some(folder) => GoTarget::Reveal {
            folder: folder.to_path_buf(),
            name: name.clone(),
        },
        None => GoTarget::Missing,
    };
    if path.is_dir() {
        if is_package_dir(path, &name) {
            reveal()
        } else {
            GoTarget::Folder(path.to_path_buf())
        }
    } else if path.exists() {
        reveal()
    } else {
        GoTarget::Missing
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
    fn go_targets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("Tool.app/Contents")).unwrap();
        std::fs::create_dir(root.join("release.v2")).unwrap();
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        assert_eq!(
            go_target(&root.join("release.v2")),
            GoTarget::Folder(root.join("release.v2"))
        );
        assert_eq!(
            go_target(&root.join("Tool.app")),
            GoTarget::Reveal {
                folder: root.to_path_buf(),
                name: "Tool.app".into()
            }
        );
        assert_eq!(
            go_target(&root.join("a.txt")),
            GoTarget::Reveal {
                folder: root.to_path_buf(),
                name: "a.txt".into()
            }
        );
        assert_eq!(go_target(&root.join("gone")), GoTarget::Missing);
        // Inside a package is a folder like any other.
        assert_eq!(
            go_target(&root.join("Tool.app/Contents")),
            GoTarget::Folder(root.join("Tool.app/Contents"))
        );
    }

    #[test]
    fn own_icons() {
        assert!(has_own_icon("app"));
        assert!(has_own_icon("APP"));
        assert!(!has_own_icon("rtfd"));
        assert!(!has_own_icon("pages"));
    }
}
