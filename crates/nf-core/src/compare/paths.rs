//! Where an item of one folder belongs in the other.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Sources that go into one folder.
pub type IntoFolder = (PathBuf, Vec<PathBuf>);

/// The folders below `to` that `sources`, which lie at any depth below
/// `from`, belong into, in the order they come up: "Mac/2024/a.jpg" goes to
/// "Backup/2024". A source from elsewhere goes into `to` itself. `paired`
/// knows the folder that a subfolder is compared with: its name can be
/// spelled differently.
pub fn counterparts(
    sources: Vec<PathBuf>,
    from: &Path,
    to: &Path,
    paired: impl Fn(&Path) -> Option<PathBuf>,
) -> Vec<IntoFolder> {
    let into = |folder: &Path| match folder.strip_prefix(from) {
        Ok(below) if below != Path::new("") => paired(folder).unwrap_or_else(|| to.join(below)),
        _ => to.to_path_buf(),
    };
    let mut groups: Vec<IntoFolder> = Vec::new();
    // The group of each folder that something comes from.
    let mut known: HashMap<PathBuf, usize> = HashMap::new();
    for source in sources {
        let parent = source.parent().unwrap_or(to).to_path_buf();
        let group = *known.entry(parent).or_insert_with_key(|parent| {
            let folder = into(parent);
            let there = groups.iter().position(|(at, _)| *at == folder);
            there.unwrap_or_else(|| {
                groups.push((folder, Vec::new()));
                groups.len() - 1
            })
        });
        groups[group].1.push(source);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn items_keep_their_subfolder() {
        let sources = paths(&[
            "/Mac/Trip/a.jpg",
            "/Mac/Trip/Videos/b.mov",
            "/Mac/Trip/c.jpg",
            "/Mac/Trip/Videos/Raw/d.mov",
        ]);
        let (from, to) = (Path::new("/Mac/Trip"), Path::new("/Backup/Trip"));
        assert_eq!(
            counterparts(sources, from, to, |_| None),
            [
                (
                    "/Backup/Trip".into(),
                    paths(&["/Mac/Trip/a.jpg", "/Mac/Trip/c.jpg"])
                ),
                (
                    "/Backup/Trip/Videos".into(),
                    paths(&["/Mac/Trip/Videos/b.mov"])
                ),
                (
                    "/Backup/Trip/Videos/Raw".into(),
                    paths(&["/Mac/Trip/Videos/Raw/d.mov"])
                ),
            ]
        );
    }

    #[test]
    fn items_from_elsewhere_go_to_the_top() {
        let (from, to) = (Path::new("/Mac/Trip"), Path::new("/Backup"));
        for source in ["/Mac/Trip 2/a.jpg", "/Mac/Trip", "/"] {
            assert_eq!(
                counterparts(paths(&[source]), from, to, |_| None),
                [(to.to_path_buf(), paths(&[source]))]
            );
        }
        assert_eq!(counterparts(Vec::new(), from, to, |_| None), []);
    }

    /// The drive tells "videos" and "Videos" apart, and has the latter.
    #[test]
    fn a_folder_that_is_spelled_differently_there() {
        let (from, to) = (Path::new("/Mac/Trip"), Path::new("/Backup/Trip"));
        let paired = |folder: &Path| {
            (folder == Path::new("/Mac/Trip/videos")).then(|| "/Backup/Trip/Videos".into())
        };
        let sources = paths(&["/Mac/Trip/videos/a.mov", "/Mac/Trip/Maps/b.pdf"]);
        assert_eq!(
            counterparts(sources, from, to, paired),
            [
                (
                    "/Backup/Trip/Videos".into(),
                    paths(&["/Mac/Trip/videos/a.mov"])
                ),
                ("/Backup/Trip/Maps".into(), paths(&["/Mac/Trip/Maps/b.pdf"])),
            ]
        );
    }
}
