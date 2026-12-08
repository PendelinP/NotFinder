//! Listing a remote folder tree with few round trips: one sftp batch per
//! level, each folder announced by `pwd` ("Remote working directory: …")
//! before its listing.

use std::io;

use chrono::{DateTime, Local};

use crate::ls::{parse_line, FileType, LongEntry};
use crate::quote::batch_line;

/// At most this many folders are listed by one batch.
pub const FOLDERS_PER_BATCH: usize = 200;

/// One item found in a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItem {
    /// Absolute remote path.
    pub path: String,
    pub file_type: FileType,
    pub size: u64,
}

/// The batch that lists `folders` (absolute paths), each after a `pwd`.
pub fn level_batch(folders: &[String]) -> io::Result<String> {
    let mut batch = String::new();
    for folder in folders {
        batch.push_str(&batch_line("cd", &[folder])?);
        batch.push_str("@pwd\n@ls -lna\n");
    }
    Ok(batch)
}

/// Split a level batch's output into `(folder, entries)` pairs. Entries are
/// returned with absolute paths; `.` and `..` are dropped.
pub fn parse_level(output: &str, now: DateTime<Local>) -> Vec<(String, Vec<TreeItem>)> {
    let mut out: Vec<(String, Vec<TreeItem>)> = Vec::new();
    for line in output.lines() {
        if let Some(dir) = line.strip_prefix("Remote working directory: ") {
            out.push((dir.to_string(), Vec::new()));
            continue;
        }
        let Some((dir, items)) = out.last_mut() else {
            continue;
        };
        if let Some(LongEntry {
            name,
            file_type,
            size,
            ..
        }) = parse_line(line, now)
        {
            if name != "." && name != ".." {
                items.push(TreeItem {
                    path: nf_core::vfs::join(dir, &name),
                    file_type,
                    size,
                });
            }
        }
    }
    out
}

/// The batch that deletes a listed tree under `root`: files and links
/// first, then folders deepest first, then `root` itself. Symlinks are
/// removed, never followed.
pub fn delete_batch(root: &str, items: &[TreeItem]) -> io::Result<String> {
    let mut batch = String::new();
    for item in items.iter().filter(|i| i.file_type != FileType::Dir) {
        batch.push_str(&batch_line("rm", &[&item.path])?);
    }
    let mut dirs: Vec<&str> = items
        .iter()
        .filter(|i| i.file_type == FileType::Dir)
        .map(|i| i.path.as_str())
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.matches('/').count()));
    for dir in dirs.into_iter().chain([root]) {
        batch.push_str(&batch_line("rmdir", &[dir])?);
    }
    Ok(batch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 8, 9, 0, 0).unwrap()
    }

    #[test]
    fn level_batches_announce_each_folder() {
        let batch = level_batch(&["/a".into(), "/b c".into()]).unwrap();
        assert_eq!(
            batch,
            "@cd \"/a\"\n@pwd\n@ls -lna\n@cd \"/b c\"\n@pwd\n@ls -lna\n"
        );
    }

    #[test]
    fn parses_a_level() {
        let out = "\
Remote working directory: /a
drwxr-xr-x    ? 1 1 64 Dec  8 08:46 .
drwxr-xr-x    ? 1 1 64 Dec  8 08:46 ..
drwxr-xr-x    ? 1 1 64 Dec  8 08:46 sub dir
-rw-r--r--    ? 1 1 5 Dec  8 08:46 f.txt
Remote working directory: /b
lrwxr-xr-x    ? 1 1 5 Dec  8 08:46 link -> /etc
";
        let level = parse_level(out, now());
        assert_eq!(level.len(), 2);
        assert_eq!(level[0].0, "/a");
        assert_eq!(
            level[0]
                .1
                .iter()
                .map(|i| i.path.as_str())
                .collect::<Vec<_>>(),
            ["/a/sub dir", "/a/f.txt"]
        );
        assert_eq!(level[0].1[1].size, 5);
        assert_eq!(level[1].1[0].path, "/b/link");
        assert_eq!(level[1].1[0].file_type, FileType::Symlink);
    }

    #[test]
    fn deletes_children_first() {
        let item = |path: &str, file_type| TreeItem {
            path: path.into(),
            file_type,
            size: 0,
        };
        let items = [
            item("/r/a", FileType::Dir),
            item("/r/a/b", FileType::Dir),
            item("/r/a/b/f", FileType::File),
            item("/r/l", FileType::Symlink),
        ];
        let batch = delete_batch("/r", &items).unwrap();
        assert_eq!(
            batch,
            "@rm \"/r/a/b/f\"\n@rm \"/r/l\"\n@rmdir \"/r/a/b\"\n@rmdir \"/r/a\"\n@rmdir \"/r\"\n"
        );
    }
}
