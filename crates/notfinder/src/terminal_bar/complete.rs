//! Tab completion in the terminal bar (spec 16 "Tab completion"). Pure:
//! the folder listing is passed in.

use std::path::{Path, PathBuf};

use super::command::resolve_cd;

/// Built-in command names offered for the first word.
pub const COMMANDS: [&str; 11] = [
    "cd", "ls", "clear", "mkdir", "rm", "cp", "mv", "open", "cat", "grep", "git",
];
/// At most this many candidates are printed.
pub const MAX_LISTED: usize = 40;

/// What completing the input needs: the folder to list and how to finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The input up to the word being completed.
    head: String,
    /// The typed folder part of the word (up to and including the last `/`).
    dir_part: String,
    /// The typed start of the name.
    partial: String,
    /// The folder whose entries are candidates.
    pub folder: PathBuf,
    /// The word is the first one and has no `/`: commands are candidates.
    first_word: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// The new input text.
    pub input: String,
    /// The candidates, separated by four spaces, when there were several.
    pub listing: Option<String>,
}

/// Split the input into the word to complete and the folder to look in.
pub fn request(input: &str, cwd: &Path, home: &Path) -> Request {
    let start = input.rfind(' ').map(|i| i + 1).unwrap_or(0);
    let (head, word) = input.split_at(start);
    let (dir_part, partial, folder) = match word.rfind('/') {
        Some(slash) => {
            let dir_part = &word[..=slash];
            (
                dir_part,
                &word[slash + 1..],
                resolve_cd(dir_part, cwd, home),
            )
        }
        None => ("", word, cwd.to_path_buf()),
    };
    Request {
        head: head.to_string(),
        dir_part: dir_part.to_string(),
        partial: partial.to_string(),
        folder,
        first_word: start == 0 && dir_part.is_empty(),
    }
}

/// Complete with `entries` of the request's folder (name, is folder).
/// `None` when nothing matches.
pub fn complete(request: &Request, entries: &[(String, bool)]) -> Option<Completion> {
    let partial = request.partial.to_lowercase();
    let mut candidates: Vec<(&str, bool)> = entries
        .iter()
        .filter(|(name, _)| name.to_lowercase().starts_with(&partial))
        .map(|(name, is_dir)| (name.as_str(), *is_dir))
        .collect();
    if request.first_word {
        for command in COMMANDS {
            if command.starts_with(&partial) && !candidates.iter().any(|(n, _)| *n == command) {
                candidates.push((command, false));
            }
        }
    }
    candidates.sort_by_key(|(name, _)| name.to_lowercase());
    match candidates.as_slice() {
        [] => None,
        [(name, is_dir)] => {
            let slash = if *is_dir { "/" } else { "" };
            Some(Completion {
                input: format!("{}{}{name}{slash}", request.head, request.dir_part),
                listing: None,
            })
        }
        many => {
            let names: Vec<&str> = many.iter().map(|(n, _)| *n).collect();
            let common = common_prefix(&names);
            let word = if common.chars().count() > request.partial.chars().count() {
                common
            } else {
                request.partial.clone()
            };
            let listing = names
                .iter()
                .take(MAX_LISTED)
                .copied()
                .collect::<Vec<_>>()
                .join("    ");
            Some(Completion {
                input: format!("{}{}{word}", request.head, request.dir_part),
                listing: Some(listing),
            })
        }
    }
}

/// The longest common prefix, compared case-insensitively, spelled as in
/// the first name.
fn common_prefix(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let mut len = first.chars().count();
    for name in &names[1..] {
        let same = first
            .chars()
            .zip(name.chars())
            .take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            .count();
        len = len.min(same);
    }
    first.chars().take(len).collect()
}

/// The entries of `folder` for completion: names and whether each is a
/// folder (symlinks are followed). Blocking.
pub fn list_folder(folder: &Path) -> Vec<(String, bool)> {
    let Ok(read) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    read.flatten()
        .map(|entry| {
            let is_dir = match entry.file_type() {
                Ok(t) if t.is_symlink() => entry.path().is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            (entry.file_name().to_string_lossy().into_owned(), is_dir)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<(String, bool)> {
        vec![
            ("Documents".into(), true),
            ("Downloads".into(), true),
            ("notes.txt".into(), false),
            ("Desktop".into(), true),
            (".hidden".into(), false),
        ]
    }

    fn run(input: &str) -> Option<Completion> {
        let req = request(input, Path::new("/Users/me"), Path::new("/Users/me"));
        complete(&req, &entries())
    }

    #[test]
    fn single_candidate_completes_with_a_slash_for_folders() {
        assert_eq!(run("cd Doc").unwrap().input, "cd Documents/");
        assert_eq!(run("cat no").unwrap().input, "cat notes.txt");
        assert_eq!(run("cat .h").unwrap().input, "cat .hidden");
        assert_eq!(run("cat x"), None);
    }

    #[test]
    fn several_candidates_extend_to_the_common_prefix() {
        let c = run("cd d").unwrap();
        assert_eq!(c.input, "cd d");
        assert_eq!(
            c.listing.as_deref(),
            Some("Desktop    Documents    Downloads")
        );
        let c = run("cd Do").unwrap();
        assert_eq!(c.input, "cd Do");
        assert_eq!(c.listing.as_deref(), Some("Documents    Downloads"));
    }

    #[test]
    fn first_word_offers_commands() {
        let c = run("cl").unwrap();
        assert_eq!(c.input, "clear");
        let c = run("c").unwrap();
        assert_eq!(c.listing.as_deref(), Some("cat    cd    clear    cp"));
        // Not for later words.
        assert_eq!(run("ls cl"), None);
    }

    #[test]
    fn folder_part_is_kept() {
        let req = request("ls ~/Proj/sr", Path::new("/tmp"), Path::new("/Users/me"));
        assert_eq!(req.folder, PathBuf::from("/Users/me/Proj"));
        let c = complete(&req, &[("src".into(), true)]).unwrap();
        assert_eq!(c.input, "ls ~/Proj/src/");
        let req = request("cd ../", Path::new("/a/b"), Path::new("/Users/me"));
        assert_eq!(req.folder, PathBuf::from("/a"));
    }
}
