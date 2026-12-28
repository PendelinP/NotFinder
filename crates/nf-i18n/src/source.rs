//! Reads the app's source code for the texts it shows, to compare them with
//! a translation file. Used by the tests and the `untranslated` example.

use std::path::{Path, PathBuf};

use crate::infoplist;
use crate::literal::unescape;
pub use crate::literal::{placeholders, Placeholder};

/// A string literal in the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// From the root of the repository.
    pub file: PathBuf,
    /// From 1.
    pub line: usize,
    pub text: String,
    /// It is the first argument of `tr(` or `tf!(` (or the second one of
    /// `tr_in(`), in the Swift helpers of `text(`, so it needs a translation.
    pub translated: bool,
    /// The first argument of `tr_in(`.
    pub context: Option<String>,
}

/// Every string literal in the crates' `src` folders and in the helpers
/// outside comments, and the texts of Info.plist.
pub fn texts() -> Vec<Text> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let mut files = Vec::new();
    for dir in std::fs::read_dir(root.join("crates")).into_iter().flatten() {
        let dir = dir.unwrap().path();
        // The other texts of these crates are examples.
        if dir.ends_with("nf-i18n") {
            files.extend(["src/format.rs", "src/language.rs"].map(|file| dir.join(file)));
        } else if !dir.ends_with("nf-i18n-macros") {
            source_files(&dir.join("src"), &mut files);
        }
    }
    source_files(&root.join("helpers"), &mut files);
    files.push(root.join("packaging/Info.plist.in"));
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("{} can't be read: {e}", file.display()));
        found.extend(texts_in(&source, file.strip_prefix(root).unwrap()));
    }
    found
}

fn source_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "swift") {
            files.push(path);
        }
    }
}

fn texts_in(source: &str, file: &Path) -> Vec<Text> {
    match file.extension().and_then(|e| e.to_str()) {
        Some("rs") => literals(source, file, &["tr", "tf!"]),
        Some("swift") => literals(source, file, &["text"]),
        _ => infoplist::texts(source)
            .into_iter()
            .map(|text| Text {
                file: file.to_path_buf(),
                line: text.line,
                text: text.english,
                translated: true,
                context: None,
            })
            .collect(),
    }
}

/// The string literals of `source`; the first argument of `functions` is
/// translated.
fn literals(source: &str, file: &Path, functions: &[&str]) -> Vec<Text> {
    let mut found: Vec<Text> = Vec::new();
    let mut at = 0;
    // The literal before this one.
    let mut previous = 0..0;
    while let Some((start, end)) = next_literal(source, at) {
        at = end;
        let Some(text) = unescape(&source[start..end]) else {
            continue;
        };
        let before = source[..start].trim_end();
        let second = before
            .strip_suffix(',')
            .is_some_and(|b| b.trim_end().len() == previous.end);
        let context = found
            .last()
            .filter(|_| second && called_by(&source[..previous.start], "tr_in"))
            .map(|hint| hint.text.clone());
        found.push(Text {
            file: file.to_path_buf(),
            line: source[..start].matches('\n').count() + 1,
            text,
            translated: context.is_some() || functions.iter().any(|f| called_by(before, f)),
            context,
        });
        previous = start..end;
    }
    found
}

/// `before` ends with a call of `name`: `tr(` but not `attr(`.
fn called_by(before: &str, name: &str) -> bool {
    before
        .trim_end()
        .strip_suffix('(')
        .and_then(|b| b.strip_suffix(name))
        .is_some_and(|b| !b.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// The next `"…"` or `r"…"` from `at` on, past comments and characters.
fn next_literal(source: &str, at: usize) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    let mut i = at;
    while i < bytes.len() {
        let rest = &source.as_bytes()[i..];
        match bytes[i] {
            b'/' if rest.starts_with(b"//") => {
                i += rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
            }
            b'/' if rest.starts_with(b"/*") => {
                i += find(rest, b"*/").map_or(rest.len(), |p| p + 2);
            }
            b'\'' if rest.starts_with(b"'\\") => {
                i += 3 + rest[3..].iter().position(|b| *b == b'\'').unwrap_or(0) + 1;
            }
            b'\'' if rest.starts_with(b"'\"'") => i += 3,
            b'r' if !part_of_a_name(bytes, i) => {
                let hashes = rest[1..].iter().take_while(|b| **b == b'#').count();
                if rest.get(1 + hashes) != Some(&b'"') {
                    i += 1;
                    continue;
                }
                let close = [b"\"".as_slice(), &vec![b'#'; hashes]].concat();
                let end = find(&rest[2 + hashes..], &close)?;
                return Some((i, i + 2 + hashes + end + close.len()));
            }
            b'"' => {
                let mut end = i + 1;
                while end < bytes.len() && bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                return (end < bytes.len()).then_some((i, end + 1));
            }
            _ => i += 1,
        }
    }
    None
}

fn part_of_a_name(bytes: &[u8], at: usize) -> bool {
    at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_')
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_texts_that_are_shown() {
        let source = r##"
// tr("in a comment")
let quote = '"';
let a = tr("New Tab");
let b = tf!(
    "Renamed \u{201c}{old}\u{201d} \
     here", old = x);
let c = tr_in("view", "Icons");
let d = attr("id"); let e = r#"a "raw" one"#;
let f = '\''; menu("plain")
"##;
        let found = texts_in(source, Path::new("x.rs"));
        let shown: Vec<(&str, usize, Option<&str>)> = found
            .iter()
            .filter(|t| t.translated)
            .map(|t| (t.text.as_str(), t.line, t.context.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                ("New Tab", 4, None),
                ("Renamed “{old}” here", 6, None),
                ("Icons", 8, Some("view")),
            ]
        );
        let all: Vec<&str> = found.iter().map(|t| t.text.as_str()).collect();
        assert!(all.contains(&"a \"raw\" one"));
        assert!(all.contains(&"plain"));
        assert!(!all.contains(&"in a comment"));
    }

    #[test]
    fn finds_the_texts_of_the_helpers() {
        let source = r##"
// It isn't text("in a comment")
fail("usage: \(name) <path>")
fail(text("“{name}” doesn't exist", ["name": url.lastPathComponent]))
"##;
        let found = texts_in(source, Path::new("x.swift"));
        let shown: Vec<_> = found.iter().filter(|t| t.translated).collect();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].text, "“{name}” doesn't exist");
        assert_eq!(shown[0].line, 4);
    }
}
