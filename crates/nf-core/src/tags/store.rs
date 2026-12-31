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

use nf_i18n::tr;

use super::colors::{real_color, GRAY};
use super::{ColorNames, Tag};
use crate::xattr::{self, Links};

const USER_TAGS: &CStr = c"com.apple.metadata:_kMDItemUserTags";
const FINDER_INFO: &CStr = c"com.apple.FinderInfo";
const FINDER_INFO_LEN: usize = 32;
/// `kHasCustomIcon` in the Finder flags.
const CUSTOM_ICON_BYTE: usize = 8;
const CUSTOM_ICON: u8 = 0x04;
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
    /// From the two attributes, each `None` if the item hasn't got it.
    fn from_attributes(tags: Option<&[u8]>, info: Option<&[u8]>) -> io::Result<Stored> {
        let entries = match tags {
            Some(bytes) if !bytes.is_empty() => decode(bytes)?,
            _ => Vec::new(),
        };
        let label = info
            .and_then(|info| info.get(LABEL_BYTE))
            .map_or(0, |b| (b & LABEL_MASK) >> 1);
        Ok(Stored { entries, label })
    }

    /// `tags` with the label macOS gives them.
    pub fn from_tags(tags: &[Tag]) -> Stored {
        Stored {
            entries: tags.iter().map(|t| entry(&t.name, t.color)).collect(),
            label: tags
                .iter()
                .rev()
                .map(|t| t.color)
                .find(|&c| c != 0)
                .unwrap_or(0),
        }
    }

    /// The tags, in the colours Finder shows (see `colors.rs`). A file with
    /// only a colour label (older macOS, or tagged by NotFinder up to
    /// 0.1.19) has that colour's tag, as in Finder.
    pub fn tags(&self, names: &ColorNames) -> Vec<Tag> {
        if self.entries.is_empty() {
            return names.tag(self.label).into_iter().collect();
        }
        let mut tags: Vec<Tag> = self.entries.iter().map(|e| parse(e)).collect();
        for tag in &mut tags {
            tag.color = real_color(&tag.name, tag.color);
        }
        tags
    }

    /// Whether this is what `written` became: the same, or with its colours
    /// turned gray by iCloud Drive (see `colors.rs`).
    pub fn is_still(&self, written: &Stored) -> bool {
        self == written || *self == written.grayed()
    }

    fn grayed(&self) -> Stored {
        let gray = |color: u8| if color == 0 { 0 } else { GRAY };
        Stored {
            entries: self
                .entries
                .iter()
                .map(|e| parse(e))
                .map(|t| entry(&t.name, gray(t.color)))
                .collect(),
            label: gray(self.label),
        }
    }
}

fn entry(name: &str, color: u8) -> String {
    format!("{name}\n{color}")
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
    let tags = xattr::get(path, USER_TAGS, Links::Follow)?;
    let info = xattr::get(path, FINDER_INFO, Links::Follow)?;
    Stored::from_attributes(tags.as_deref(), info.as_deref())
}

/// The tags of the item at `path`, as Finder shows them; none if they can't
/// be read. Blocks.
pub fn read(path: &Path) -> Vec<Tag> {
    load(path).map_or_else(
        |_| Vec::new(),
        |stored| stored.tags(ColorNames::of_this_mac()),
    )
}

/// What a listing shows of an item's Finder attributes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub custom_icon: bool,
    pub tags: Vec<Tag>,
}

/// The custom-icon flag and the tags, for listings of many items: it asks
/// which attributes there are first, and most items have neither. That is
/// one call instead of two, and several times faster than asking for an
/// attribute an item hasn't got. What can't be read counts as not there.
pub fn shown(path: &Path, is_symlink: bool) -> Shown {
    let Ok(own) = xattr::names(path, Links::Keep) else {
        return Shown::default();
    };
    let read = |name: &CStr| match own.has(name) {
        true => xattr::get(path, name, Links::Keep).ok().flatten(),
        false => None,
    };
    let info = read(FINDER_INFO);
    // A symlink has its own icon but its original's tags.
    let stored = if is_symlink {
        load(path)
    } else {
        Stored::from_attributes(read(USER_TAGS).as_deref(), info.as_deref())
    };
    Shown {
        custom_icon: info
            .and_then(|info| info.get(CUSTOM_ICON_BYTE).copied())
            .is_some_and(|b| b & CUSTOM_ICON != 0),
        tags: match stored {
            Ok(stored) if stored != Stored::default() => stored.tags(ColorNames::of_this_mac()),
            _ => Vec::new(),
        },
    }
}

/// Replace the tags on the item at `path`; the rest of its Finder info
/// (custom icon, hidden extension, …) stays.
pub fn save(path: &Path, stored: &Stored) -> io::Result<()> {
    if stored.entries.is_empty() {
        xattr::remove(path, USER_TAGS)?;
    } else {
        xattr::set(path, USER_TAGS, &encode(&stored.entries)?)?;
    }
    let old = xattr::get(path, FINDER_INFO, Links::Follow)?.unwrap_or_default();
    let mut info = old.clone();
    info.resize(FINDER_INFO_LEN, 0);
    info[LABEL_BYTE] = (info[LABEL_BYTE] & !LABEL_MASK) | ((stored.label << 1) & LABEL_MASK);
    if info.iter().all(|&b| b == 0) {
        xattr::remove(path, FINDER_INFO)
    } else if info != old {
        xattr::set(path, FINDER_INFO, &info)
    } else {
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> io::Result<Vec<String>> {
    plist::from_bytes(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            tr("its tags are in a form NotFinder doesn't know"),
        )
    })
}

fn encode(entries: &[String]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    plist::to_writer_binary(&mut bytes, &entries).map_err(io::Error::other)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::TagChange;
    use std::fs;
    use std::path::PathBuf;
    use xattr::set;

    fn file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, "x").unwrap();
        path
    }

    fn get(path: &Path, name: &CStr) -> io::Result<Option<Vec<u8>>> {
        xattr::get(path, name, Links::Follow)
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

    /// What iCloud Drive makes of the tags on a file.
    fn sync_to_icloud(path: &Path) {
        save(path, &load(path).unwrap().grayed()).unwrap();
    }

    #[test]
    fn colours_turned_gray_by_icloud_drive_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        let tags = [Tag::new("Red", 6), Tag::new("Later", 0)];
        save(&path, &Stored::from_tags(&tags)).unwrap();
        sync_to_icloud(&path);
        let stored = load(&path).unwrap();
        assert_eq!(stored.entries, ["Red\n1", "Later\n0"]);
        assert_eq!(stored.label, GRAY);
        assert_eq!(stored.tags(&ColorNames::default()), tags);
        assert_eq!(shown(&path, false).tags, tags);
        // Another change writes the right ones.
        change(&path, TagChange::Add(Tag::new("Blue", 4)));
        let stored = load(&path).unwrap();
        assert_eq!(stored.entries, ["Red\n6", "Later\n0", "Blue\n4"]);
    }

    #[test]
    fn turning_gray_is_not_a_change_but_other_tags_are() {
        let written = Stored::from_tags(&[Tag::new("Red", 6), Tag::new("Later", 0)]);
        assert!(written.is_still(&written));
        assert!(written.grayed().is_still(&written));
        assert!(!written.is_still(&written.grayed()));
        for tags in [
            vec![Tag::new("Red", 4), Tag::new("Later", 0)],
            vec![Tag::new("Red", GRAY)],
            vec![],
        ] {
            assert!(!Stored::from_tags(&tags).is_still(&written));
        }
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

    #[test]
    fn listings_see_the_icon_flag_and_the_tags() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        assert_eq!(shown(&path, false), Shown::default());
        // Another attribute changes nothing.
        set(&path, c"com.apple.quarantine", b"0081;0;x;").unwrap();
        assert_eq!(shown(&path, false), Shown::default());
        let tags = [Tag::new("Later", 0), Tag::new("Red", 6)];
        save(&path, &Stored::from_tags(&tags)).unwrap();
        let with = |custom_icon, tags: &[Tag]| Shown {
            custom_icon,
            tags: tags.to_vec(),
        };
        assert_eq!(shown(&path, false), with(false, &tags));
        // The flag and the label share an attribute.
        let mut info = [0u8; FINDER_INFO_LEN];
        info[CUSTOM_ICON_BYTE] = CUSTOM_ICON;
        info[LABEL_BYTE] = 4 << 1;
        set(&path, FINDER_INFO, &info).unwrap();
        assert_eq!(shown(&path, false), with(true, &tags));
        // Only a label: that colour's tag.
        xattr::remove(&path, USER_TAGS).unwrap();
        assert_eq!(shown(&path, false), with(true, &[Tag::new("Blue", 4)]));
        // An unreadable list and an item that is gone have none.
        set(&path, USER_TAGS, b"not a list").unwrap();
        assert_eq!(shown(&path, false), with(true, &[]));
        assert_eq!(read(&path), []);
        assert_eq!(shown(&dir.path().join("gone"), false), Shown::default());
        assert_eq!(read(&dir.path().join("gone")), []);
    }

    #[test]
    fn a_symlink_shows_its_originals_tags_but_its_own_icon() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "a.txt");
        let mut info = [0u8; FINDER_INFO_LEN];
        info[CUSTOM_ICON_BYTE] = CUSTOM_ICON;
        info[LABEL_BYTE] = 6 << 1;
        set(&path, FINDER_INFO, &info).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert_eq!(read(&link), [Tag::new("Red", 6)]);
        let link = shown(&link, true);
        assert_eq!(link.tags, [Tag::new("Red", 6)]);
        assert!(!link.custom_icon);
        let broken = dir.path().join("broken");
        std::os::unix::fs::symlink(dir.path().join("gone"), &broken).unwrap();
        assert_eq!(shown(&broken, true), Shown::default());
    }
}
