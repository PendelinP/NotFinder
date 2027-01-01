//! Opening an item of this Mac that isn't a folder (spec 12 "Opening items").

use std::path::{Path, PathBuf};

use gpui::{App, Task};

/// What opening an item came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// macOS opened it in its app.
    InApp,
    /// It is a Finder alias of this folder. NotFinder goes there itself, as
    /// with a symlink; macOS would show the folder in Finder (issue #143).
    Alias(PathBuf),
}

/// Open `path`. Blocks while macOS looks for the app or the alias's folder.
pub fn open_now(path: &Path) -> anyhow::Result<Opened> {
    open_with(path, nf_macos::open_path)
}

fn open_with(
    path: &Path,
    in_app: impl FnOnce(&Path) -> anyhow::Result<()>,
) -> anyhow::Result<Opened> {
    match nf_macos::alias_folder(path) {
        Some(folder) => Ok(Opened::Alias(folder)),
        None => in_app(path).map(|()| Opened::InApp),
    }
}

/// [`open_now`] in the background.
pub fn open(path: PathBuf, cx: &App) -> Task<anyhow::Result<Opened>> {
    cx.background_executor()
        .spawn(async move { open_now(&path) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps of issue #143: an alias of a folder and a symlink to it
    /// lead to the same place, and no app is asked to open the alias.
    #[test]
    fn an_alias_of_a_folder_is_not_handed_to_macos() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        let folder = dir.join("Projects");
        std::fs::create_dir(&folder).unwrap();
        let alias = dir.join("Projects alias");
        nf_macos::files::write_alias(&folder, &alias).unwrap();
        let opened = open_with(&alias, |_| panic!("opened by macOS")).unwrap();
        assert_eq!(opened, Opened::Alias(folder));
    }

    #[test]
    fn files_and_their_aliases_open_in_their_app() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("notes.txt");
        std::fs::write(&file, "notes").unwrap();
        let alias = temp.path().join("notes alias");
        nf_macos::files::write_alias(&file, &alias).unwrap();
        for path in [&file, &alias] {
            let mut asked = None;
            let opened = open_with(path, |path| {
                asked = Some(path.to_path_buf());
                Ok(())
            });
            assert_eq!(opened.unwrap(), Opened::InApp);
            assert_eq!(asked.as_ref(), Some(path));
        }
        let failed = open_with(&file, |_| anyhow::bail!("no application"));
        assert!(failed.is_err());
    }
}
