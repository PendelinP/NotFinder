//! The Finder tags in use on this Mac, from Spotlight (spec 40 F38).
//!
//! `mdfind -attr` answers with each file's tags, so no file is touched:
//! reading them from the files would make macOS ask for access to
//! Documents, Downloads and so on.

use std::io;

use nf_core::tags::TaggedFile;

use crate::spotlight;

const QUERY: &str = r#"kMDItemUserTags == "*""#;
const TAGS: &str = "   kMDItemUserTags = (";
const LABEL: &str = "   kMDItemFSLabel = ";
/// Tagged files looked at.
const MAX_FILES: usize = 20_000;

/// The tags of every tagged file Spotlight knows. Blocks while `mdfind`
/// runs.
pub fn tagged_files() -> io::Result<Vec<TaggedFile>> {
    let args = [
        "-0",
        "-attr",
        "kMDItemUserTags",
        "-attr",
        "kMDItemFSLabel",
        QUERY,
    ]
    .map(std::ffi::OsStr::new);
    let records = spotlight::run_mdfind_records(&args, MAX_FILES, 0)?;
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
fn parse_record(record: &str) -> Option<TaggedFile> {
    let (_, rest) = record.rsplit_once(TAGS)?;
    if rest.starts_with("null)") {
        return None;
    }
    let names = parse_list(rest);
    let label = rest
        .rsplit_once(LABEL)
        .and_then(|(_, n)| n.trim().parse().ok())
        .unwrap_or(0);
    (!names.is_empty()).then_some(TaggedFile { names, label })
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
            Some(TaggedFile {
                names: vec!["NF Gro\u{308}\u{df}e".into(), "Blau".into()],
                label: 4,
            })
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
        assert_eq!(parse_record("/a   kMDItemUserTags = (null)"), None);
        assert_eq!(parse_record("/a"), None);
        let file = parse_record("/a   kMDItemUserTags = (\n    Work\n)   kMDItemFSLabel = (null)");
        assert_eq!(file.unwrap().label, 0);
    }
}
