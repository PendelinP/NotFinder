//! Web addresses dragged from a browser (issue #167): the address bar, a tab,
//! a bookmark or a link on a page. Finder saves them as a `.webloc` file,
//! which opens the page again, and so does NotFinder.
//!
//! Chrome and Firefox only offer the address and its title. They reach the
//! app as promised files (`promises.rs`), since there is no file yet either.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

/// The pasteboard type of an address.
pub(crate) const ADDRESS: &str = "public.url";
/// Its title.
pub(crate) const TITLE: &str = "public.url-name";

const EXTENSION: &str = ".webloc";
/// Leaves room for the extension and a number in the 255 bytes of a name.
const TITLE_BUDGET: usize = 200;

/// An address of a web page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    address: String,
    title: String,
}

/// The web addresses on a drag's pasteboard. Others, such as `mailto:` or
/// the `message:` of Mail, aren't pages.
pub(crate) fn read(pasteboard: &NSPasteboard) -> Vec<Link> {
    let (address, title) = (NSString::from_str(ADDRESS), NSString::from_str(TITLE));
    let items = pasteboard.pasteboardItems();
    items
        .iter()
        .flat_map(|items| items.iter())
        .filter_map(|item| {
            let title = item.stringForType(&title).map(|t| t.to_string());
            Link::new(
                &item.stringForType(&address)?.to_string(),
                &title.unwrap_or_default(),
            )
        })
        .collect()
}

/// Whether a promised file of this type only holds an address.
pub(crate) fn is_link_file(kind: &str) -> bool {
    kind.ends_with("internet-location") || kind == "webloc"
}

impl Link {
    pub(crate) fn new(address: &str, title: &str) -> Option<Link> {
        let address = address.trim();
        let (scheme, rest) = address.split_once("://")?;
        let is_web = ["http", "https"]
            .iter()
            .any(|web| scheme.eq_ignore_ascii_case(web));
        (is_web && !rest.is_empty()).then(|| Link {
            address: address.to_string(),
            title: title.to_string(),
        })
    }

    /// The server, as browsers show it: `example.com`.
    fn host(&self) -> &str {
        let rest = self.address.split_once("://").map_or("", |(_, rest)| rest);
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        host.strip_prefix("www.").unwrap_or(host)
    }

    /// The name of its file, without the extension: the title, as far as a
    /// file can have it as its name, or else the server.
    fn name(&self) -> String {
        usable(&self.title)
            .or_else(|| usable(self.host()))
            .unwrap_or_else(|| "Link".to_string())
    }

    /// Write its file into `folder`, next to those of other links with the
    /// same title. Returns where it is, or what went wrong.
    pub(crate) fn write(&self, folder: &Path) -> Result<PathBuf, String> {
        self.write_file(folder).map_err(|e| e.to_string())
    }

    fn write_file(&self, folder: &Path) -> io::Result<PathBuf> {
        let mut content = plist::Dictionary::new();
        content.insert("URL".into(), self.address.clone().into());
        let mut bytes = Vec::new();
        plist::to_writer_xml(&mut bytes, &content).map_err(io::Error::other)?;

        let name = self.name();
        let mut number = 1;
        loop {
            let path = folder.join(match number {
                1 => format!("{name}{EXTENSION}"),
                _ => format!("{name} {number}{EXTENSION}"),
            });
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => return file.write_all(&bytes).map(|()| path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(e) => return Err(e),
            }
        }
    }
}

/// `text` as the name of a visible file, or nothing if none of it is left.
/// The signs no name can have become "-", as in Safari.
fn usable(text: &str) -> Option<String> {
    let text: String = text
        .chars()
        .map(|c| match c {
            '/' | ':' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // A dot in front would hide the file.
    let text = text.trim_start_matches(['.', ' ']);
    let mut end = text.len().min(TITLE_BUDGET);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = text[..end].trim_end();
    (!text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(address: &str, title: &str) -> Link {
        Link::new(address, title).unwrap()
    }

    #[test]
    fn only_web_pages() {
        for address in [
            "https://example.com/a?b=c#d",
            "http://localhost:8080",
            " HTTPS://EXAMPLE.COM ",
        ] {
            assert!(Link::new(address, "").is_some(), "{address}");
        }
        for address in [
            "message:%3Cabc@example.com%3E",
            "mailto:someone@example.com",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "https://",
            "example.com",
            "",
        ] {
            assert_eq!(Link::new(address, "Title"), None, "{address}");
        }
    }

    #[test]
    fn the_title_becomes_the_name() {
        let name = |title: &str| link("https://www.example.com/a", title).name();
        assert_eq!(name("Example Domain"), "Example Domain");
        assert_eq!(
            name("(1) Storm Live Updates: Rain/Snow in the South"),
            "(1) Storm Live Updates- Rain-Snow in the South"
        );
        assert_eq!(name("  Two\n lines\t"), "Two lines");
        assert_eq!(name("../../etc"), "-..-etc");
        assert_eq!(name(".hidden"), "hidden");
    }

    #[test]
    fn without_a_title_it_is_the_server() {
        let name = |address: &str| link(address, " . ").name();
        assert_eq!(name("https://www.example.com/a/b"), "example.com");
        assert_eq!(name("http://me@example.com:8080?q"), "example.com-8080");
    }

    #[test]
    fn a_long_title_is_cut_between_characters() {
        let dir = tempfile::tempdir().unwrap();
        let long = link("https://example.com", &"ä€😀".repeat(100));
        assert!(long.name().len() <= TITLE_BUDGET);
        for _ in 0..2 {
            assert!(long.write(dir.path()).unwrap().exists());
        }
    }

    #[test]
    fn the_file_holds_the_address() {
        let dir = tempfile::tempdir().unwrap();
        let address = "https://example.com/?a=1&b=<2>";
        let path = link(address, "Page").write(dir.path()).unwrap();
        assert_eq!(path, dir.path().join("Page.webloc"));
        let content: plist::Dictionary = plist::from_file(&path).unwrap();
        assert_eq!(content["URL"].as_string(), Some(address));
        // Two tabs can have the same title.
        let second = link("https://example.org", "Page").write(dir.path());
        assert_eq!(second.unwrap(), dir.path().join("Page 2.webloc"));
        assert!(link(address, "Page")
            .write(&dir.path().join("gone"))
            .is_err());
    }
}
