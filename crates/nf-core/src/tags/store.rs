//! Tags on the file, where macOS keeps them:
//!
//! * `com.apple.metadata:_kMDItemUserTags`: a binary property list with
//!   one string per tag, `name\ncolour`. Finder and Spotlight read this.
//! * The colour label from before macOS had tags: three bits in
//!   `com.apple.FinderInfo`. macOS sets it to the colour of the last tag
//!   that has one, so both have to change together.
//!
//! For a symlink both are the original's, as in Finder. Everything here
//! blocks.

use std::ffi::CStr;
use std::io;
use std::path::Path;

use super::{ColorNames, Tag};
use crate::ops::sys::c_path;

const USER_TAGS: &CStr = c"com.apple.metadata:_kMDItemUserTags";
const FINDER_INFO: &CStr = c"com.apple.FinderInfo";
const FINDER_INFO_LEN: usize = 32;
/// The colour's bits in the low byte of the Finder flags (big-endian, at
/// 8 and 9).
const LABEL_BYTE: usize = 9;
const LABEL_MASK: u8 = 0b0000_1110;

/// What is on a file, exactly: undo puts it back as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stored {
    /// The tag list, each as `name\ncolour`.
    entries: Vec<String>,
    /// The colour label, 0 for none.
    label: u8,
}

impl Stored {
    /// `tags` with the label macOS gives them.
    pub fn from_tags(tags: &[Tag]) -> Stored {
        Stored {
            entries: tags
                .iter()
                .map(|t| format!("{}\n{}", t.name, t.color))
                .collect(),
            label: tags
                .iter()
                .rev()
                .map(|t| t.color)
                .find(|&c| c != 0)
                .unwrap_or(0),
        }
    }

    /// The tags. A file with only a colour label (older macOS, or tagged
    /// by NotFinder up to 0.1.19) has that colour's tag, as in Finder.
    pub fn tags(&self, names: &ColorNames) -> Vec<Tag> {
        if self.entries.is_empty() {
            return names.tag(self.label).into_iter().collect();
        }
        self.entries.iter().map(|e| parse(e)).collect()
    }
}

/// `name\ncolour`; without a colour the tag has none.
fn parse(entry: &str) -> Tag {
    match entry.rsplit_once('\n') {
        Some((name, color)) => Tag::new(name, color.trim().parse().unwrap_or(0)),
        None => Tag::new(entry, 0),
    }
}

/// The tags stored on the item at `path`. A disk that can't keep any has
/// none; a list that can't be read is an error, so it's never replaced.
pub fn load(path: &Path) -> io::Result<Stored> {
    let entries = match get(path, USER_TAGS)? {
        Some(bytes) if !bytes.is_empty() => decode(&bytes)?,
        _ => Vec::new(),
    };
    let label = match get(path, FINDER_INFO)? {
        Some(info) if info.len() > LABEL_BYTE => (info[LABEL_BYTE] & LABEL_MASK) >> 1,
        _ => 0,
    };
    Ok(Stored { entries, label })
}

/// Replace the tags on the item at `path`; the rest of its Finder info
/// (custom icon, hidden extension, …) stays.
pub fn save(path: &Path, stored: &Stored) -> io::Result<()> {
    if stored.entries.is_empty() {
        remove(path, USER_TAGS)?;
    } else {
        set(path, USER_TAGS, &encode(&stored.entries)?)?;
    }
    let old = get(path, FINDER_INFO)?.unwrap_or_default();
    let mut info = old.clone();
    info.resize(FINDER_INFO_LEN, 0);
    info[LABEL_BYTE] = (info[LABEL_BYTE] & !LABEL_MASK) | ((stored.label << 1) & LABEL_MASK);
    if info.iter().all(|&b| b == 0) {
        remove(path, FINDER_INFO)
    } else if info != old {
        set(path, FINDER_INFO, &info)
    } else {
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> io::Result<Vec<String>> {
    plist::from_bytes(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "its tags are in a form NotFinder doesn't know",
        )
    })
}

fn encode(entries: &[String]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    plist::to_writer_binary(&mut bytes, &entries).map_err(io::Error::other)?;
    Ok(bytes)
}

/// An extended attribute; `None` if the item hasn't got it or its disk
/// doesn't have any.
fn get(path: &Path, name: &CStr) -> io::Result<Option<Vec<u8>>> {
    let path = c_path(path)?;
    let mut buf = vec![0u8; 512];
    loop {
        // SAFETY: both strings end in NUL and `buf` has `buf.len()` bytes.
        let n = unsafe {
            libc::getxattr(
                path.as_ptr(),
                name.as_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                0,
                0,
            )
        };
        if n >= 0 {
            buf.truncate(n as usize);
            return Ok(Some(buf));
        }
        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(libc::ENOATTR) | Some(libc::ENOTSUP) => return Ok(None),
            Some(libc::ERANGE) => {
                // SAFETY: as above; without a buffer it answers the size.
                let size = unsafe {
                    libc::getxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0, 0, 0)
                };
                // It may have grown or gone since: look again.
                buf.resize((size.max(0) as usize).max(buf.len() + 1), 0);
            }
            _ => return Err(err),
        }
    }
}

fn set(path: &Path, name: &CStr, value: &[u8]) -> io::Result<()> {
    let path = c_path(path)?;
    // SAFETY: both strings end in NUL and `value` has `value.len()` bytes.
    let rc = unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Take an attribute off; not having it is fine.
fn remove(path: &Path, name: &CStr) -> io::Result<()> {
    let path = c_path(path)?;
    // SAFETY: both strings end in NUL.
    if unsafe { libc::removexattr(path.as_ptr(), name.as_ptr(), 0) } == 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        Some(libc::ENOATTR) | Some(libc::ENOTSUP) => Ok(()),
        _ => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::TagChange;
    use std::fs;
    use std::path::PathBuf;

    fn file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, "x").unwrap();
        path
    }

    fn change(path: &Path, change: TagChange) -> Vec<Tag> {
        let names = ColorNames::default();
        let tags = change.apply(&load(path).unwrap().tags(&names));
        save(path, &Stored::from_tags(&tags)).unwrap();
        load(path).unwrap().tags(&names)
    }

    #[test]
    fn several_tags_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        assert_eq!(load(&path).unwrap(), Stored::default());
        let tags = [
            Tag::new("Grün", 2),
            Tag::new("Client A", 0),
            Tag::new("重要", 6),
        ];
        save(&path, &Stored::from_tags(&tags)).unwrap();
        let stored = load(&path).unwrap();
        assert_eq!(stored.tags(&ColorNames::default()), tags);
        assert_eq!(stored.label, 6);
        assert_eq!(stored.entries[0], "Grün\n2");
    }

    #[test]
    fn the_label_is_the_last_colour() {
        let label = |tags: &[Tag]| Stored::from_tags(tags).label;
        let (red, blue, plain) = (Tag::new("R", 6), Tag::new("B", 4), Tag::new("P", 0));
        assert_eq!(label(&[red.clone(), blue.clone()]), 4);
        assert_eq!(label(&[blue, red.clone(), plain.clone()]), 6);
        assert_eq!(label(&[plain]), 0);
        assert_eq!(label(&[]), 0);
    }

    #[test]
    fn a_colour_on_a_tagged_file_reaches_the_tag_list() {
        // Up to 0.1.19 only the label changed and Finder kept "Red".
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        change(&path, TagChange::Add(Tag::new("Red", 6)));
        let tags = change(&path, TagChange::Add(Tag::new("Blue", 4)));
        assert_eq!(tags, [Tag::new("Red", 6), Tag::new("Blue", 4)]);
        assert_eq!(load(&path).unwrap().label, 4);
        assert_eq!(
            change(&path, TagChange::Remove("Blue".into())),
            [Tag::new("Red", 6)]
        );
        assert_eq!(load(&path).unwrap().label, 6);
        assert!(change(&path, TagChange::RemoveAll).is_empty());
        assert_eq!(get(&path, USER_TAGS).unwrap(), None);
        assert_eq!(get(&path, FINDER_INFO).unwrap(), None);
    }

    #[test]
    fn a_label_alone_is_its_colour_tag() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        let mut info = [0u8; FINDER_INFO_LEN];
        info[LABEL_BYTE] = 6 << 1;
        set(&path, FINDER_INFO, &info).unwrap();
        let german = ColorNames::detect(&["Rot".into()], &[]);
        assert_eq!(load(&path).unwrap().tags(&german), [Tag::new("Rot", 6)]);
        // Adding another keeps it.
        let tags = change(&path, TagChange::Add(Tag::new("Work", 0)));
        assert_eq!(tags, [Tag::new("Red", 6), Tag::new("Work", 0)]);
    }

    #[test]
    fn other_finder_info_stays() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        let mut info = [0u8; FINDER_INFO_LEN];
        info[..4].copy_from_slice(b"TEXT");
        info[8] = 0x04; // custom icon
        info[LABEL_BYTE] = 0x01;
        set(&path, FINDER_INFO, &info).unwrap();
        change(&path, TagChange::Add(Tag::new("Red", 6)));
        let mut tagged = info;
        tagged[LABEL_BYTE] = 0x01 | (6 << 1);
        assert_eq!(get(&path, FINDER_INFO).unwrap().unwrap(), tagged);
        change(&path, TagChange::RemoveAll);
        assert_eq!(get(&path, FINDER_INFO).unwrap().unwrap(), info);
    }

    #[test]
    fn long_lists_and_unreadable_ones() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        let tags: Vec<Tag> = (0..200).map(|i| Tag::new(format!("tag {i}"), 0)).collect();
        save(&path, &Stored::from_tags(&tags)).unwrap();
        assert_eq!(load(&path).unwrap().tags(&ColorNames::default()), tags);
        set(&path, USER_TAGS, b"not a list").unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(parse("Old"), Tag::new("Old", 0));
    }

    #[test]
    fn folders_symlinks_and_missing_items() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Folder");
        fs::create_dir(&folder).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        change(&link, TagChange::Add(Tag::new("Red", 6)));
        assert_eq!(
            load(&folder).unwrap().tags(&ColorNames::default()),
            [Tag::new("Red", 6)]
        );
        let gone = load(&dir.path().join("gone")).unwrap_err();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }
}
