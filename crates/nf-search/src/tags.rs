//! Finder tags from Spotlight (spec 40 F38): the ones in use on this Mac,
//! and the tagged items of a folder, for the palette's `tag:`.
//!
//! `mdfind -attr` answers with each file's tags, so no file is touched:
//! reading them from the files would make macOS ask for access to
//! Documents, Downloads and so on.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use nf_core::tags::{ColorNames, Tag, TaggedFile};

use crate::spotlight;

const QUERY: &str = r#"kMDItemUserTags == "*""#;
const TAGS: &str = "   kMDItemUserTags = (";
const LABEL: &str = "   kMDItemFSLabel = ";
/// Tagged files looked at.
pub const MAX_FILES: usize = 20_000;

/// An item Spotlight found, with its tags. Only their names count: it
/// doesn't tell the colour of each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedItem {
    pub path: PathBuf,
    pub tags: Vec<Tag>,
}

/// The tags of every tagged file Spotlight knows. Blocks while `mdfind`
/// runs.
pub fn tagged_files() -> io::Result<Vec<TaggedFile>> {
    let files = ask(&[], QUERY, MAX_FILES)?;
    Ok(files
        .into_iter()
        .map(|(_, file)| file)
        .filter(|file| !file.names.is_empty())
        .collect())
}

/// Up to `max` items below `folder` that match a Spotlight `query`, each
/// with its tags. Blocks while `mdfind` runs.
pub fn items(folder: &Path, query: &str, max: usize) -> io::Result<Vec<TaggedItem>> {
    let canonical = folder.canonicalize().unwrap_or_else(|_| folder.into());
    let found = ask(&["-onlyin".as_ref(), canonical.as_os_str()], query, max)?;
    let names = ColorNames::of_this_mac();
    Ok(found
        .into_iter()
        .map(|(path, file)| TaggedItem {
            path: spotlight::reroot(path, folder, &canonical),
            tags: tags_of(&file, names),
        })
        .collect())
}

/// An item with only a colour label has that colour's tag, as in a listing.
fn tags_of(file: &TaggedFile, names: &ColorNames) -> Vec<Tag> {
    if file.names.is_empty() {
        return names.tag(file.label).into_iter().collect();
    }
    file.names.iter().map(|n| Tag::new(n.clone(), 0)).collect()
}

/// Run `query`; `scope` are `mdfind`'s arguments for where.
fn ask(scope: &[&OsStr], query: &str, max: usize) -> io::Result<Vec<(PathBuf, TaggedFile)>> {
    let mut args = vec![OsStr::new("-0")];
    args.extend(scope);
    args.extend(["-attr", "kMDItemUserTags", "-attr", "kMDItemFSLabel", query].map(OsStr::new));
    let records = spotlight::run_mdfind_records(&args, max, 0)?;
    Ok(records
        .iter()
        .filter_map(|r| parse_record(&String::from_utf8_lossy(r)))
        .collect())
}

/// Parse one record: the path, then
///
/// ```text
///    kMDItemUserTags = (
///     "Client A",
///     Blau
/// )   kMDItemFSLabel = 4
/// ```
///
/// Without tags the list is `(null)`.
fn parse_record(record: &str) -> Option<(PathBuf, TaggedFile)> {
    let (path, rest) = record.rsplit_once(TAGS)?;
    let names = match rest.starts_with("null)") {
        true => Vec::new(),
        false => parse_list(rest),
    };
    let label = rest
        .rsplit_once(LABEL)
        .and_then(|(_, n)| n.trim().parse().ok())
        .unwrap_or(0);
    Some((path.into(), TaggedFile { names, label }))
}

/// The strings of a property list in the old text form, up to its `)`:
/// bare words, or quoted with `\"`, `\\`, `\n` and `\Uxxxx` (UTF-16).
fn parse_list(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            ')' => break,
            '"' => {
                chars.next();
                out.push(parse_quoted(&mut chars));
            }
            c if c.is_whitespace() || c == ',' => {
                chars.next();
            }
            _ => {
                let mut word = String::new();
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !",)".contains(*c)) {
                    word.push(c);
                }
                out.push(word);
            }
        }
    }
    out
}

/// The rest of a quoted string, after its opening quote.
fn parse_quoted(chars: &mut impl Iterator<Item = char>) -> String {
    let mut units: Vec<u16> = Vec::new();
    while let Some(c) = chars.next() {
        let c = match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('U') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    units.extend(u16::from_str_radix(&hex, 16));
                    continue;
                }
                Some('n') => '\n',
                Some('t') => '\t',
                Some(other) => other,
                None => break,
            },
            c => c,
        };
        units.extend(c.encode_utf16(&mut [0; 2]).iter());
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_with_quoted_and_bare_names() {
        let record = "/Users/me/a (1), b.txt   kMDItemUserTags = (\n    \
                      \"NF Gro\\U0308\\U00dfe\",\n    Blau\n)   kMDItemFSLabel = 4";
        assert_eq!(
            parse_record(record),
            Some((
                "/Users/me/a (1), b.txt".into(),
                TaggedFile {
                    names: vec!["NF Gro\u{308}\u{df}e".into(), "Blau".into()],
                    label: 4,
                }
            ))
        );
    }

    #[test]
    fn escapes_and_emoji() {
        assert_eq!(
            parse_list(r#""\Ud83d\Ude80 say \"hi\" (a, b)", x)"#),
            ["🚀 say \"hi\" (a, b)", "x"]
        );
    }

    #[test]
    fn records_without_tags_or_label() {
        let file = |record: &str| parse_record(record).unwrap().1;
        let untagged = file("/a   kMDItemUserTags = (null)   kMDItemFSLabel = 0");
        assert!(untagged.names.is_empty() && untagged.label == 0);
        assert_eq!(parse_record("/a"), None);
        let work = file("/a   kMDItemUserTags = (\n    Work\n)   kMDItemFSLabel = (null)");
        assert_eq!((work.names.len(), work.label), (1, 0));
    }

    #[test]
    fn a_label_alone_is_the_colours_tag() {
        let german = ColorNames::detect(&[], &["de".to_string()]);
        let tags = |record: &str| tags_of(&parse_record(record).unwrap().1, &german);
        let label_only = tags("/a   kMDItemUserTags = (null)   kMDItemFSLabel = 6");
        assert_eq!(label_only, [Tag::new("Rot", 6)]);
        let tagged = tags("/a   kMDItemUserTags = (\n    Work\n)   kMDItemFSLabel = 6");
        assert_eq!(tagged, [Tag::new("Work", 0)]);
        assert!(tags("/a   kMDItemUserTags = (null)   kMDItemFSLabel = 0").is_empty());
    }
}
