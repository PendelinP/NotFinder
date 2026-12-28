//! Which macOS privacy protection (TCC) keeps NotFinder out of a folder,
//! so a "No Permission" state can say what to switch on and where.
//!
//! macOS asks once per protected area (Desktop, Documents, Downloads,
//! iCloud Drive, removable and network volumes). Once the user says no,
//! reads fail with "Operation not permitted" until they allow it in System
//! Settings › Privacy & Security › Files and Folders. Everything else that
//! is protected (Mail, Safari, Time Machine, other users' data) needs Full
//! Disk Access. Pure: decided from the path alone, no file system access.

use std::path::Path;

use nf_i18n::{tf, tr};

/// Where in System Settings a blocked folder can be allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivacyArea {
    /// Privacy & Security › Files and Folders, with the switch's label
    /// ("Desktop Folder", "Removable Volumes", …).
    FilesAndFolders(&'static str),
    /// Privacy & Security › Full Disk Access.
    FullDiskAccess,
}

impl PrivacyArea {
    /// The `x-apple.systempreferences:` URL that opens the right pane.
    pub fn settings_url(self) -> &'static str {
        match self {
            PrivacyArea::FilesAndFolders(_) => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders"
            }
            PrivacyArea::FullDiskAccess => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
            }
        }
    }

    /// What to turn on, in words: "turn on “Desktop Folder” for NotFinder
    /// in System Settings › Privacy & Security › Files and Folders".
    pub fn instruction(self, app: &str) -> String {
        match self {
            PrivacyArea::FilesAndFolders(switch) => tf!(
                "turn on “{switch}” for {app} in System Settings › Privacy & Security › \
                 Files and Folders",
                switch = tr(switch)
            ),
            PrivacyArea::FullDiskAccess => {
                tf!("turn on {app} in System Settings › Privacy & Security › Full Disk Access")
            }
        }
    }
}

/// The protection that covers `path` (`home` is the user's home folder).
pub fn privacy_area(path: &Path, home: &Path) -> PrivacyArea {
    let in_home = |sub: &str| path.starts_with(home.join(sub));
    if in_home("Desktop") {
        PrivacyArea::FilesAndFolders("Desktop Folder")
    } else if in_home("Documents") {
        PrivacyArea::FilesAndFolders("Documents Folder")
    } else if in_home("Downloads") {
        PrivacyArea::FilesAndFolders("Downloads Folder")
    } else if in_home("Library/Mobile Documents") || in_home("Library/CloudStorage") {
        PrivacyArea::FilesAndFolders("iCloud Drive")
    } else if path.starts_with("/Volumes") && path != Path::new("/Volumes") {
        // Local or network can't be told from the path; the switch for
        // removable volumes is by far the common case.
        PrivacyArea::FilesAndFolders("Removable Volumes")
    } else {
        PrivacyArea::FullDiskAccess
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_folders_map_to_their_switch() {
        let home = Path::new("/Users/ada");
        let area = |p: &str| privacy_area(Path::new(p), home);
        assert_eq!(
            area("/Users/ada/Desktop"),
            PrivacyArea::FilesAndFolders("Desktop Folder")
        );
        assert_eq!(
            area("/Users/ada/Documents/Taxes/2026"),
            PrivacyArea::FilesAndFolders("Documents Folder")
        );
        assert_eq!(
            area("/Users/ada/Downloads"),
            PrivacyArea::FilesAndFolders("Downloads Folder")
        );
        assert_eq!(
            area("/Users/ada/Library/Mobile Documents/com~apple~CloudDocs"),
            PrivacyArea::FilesAndFolders("iCloud Drive")
        );
        assert_eq!(
            area("/Volumes/USB STICK/photos"),
            PrivacyArea::FilesAndFolders("Removable Volumes")
        );
        assert_eq!(area("/Users/ada/Library/Mail"), PrivacyArea::FullDiskAccess);
        assert_eq!(
            area("/Users/ada/DesktopBackup"),
            PrivacyArea::FullDiskAccess
        );
        assert_eq!(area("/Volumes"), PrivacyArea::FullDiskAccess);
    }

    #[test]
    fn instructions_and_urls() {
        let desktop = PrivacyArea::FilesAndFolders("Desktop Folder");
        assert!(desktop
            .instruction("NotFinder")
            .contains("“Desktop Folder” for NotFinder"));
        assert!(desktop.settings_url().ends_with("Privacy_FilesAndFolders"));
        assert!(PrivacyArea::FullDiskAccess
            .settings_url()
            .ends_with("Privacy_AllFiles"));
    }
}
