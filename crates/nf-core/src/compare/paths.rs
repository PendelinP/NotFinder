//! Where an item of one folder belongs in the other.

use std::path::{Path, PathBuf};

/// Sources that go into one folder.
pub type IntoFolder = (PathBuf, Vec<PathBuf>);

/// The folders below `to` that `sources`, which lie at any depth below
/// `from`, belong into, in the order they come up: "Mac/2024/a.jpg" goes to
/// "Backup/2024". A source from elsewhere goes into `to` itself.
pub fn counterparts(sources: Vec<PathBuf>, from: &Path, to: &Path) -> Vec<IntoFolder> {
    let mut groups: Vec<IntoFolder> = Vec::new();
    for source in sources {
        let below = source.parent().and_then(|p| p.strip_prefix(from).ok());
        let folder = match below {
            Some(below) if below != Path::new("") => to.join(below),
            _ => to.to_path_buf(),
        };
        match groups.iter_mut().find(|(at, _)| *at == folder) {
            Some((_, sources)) => sources.push(source),
            None => groups.push((folder, vec![source])),
        }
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
        assert_eq!(
            counterparts(sources, Path::new("/Mac/Trip"), Path::new("/Backup/Trip")),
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
                counterparts(paths(&[source]), from, to),
                [(to.to_path_buf(), paths(&[source]))]
            );
        }
        assert_eq!(counterparts(Vec::new(), from, to), []);
    }
}
