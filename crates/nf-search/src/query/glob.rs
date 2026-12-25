//! `name:` — a wildcard pattern for the whole name (spec 31 §3 "`name:`").

use crate::fold::fold;

/// A folded pattern: `*` is any run of characters, `?` exactly one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameGlob(Vec<char>);

impl NameGlob {
    /// The pattern of a `name:` value (quotes removed); `None` when empty.
    pub fn parse(value: &str) -> Option<NameGlob> {
        let pattern = fold(value.trim_matches('"'));
        (!pattern.is_empty()).then(|| NameGlob(pattern.chars().collect()))
    }

    /// The pattern for Spotlight's `==`, which knows only `*`. It matches
    /// at least what this one does.
    pub fn spotlight_pattern(&self) -> String {
        let mut out = String::new();
        for &c in &self.0 {
            let c = if matches!(c, '?' | '"' | '\\') {
                '*'
            } else {
                c
            };
            if c != '*' || !out.ends_with('*') {
                out.push(c);
            }
        }
        out
    }

    /// Whether the whole (folded) name matches.
    pub fn matches(&self, name: &str) -> bool {
        let name: Vec<char> = name.chars().collect();
        let pattern = &self.0;
        let (mut p, mut n) = (0, 0);
        // Where the last `*` was, and the name position it covers up to.
        let mut star: Option<(usize, usize)> = None;
        while n < name.len() {
            match pattern.get(p) {
                Some('*') => {
                    star = Some((p, n));
                    p += 1;
                }
                Some(&c) if c == '?' || c == name[n] => {
                    p += 1;
                    n += 1;
                }
                _ => match star {
                    // Let the last `*` take one more character.
                    Some((sp, sn)) => {
                        star = Some((sp, sn + 1));
                        p = sp + 1;
                        n = sn + 1;
                    }
                    None => return false,
                },
            }
        }
        pattern[p..].iter().all(|&c| c == '*')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, name: &str) -> bool {
        NameGlob::parse(pattern).unwrap().matches(&fold(name))
    }

    #[test]
    fn wildcards_match_the_whole_name() {
        assert!(matches("IMG_????.jpg", "IMG_0042.JPG"));
        assert!(!matches("IMG_????.jpg", "IMG_42.jpg"));
        assert!(matches("*backup*", "2026 Backup old.zip"));
        assert!(matches("*.log", "app.log"));
        assert!(!matches("*.log", "app.log.gz"));
        assert!(matches("report*2026*.pdf", "report final 2026 v2.pdf"));
        assert!(!matches("report", "report.pdf"));
        assert!(matches("report.pdf", "Report.pdf"));
        assert!(matches("*", ""));
        assert!(matches("a*b*c", "abbbc"));
        assert!(!matches("a*b*c", "abbb"));
    }

    #[test]
    fn quotes_spaces_and_empty_patterns() {
        assert!(matches("\"my *.txt\"", "my notes.txt"));
        assert_eq!(NameGlob::parse("\"\""), None);
    }
}
