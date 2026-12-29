//! The texts of `packaging/Info.plist.in`: what macOS shows about the app,
//! such as the questions before NotFinder may read a folder. They are
//! translated like the texts of the code; `packaging/make_app.sh` writes them
//! into the app with the `infoplist` example, where macOS looks for them.

use crate::{language, translation, Language};

/// A text of Info.plist that macOS shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// Its key in `InfoPlist.strings`.
    pub key: String,
    pub english: String,
    /// From 1.
    pub line: usize,
}

/// The texts of `plist` that can be translated.
pub fn texts(plist: &str) -> Vec<Text> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some((key, after_key)) = element(plist, at, "key") {
        at = after_key;
        let Some((value, end)) = element(plist, at, "string") else {
            break;
        };
        // The key has a value of another kind.
        if !plist[at..].trim_start().starts_with("<string>") {
            continue;
        }
        at = end;
        let key = match key {
            // A type of file has its name as the key.
            "CFBundleTypeName" => value,
            "NSHumanReadableCopyright" => key,
            _ if key.ends_with("UsageDescription") => key,
            _ => continue,
        };
        found.push(Text {
            key: key.to_string(),
            english: value.replace("&lt;", "<").replace("&amp;", "&"),
            line: plist[..end].matches('\n').count() + 1,
        });
    }
    found
}

/// The contents of the next `<name>…</name>` from `at` on, and its end.
fn element<'a>(plist: &'a str, at: usize, name: &str) -> Option<(&'a str, usize)> {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    let start = at + plist[at..].find(&open)? + open.len();
    let end = start + plist[start..].find(&close)?;
    Some((&plist[start..end], end + close.len()))
}

/// `InfoPlist.strings` in the language of the interface. A text without a
/// translation isn't in it; macOS then takes the English one of Info.plist.
pub fn strings(plist: &str) -> String {
    let escape = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
    let mut out = format!("/* Info.plist: {} */\n", language().own_name());
    if language() == Language::ENGLISH {
        return out;
    }
    for text in texts(plist) {
        if let Some(translated) = translation(&text.english) {
            let (key, translated) = (escape(&text.key), escape(translated));
            out.push_str(&format!("\"{key}\" = \"{translated}\";\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::with_language;

    const PLIST: &str = "
<key>CFBundleName</key>
<string>NotFinder</string>
<key>NSBonjourServices</key>
<array>
    <string>_smb._tcp</string>
</array>
<key>NSDesktopFolderUsageDescription</key>
<string>No translation: a &amp; b</string>
<key>CFBundleTypeName</key>
<string>Folder</string>
";

    #[test]
    fn the_texts_that_macos_shows() {
        let found: Vec<_> = texts(PLIST)
            .into_iter()
            .map(|text| (text.key, text.english, text.line))
            .collect();
        let text = |key: &str, english: &str, line| (key.to_string(), english.to_string(), line);
        assert_eq!(
            found,
            [
                text(
                    "NSDesktopFolderUsageDescription",
                    "No translation: a & b",
                    9
                ),
                text("Folder", "Folder", 11),
            ]
        );
    }

    #[test]
    fn a_file_for_macos() {
        assert_eq!(strings(PLIST), "/* Info.plist: English */\n");
        with_language(Language::GERMAN, || {
            assert_eq!(
                strings(PLIST),
                "/* Info.plist: Deutsch */\n\"Folder\" = \"Ordner\";\n"
            );
        });
    }
}
