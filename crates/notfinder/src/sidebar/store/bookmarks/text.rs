//! How bookmarks are written in `bookmarks.json` (spec 13 "The bookmarks
//! file"). Pure: text in, text out.
//!
//! People keep this file under version control and write it with scripts, so
//! NotFinder only touches what it changes: every entry keeps its own text
//! (`~`, spelling, fields NotFinder doesn't know), and so does everything
//! around the list ([`Frame`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::value::RawValue;

use super::Bookmark;

/// The text around the entries.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Up to and including the `[`.
    head: String,
    /// Blanks between the `[` and the first entry.
    first: String,
    /// Blanks before every other entry, unless it has its own.
    gap: String,
    /// Blanks between the last entry and the `]`.
    last: String,
    /// From the `]` on.
    tail: String,
}

impl Default for Frame {
    fn default() -> Self {
        Frame::around("{\n  \"paths\": [", "]\n}\n")
    }
}

impl Frame {
    /// A list with one entry per line.
    fn around(head: impl Into<String>, tail: impl Into<String>) -> Self {
        Frame {
            head: head.into(),
            first: "\n    ".into(),
            gap: "\n    ".into(),
            last: "\n  ".into(),
            tail: tail.into(),
        }
    }

    /// The file with these entries: the text of each, and the blanks before
    /// it if they aren't the usual ones.
    pub fn write<'a>(
        &self,
        entries: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    ) -> String {
        let mut out = self.head.clone();
        let mut empty = true;
        for (text, gap) in entries {
            if empty {
                out.push_str(&self.first);
            } else {
                out.push(',');
                out.push_str(gap.unwrap_or(&self.gap));
            }
            empty = false;
            out.push_str(text);
        }
        if !empty {
            out.push_str(&self.last);
        }
        out.push_str(&self.tail);
        out
    }
}

/// One entry: its text, and the blanks before it if they are unusual.
pub type EntryText = (String, Option<String>);

/// Take the file apart: what is around the list, and the entries.
pub fn read(text: &str) -> Result<(Frame, Vec<EntryText>), String> {
    let top: BTreeMap<String, &RawValue> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let start = |raw: &RawValue| raw.get().as_ptr() as usize - text.as_ptr() as usize;
    let Some(list) = top.get("paths") else {
        // Other fields only: the list goes behind them.
        let end = text.rfind('}').ok_or("expected an object")?;
        let comma = if top.is_empty() { "" } else { "," };
        let head = format!("{}{comma}\n  \"paths\": [", text[..end].trim_end());
        let tail = format!("]\n{}", &text[end..]);
        return Ok((Frame::around(head, tail), Vec::new()));
    };
    let (from, to) = (start(list), start(list) + list.get().len());
    let items: Vec<&RawValue> = match list.get() {
        "null" => Vec::new(),
        list => serde_json::from_str(list).map_err(|_| "“paths” isn't a list".to_string())?,
    };
    let (Some(head), Some(tail)) = (items.first(), items.last()) else {
        let (head, tail) = (format!("{}[", &text[..from]), format!("]{}", &text[to..]));
        return Ok((Frame::around(head, tail), Vec::new()));
    };
    let (head, tail) = (start(head), start(tail) + tail.get().len());
    // What is between two entries, without the comma.
    let gaps: Vec<&str> = items
        .windows(2)
        .map(|pair| &text[start(pair[0]) + pair[0].get().len()..start(pair[1])])
        .map(|between| between.split_once(',').map_or("", |(_, gap)| gap))
        .collect();
    let first = &text[from + 1..head];
    // Not the blank line that someone put between two groups.
    let gap = gaps.iter().min_by_key(|gap| gap.len()).copied();
    let gap = gap.unwrap_or(if first.contains('\n') { first } else { " " });
    let frame = Frame {
        head: text[..=from].into(),
        first: first.into(),
        gap: gap.into(),
        last: text[tail..to - 1].into(),
        tail: text[to - 1..].into(),
    };
    let own = |i: usize| Some(gaps[i.checked_sub(1)?]).filter(|own| *own != gap);
    let entries = items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.get().to_string(), own(i).map(String::from)))
        .collect();
    Ok((frame, entries))
}

/// The bookmark an entry stands for: a path, or an object with a path and
/// maybe a name. `None` for anything else.
pub fn bookmark(entry: &str, home: &Path) -> Option<Bookmark> {
    let (path, name) = path_and_name(entry)?;
    Some(Bookmark {
        path: expand(&path, home)?,
        name: name.as_deref().and_then(clean_name),
    })
}

fn path_and_name(entry: &str) -> Option<(String, Option<String>)> {
    #[derive(Deserialize)]
    struct Fields {
        path: String,
        #[serde(default)]
        name: serde_json::Value,
    }
    if let Ok(path) = serde_json::from_str::<String>(entry) {
        return Some((path, None));
    }
    let fields: Fields = serde_json::from_str(entry).ok()?;
    Some((fields.path, fields.name.as_str().map(String::from)))
}

/// Whether the entry's path starts at `~`.
pub fn uses_tilde(entry: &str) -> bool {
    path_and_name(entry).is_some_and(|(path, _)| path.starts_with('~'))
}

/// `~` is the home folder. Anything that isn't a full path then (`docs`,
/// `~anna`) is no bookmark.
fn expand(path: &str, home: &Path) -> Option<PathBuf> {
    let path = if path == "~" {
        home.to_path_buf()
    } else if let Some(rest) = path.strip_prefix("~/") {
        home.join(rest.trim_start_matches('/'))
    } else {
        PathBuf::from(path)
    };
    // The same folder is the same path, with or without a slash at its end.
    path.is_absolute().then(|| path.components().collect())
}

/// A name as it is shown: on one line. Blanks at its start stay, people indent
/// bookmarks with them (#98), those at its end don't. `None` for a blank one,
/// which means the folder's own.
pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

/// A new entry for `path`, starting at `~` if `tilde` and it is in `home`.
/// `None` if the path can't be written as text.
pub fn entry(path: &Path, home: &Path, tilde: bool) -> Option<String> {
    let full = path.to_str()?;
    Some(if tilde {
        json(&nf_core::places::abbreviate_home(path, home))
    } else {
        json(full)
    })
}

/// `entry` with another name, or without one.
pub fn renamed(entry: &str, name: Option<&str>) -> String {
    let Ok(fields) = serde_json::from_str::<BTreeMap<String, &RawValue>>(entry) else {
        // Just a path.
        return match name {
            Some(name) => format!("{{ \"path\": {entry}, \"name\": {} }}", json(name)),
            None => entry.to_string(),
        };
    };
    let start = |raw: &RawValue| raw.get().as_ptr() as usize - entry.as_ptr() as usize;
    let (path, old) = (fields.get("path"), fields.get("name"));
    match (name, old, path) {
        (Some(name), Some(old), _) => {
            let (from, to) = (start(old), start(old) + old.get().len());
            format!("{}{}{}", &entry[..from], json(name), &entry[to..])
        }
        (Some(name), None, Some(path)) => {
            let to = start(path) + path.get().len();
            let (head, tail) = entry.split_at(to);
            format!("{head}, \"name\": {}{tail}", json(name))
        }
        (None, _, Some(path)) if fields.keys().all(|key| key == "path" || key == "name") => {
            path.get().to_string()
        }
        (None, Some(_), _) => {
            // The other fields stay, in their order.
            let mut rest: Vec<_> = fields.iter().filter(|(key, _)| *key != "name").collect();
            rest.sort_by_key(|(_, value)| start(value));
            let rest: Vec<String> = rest
                .iter()
                .map(|(key, value)| format!("{}: {}", json(key), value.get()))
                .collect();
            format!("{{ {} }}", rest.join(", "))
        }
        _ => entry.to_string(),
    }
}

fn json(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/anna";

    fn mark(entry: &str) -> Option<(String, Option<String>)> {
        let mark = bookmark(entry, Path::new(HOME))?;
        Some((mark.path.display().to_string(), mark.name))
    }

    fn rewritten(text: &str) -> String {
        let (frame, entries) = read(text).unwrap();
        frame.write(entries.iter().map(|(t, gap)| (t.as_str(), gap.as_deref())))
    }

    #[test]
    fn what_an_entry_stands_for() {
        let some = |path: &str, name: Option<&str>| Some((path.into(), name.map(String::from)));
        assert_eq!(mark(r#""/a/b""#), some("/a/b", None));
        assert_eq!(mark(r#""~""#), some("/Users/anna", None));
        assert_eq!(mark(r#""~/a/""#), some("/Users/anna/a", None));
        assert_eq!(mark(r#""~//a""#), some("/Users/anna/a", None));
        let named = r#"{ "path": "~/a", "name": "Dropbox/a" }"#;
        assert_eq!(mark(named), some("/Users/anna/a", Some("Dropbox/a")));
        // No name, a blank one and one that isn't text: the folder's own.
        assert_eq!(mark(r#"{"path": "/a"}"#), some("/a", None));
        assert_eq!(mark(r#"{"path": "/a", "name": "  "}"#), some("/a", None));
        assert_eq!(mark(r#"{"path": "/a", "name": null}"#), some("/a", None));
        assert_eq!(mark(r#"{"path": "/a", "name": 5}"#), some("/a", None));
        let two_lines = r#"{"path": "/a", "name": " A\nB "}"#;
        assert_eq!(mark(two_lines), some("/a", Some(" A B")));
        // Indented, with plain spaces or others.
        for blanks in ["  ", "\u{a0}\u{a0}", "\u{2003}", "\u{202f}"] {
            let entry = format!(r#"{{"path": "/a", "name": "{blanks}A{blanks}"}}"#);
            assert_eq!(mark(&entry), some("/a", Some(&format!("{blanks}A"))));
            let blank = format!(r#"{{"path": "/a", "name": "{blanks}"}}"#);
            assert_eq!(mark(&blank), some("/a", None));
        }
        // No bookmarks.
        for other in [
            r#""a/b""#,
            r#""~bob/a""#,
            r#""""#,
            "5",
            "[]",
            r#"{"name": "A"}"#,
        ] {
            assert_eq!(mark(other), None, "{other}");
        }
    }

    #[test]
    fn untouched_files_stay_the_same() {
        for text in [
            // NotFinder's own, today and until 0.1.26.
            "{\n  \"paths\": [\n    \"/a\",\n    \"/b\"\n  ]\n}\n",
            "{\n  \"paths\": [\n    \"/a\",\n    \"/b\"\n  ]\n}",
            // One line, tabs, jq's objects, a blank line between two groups.
            r#"{"paths":["/a","~/b",{"path":"/c","name":"C"}]}"#,
            r#"{ "paths": [ "/a", "/b" ] }"#,
            "{\n\t\"paths\": [\n\t\t\"/a\",\n\t\t\"/b\"\n\t]\n}\n",
            "{\n  \"paths\": [\n    {\n      \"name\": \"A\",\n      \"path\": \"/a\"\n    }\n  ]\n}\n",
            "{\n  \"paths\": [\n    \"/a\",\n\n    \"/b\",\n    \"/c\"\n  ]\n}\n",
            // Fields and entries NotFinder doesn't know.
            "{ \"by\": \"setup.sh\", \"paths\": [\"/a\", 5, {\"x\": 1}], \"v\": 2 }\n",
            r#"{"paths": []}"#,
        ] {
            assert_eq!(rewritten(text), text);
        }
    }

    #[test]
    fn a_missing_list_is_added() {
        for (text, expected) in [
            ("{}", "{\n  \"paths\": [\n    \"/a\"\n  ]\n}"),
            (
                "{\"v\": 1}\n",
                "{\"v\": 1,\n  \"paths\": [\n    \"/a\"\n  ]\n}\n",
            ),
            ("{\"paths\": null}", "{\"paths\": [\n    \"/a\"\n  ]}"),
        ] {
            let (frame, entries) = read(text).unwrap();
            assert!(entries.is_empty());
            assert_eq!(frame.write([(r#""/a""#, None)]), expected);
        }
    }

    #[test]
    fn broken_files_are_errors() {
        for text in [
            "",
            "{",
            "[\"/a\"]",
            "{\"paths\": \"/a\"}",
            "{\"paths\": [\"/a\",]}",
            "{\"paths\": [\"/a\", \"/b",
            "{\"paths\": [\"/a\"]} }",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn renaming_an_entry() {
        let named = r#"{ "path": "~/a", "name": "Dropbox/\"a\"" }"#;
        assert_eq!(renamed(r#""~/a""#, Some("Dropbox/\"a\"")), named);
        assert_eq!(renamed(named, None), r#""~/a""#);
        assert_eq!(renamed(r#""~/a""#, None), r#""~/a""#);
        assert_eq!(
            renamed(r#"{"name":"A",  "path":"/a"}"#, Some("B")),
            r#"{"name":"B",  "path":"/a"}"#
        );
        assert_eq!(
            renamed(r#"{"path": "/a", "color": 3}"#, Some("B")),
            r#"{"path": "/a", "name": "B", "color": 3}"#
        );
        assert_eq!(
            renamed(r#"{"path": "/a", "name": "A", "color": 3}"#, None),
            r#"{ "path": "/a", "color": 3 }"#
        );
    }

    #[test]
    fn new_entries() {
        let home = Path::new(HOME);
        let new = |path: &str, tilde| entry(Path::new(path), home, tilde).unwrap();
        assert_eq!(new("/Users/anna/a", true), r#""~/a""#);
        assert_eq!(new("/Users/anna/a", false), r#""/Users/anna/a""#);
        assert_eq!(new("/tmp", true), r#""/tmp""#);
    }
}
