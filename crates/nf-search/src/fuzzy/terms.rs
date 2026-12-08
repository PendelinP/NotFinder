//! fzf extended-syntax terms (spec 30 §5 "Query syntax") and matching one
//! term against a haystack with the tightness rule.

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
use nucleo_matcher::{Matcher, Utf32Str};

/// One whitespace-separated part of a fuzzy query.
#[derive(Debug)]
pub(crate) struct Term {
    /// Folded needle without the syntax characters.
    pub needle: String,
    pub kind: AtomKind,
    /// `!abc`: drop entries whose path matches.
    pub negative: bool,
    /// Needle length in graphemes.
    pub len: usize,
    needle_chars: Vec<char>,
    atom: Atom,
}

impl Term {
    fn new(needle: &str, kind: AtomKind, negative: bool) -> Term {
        // Case-insensitive even though both sides are folded: nucleo's
        // case-sensitive ASCII path mishandles anchored atoms.
        let atom = Atom::new(
            needle,
            CaseMatching::Ignore,
            Normalization::Smart,
            kind,
            false,
        );
        Term {
            needle: needle.to_string(),
            kind,
            negative,
            len: crate::fold::grapheme_count(needle),
            needle_chars: needle.chars().collect(),
            atom,
        }
    }

    /// A plain fuzzy term (no syntax).
    pub fn is_plain_fuzzy(&self) -> bool {
        self.kind == AtomKind::Fuzzy && !self.negative
    }

    /// Score this term against `haystack` (folded), or `None`. Fuzzy
    /// matches must be tight (all letters within 2n + 3 characters).
    pub fn score(&self, haystack: &str, matcher: &mut Matcher, buf: &mut Vec<char>) -> Option<u16> {
        let score = self.atom.score(Utf32Str::new(haystack, buf), matcher)?;
        self.is_tight(haystack).then_some(score)
    }

    /// Like [`Term::score`], also collecting grapheme indices of the match.
    pub fn indices(
        &self,
        haystack: &str,
        matcher: &mut Matcher,
        buf: &mut Vec<char>,
        out: &mut Vec<u32>,
    ) -> Option<u16> {
        let mut found = Vec::new();
        let score = self
            .atom
            .indices(Utf32Str::new(haystack, buf), matcher, &mut found)?;
        if !self.is_tight(haystack) {
            return None;
        }
        out.extend(found);
        Some(score)
    }

    fn is_tight(&self, haystack: &str) -> bool {
        if self.kind != AtomKind::Fuzzy || self.len <= 1 {
            return true;
        }
        let window = 2 * self.len + 3;
        if haystack.len() <= window || crate::fold::grapheme_count(haystack) <= window {
            return true;
        }
        match min_window(haystack, &self.needle_chars) {
            Some(width) => width <= window,
            // A plain scan can't find the letters but the scorer matched
            // (normalisation): trust the scorer.
            None => true,
        }
    }
}

/// Length (in chars) of the shortest window of `haystack` that contains
/// `needle` as a subsequence, or `None` if it doesn't.
pub(crate) fn min_window(haystack: &str, needle: &[char]) -> Option<usize> {
    let hay: Vec<char> = haystack.chars().collect();
    let first = *needle.first()?;
    let mut best: Option<usize> = None;
    for start in 0..hay.len() {
        if hay[start] != first {
            continue;
        }
        let mut pos = start + 1;
        let mut end = start;
        for &c in &needle[1..] {
            match hay[pos..].iter().position(|&h| h == c) {
                Some(offset) => {
                    end = pos + offset;
                    pos = end + 1;
                }
                // No later start can match either.
                None => return best,
            }
        }
        let width = end - start + 1;
        if best.is_none_or(|b| width < b) {
            best = Some(width);
            if width == needle.len() {
                break;
            }
        }
    }
    best
}

/// Split a folded query into terms.
pub(crate) fn parse_terms(query: &str) -> Vec<Term> {
    let mut terms = Vec::new();
    for raw in query.split_whitespace() {
        let (negative, rest) = match raw.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, raw),
        };
        let (kind, needle) = if let Some(rest) = rest.strip_prefix('\'') {
            (AtomKind::Substring, rest)
        } else {
            let (prefix, rest) = match rest.strip_prefix('^') {
                Some(r) => (true, r),
                None => (false, rest),
            };
            let (suffix, rest) = match rest.strip_suffix('$') {
                Some(r) if !r.is_empty() => (true, r),
                _ => (false, rest),
            };
            let kind = match (prefix, suffix) {
                (true, true) => AtomKind::Exact,
                (true, false) => AtomKind::Prefix,
                (false, true) => AtomKind::Postfix,
                // fzf: `!abc` is an inverse exact (substring) match.
                (false, false) if negative => AtomKind::Substring,
                (false, false) => AtomKind::Fuzzy,
            };
            (kind, rest)
        };
        if needle.is_empty() {
            continue;
        }
        terms.push(Term::new(needle, kind, negative));
    }
    terms
}

#[cfg(test)]
mod tests {
    use super::*;
    use nucleo_matcher::Config;

    #[test]
    fn syntax() {
        let terms = parse_terms("abc 'd-no ^notes md$ !old ^x$ ! '");
        let kinds: Vec<_> = terms
            .iter()
            .map(|t| (t.needle.as_str(), t.kind, t.negative))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("abc", AtomKind::Fuzzy, false),
                ("d-no", AtomKind::Substring, false),
                ("notes", AtomKind::Prefix, false),
                ("md", AtomKind::Postfix, false),
                ("old", AtomKind::Substring, true),
                ("x", AtomKind::Exact, false),
            ]
        );
    }

    #[test]
    fn windows() {
        let n: Vec<char> = "ab3".chars().collect();
        assert_eq!(min_window("xab3", &n), Some(3));
        assert_eq!(min_window("a....b....3", &n), Some(11));
        assert_eq!(min_window("a.b.3 ab3", &n), Some(3));
        assert_eq!(min_window("ba", &n), None);
    }

    #[test]
    fn tightness_rejects_strewn_letters() {
        let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
        let mut buf = Vec::new();
        let term = parse_terms("ab3").pop().unwrap();
        let long = "a very long book title that happens to contain b and finally 3.pdf";
        assert!(term.score(long, &mut matcher, &mut buf).is_none());
        assert!(term.score("lab3.txt", &mut matcher, &mut buf).is_some());
        let abbrev = parse_terms("fndr2").pop().unwrap();
        assert!(abbrev.score("finder2", &mut matcher, &mut buf).is_some());
    }
}
