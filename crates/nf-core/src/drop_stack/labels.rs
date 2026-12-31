//! What the Drop Stack writes about a group. Pure.

use std::path::Path;

use nf_i18n::tf;

use super::Group;
use crate::entry::display_name;

/// How many names of a group are listed; more than fit are cut off anyway.
const NAMES: usize = 3;

impl Group {
    /// The first names: "insurance.pdf, invoice.pdf".
    pub fn names(&self) -> String {
        let names: Vec<String> = self.paths().take(NAMES).map(|p| display_name(p)).collect();
        names.join(", ")
    }

    /// Where its files are: "Pictures › Receipts", or "3 folders" for files
    /// from several (search results).
    pub fn origin(&self, home: &Path) -> String {
        if let Some(folder) = self.folder() {
            return folder_label(folder, home);
        }
        let mut folders: Vec<_> = self.paths().filter_map(|p| p.parent()).collect();
        folders.sort();
        folders.dedup();
        tf!("{} folders", folders.len())
    }
}

/// The last two folders of a path as a breadcrumb, without the way to the
/// home folder: "Downloads", "Pictures › Receipts", "Backup › Photos".
pub fn folder_label(folder: &Path, home: &Path) -> String {
    let below_home = folder.strip_prefix(home).ok();
    let volume = || folder.strip_prefix("/Volumes").ok();
    let shown = match below_home
        .filter(|_| home != Path::new("/"))
        .or_else(volume)
    {
        Some(rest) if !rest.as_os_str().is_empty() => rest,
        _ => return display_name(folder),
    };
    let names: Vec<String> = shown
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    names[names.len().saturating_sub(2)..].join(" › ")
}

#[cfg(test)]
mod tests {
    use super::super::StackItem;
    use super::*;

    fn group(paths: &[&str]) -> Group {
        Group {
            id: 1,
            items: paths
                .iter()
                .map(|path| StackItem {
                    path: path.into(),
                    folder: false,
                })
                .collect(),
        }
    }

    #[test]
    fn folders_read_like_a_breadcrumb() {
        let home = Path::new("/Users/anna");
        let label = |path: &str| folder_label(Path::new(path), home);
        assert_eq!(label("/Users/anna/Downloads"), "Downloads");
        assert_eq!(
            label("/Users/anna/Pictures/Receipts"),
            "Pictures › Receipts"
        );
        assert_eq!(label("/Users/anna/a/b/c"), "b › c");
        assert_eq!(label("/Users/anna"), "anna");
        assert_eq!(label("/Volumes/Backup"), "Backup");
        assert_eq!(label("/Volumes/Backup/Photos"), "Backup › Photos");
        assert_eq!(label("/private/tmp"), "tmp");
        assert_eq!(label("/"), "/");
        assert_eq!(folder_label(Path::new("/tmp"), Path::new("/")), "tmp");
    }

    #[test]
    fn a_group_shows_names_and_origin() {
        let home = Path::new("/Users/anna");
        let one = group(&["/Users/anna/Desktop/a.pdf", "/Users/anna/Desktop/b.pdf"]);
        assert_eq!(one.names(), "a.pdf, b.pdf");
        assert_eq!(one.origin(home), "Desktop");
        let found = group(&["/x/a", "/y/b", "/y/c", "/z/d"]);
        assert_eq!(found.names(), "a, b, c");
        assert_eq!(found.origin(home), "3 folders");
        assert_eq!(found.folder(), None);
    }
}
