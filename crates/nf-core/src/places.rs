//! Well-known locations: the home folder and its standard subfolders.

use std::path::{Path, PathBuf};

/// The user's home folder (`$HOME`, falling back to `/`).
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Standard places offered in the sidebar and the Go menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandardPlace {
    Home,
    Desktop,
    Documents,
    Downloads,
    Applications,
    Pictures,
    Music,
    Movies,
    Utilities,
}

impl StandardPlace {
    pub const ALL: [StandardPlace; 9] = [
        StandardPlace::Home,
        StandardPlace::Desktop,
        StandardPlace::Documents,
        StandardPlace::Downloads,
        StandardPlace::Applications,
        StandardPlace::Pictures,
        StandardPlace::Music,
        StandardPlace::Movies,
        StandardPlace::Utilities,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StandardPlace::Home => "Home",
            StandardPlace::Desktop => "Desktop",
            StandardPlace::Documents => "Documents",
            StandardPlace::Downloads => "Downloads",
            StandardPlace::Applications => "Applications",
            StandardPlace::Pictures => "Pictures",
            StandardPlace::Music => "Music",
            StandardPlace::Movies => "Movies",
            StandardPlace::Utilities => "Utilities",
        }
    }

    /// The place's path for the given home folder.
    pub fn path_in(self, home: &Path) -> PathBuf {
        match self {
            StandardPlace::Home => home.to_path_buf(),
            StandardPlace::Applications => PathBuf::from("/Applications"),
            StandardPlace::Utilities => PathBuf::from("/Applications/Utilities"),
            other => home.join(other.label()),
        }
    }

    pub fn path(self) -> PathBuf {
        self.path_in(&home_dir())
    }
}

/// Folders that have their own system icon in Finder. Icons for these are
/// looked up per path instead of using the generic folder icon.
pub fn has_special_folder_icon(path: &Path, home: &Path) -> bool {
    const ROOT_SPECIAL: &[&str] = &[
        "/Applications",
        "/Library",
        "/System",
        "/Users",
        "/Volumes",
        "/Applications/Utilities",
    ];
    const HOME_SPECIAL: &[&str] = &[
        "Desktop",
        "Documents",
        "Downloads",
        "Movies",
        "Music",
        "Pictures",
        "Public",
        "Library",
        "Applications",
        "Sites",
        "Developer",
    ];
    if path == Path::new("/") || path == home {
        return true;
    }
    if ROOT_SPECIAL.iter().any(|p| path == Path::new(p)) {
        return true;
    }
    if path.parent() == Some(Path::new("/Volumes")) {
        return true;
    }
    path.parent() == Some(home)
        && path
            .file_name()
            .is_some_and(|n| HOME_SPECIAL.iter().any(|s| n == *s))
}

/// Replace the home folder prefix with `~` for display.
pub fn abbreviate_home(path: &Path, home: &Path) -> String {
    if home != Path::new("/") {
        if let Ok(rest) = path.strip_prefix(home) {
            return if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", rest.display())
            };
        }
    }
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_paths() {
        let home = Path::new("/Users/me");
        assert_eq!(
            StandardPlace::Home.path_in(home),
            PathBuf::from("/Users/me")
        );
        assert_eq!(
            StandardPlace::Downloads.path_in(home),
            PathBuf::from("/Users/me/Downloads")
        );
        assert_eq!(
            StandardPlace::Applications.path_in(home),
            PathBuf::from("/Applications")
        );
        assert_eq!(
            StandardPlace::Utilities.path_in(home),
            PathBuf::from("/Applications/Utilities")
        );
    }

    #[test]
    fn special_icons() {
        let home = Path::new("/Users/me");
        assert!(has_special_folder_icon(
            Path::new("/Users/me/Documents"),
            home
        ));
        assert!(has_special_folder_icon(Path::new("/Applications"), home));
        assert!(has_special_folder_icon(Path::new("/Volumes/USB"), home));
        assert!(has_special_folder_icon(Path::new("/"), home));
        assert!(!has_special_folder_icon(
            Path::new("/Users/me/Documents/Taxes"),
            home
        ));
        assert!(!has_special_folder_icon(
            Path::new("/Users/me/Projects"),
            home
        ));
    }

    #[test]
    fn abbreviation() {
        let home = Path::new("/Users/me");
        assert_eq!(abbreviate_home(Path::new("/Users/me"), home), "~");
        assert_eq!(
            abbreviate_home(Path::new("/Users/me/Documents"), home),
            "~/Documents"
        );
        assert_eq!(
            abbreviate_home(Path::new("/Users/meow"), home),
            "/Users/meow"
        );
        assert_eq!(abbreviate_home(Path::new("/tmp"), home), "/tmp");
    }
}
