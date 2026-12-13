//! Query tokens and the fzf-style term syntax (spec 30 §5 "Query syntax"):
//! `'exact`, `^prefix`, `suffix$`, `^whole$`, `!exclude` and `"a phrase"`.
//! The fuzzy search turns terms into nucleo atoms; the palette's operator
//! search matches them against names as [`NameTerm`]s (spec 30 §4.5).

/// Split `query` on whitespace, keeping a double-quoted part (quotes
/// included) inside one token. An unclosed quote runs to the end.
pub fn tokens(query: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut quoted = false;
    for (i, c) in query.char_indices() {
        if c == '"' {
            quoted = !quoted;
            start.get_or_insert(i);
        } else if c.is_whitespace() && !quoted {
            if let Some(s) = start.take() {
                out.push(&query[s..i]);
            }
        } else {
            start.get_or_insert(i);
        }
    }
    if let Some(s) = start {
        out.push(&query[s..]);
    }
    out
}

/// How a term matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// Letters in order, gaps allowed.
    Fuzzy,
    /// `'abc`, `"a b"` and `!abc`: a substring.
    Contains,
    /// `^abc`.
    Prefix,
    /// `abc$`.
    Suffix,
    /// `^abc$`.
    Exact,
}

/// A token's syntax: `(negative, how, needle)`; `None` when the needle is
/// empty (a lone `!`, `'`, `^` or `""`).
pub fn split(token: &str) -> Option<(bool, Syntax, &str)> {
    let (negative, rest) = match token.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let (how, needle) = if let Some(phrase) = quoted(rest) {
        (Syntax::Contains, phrase)
    } else if let Some(rest) = rest.strip_prefix('\'') {
        (Syntax::Contains, rest)
    } else {
        let (prefix, rest) = match rest.strip_prefix('^') {
            Some(r) => (true, r),
            None => (false, rest),
        };
        let (suffix, rest) = match rest.strip_suffix('$') {
            Some(r) if !r.is_empty() => (true, r),
            _ => (false, rest),
        };
        let how = match (prefix, suffix) {
            (true, true) => Syntax::Exact,
            (true, false) => Syntax::Prefix,
            (false, true) => Syntax::Suffix,
            // fzf: `!abc` is an inverse exact (substring) match.
            (false, false) if negative => Syntax::Contains,
            (false, false) => Syntax::Fuzzy,
        };
        (how, rest)
    };
    (!needle.is_empty()).then_some((negative, how, needle))
}

/// The inside of `"…"` (an unclosed quote counts to the end).
fn quoted(token: &str) -> Option<&str> {
    let inner = token.strip_prefix('"')?;
    Some(inner.strip_suffix('"').unwrap_or(inner))
}

/// A term with syntax, matched against a whole (folded) name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameTerm {
    needle: String,
    how: Syntax,
    negative: bool,
}

impl NameTerm {
    /// The term of `token`, or `None` for a plain fuzzy word (which stays
    /// free text) and empty terms.
    pub fn parse(token: &str) -> Option<NameTerm> {
        let (negative, how, needle) = split(token)?;
        (how != Syntax::Fuzzy).then(|| NameTerm {
            needle: crate::fold::fold(needle),
            how,
            negative,
        })
    }

    /// Whether a name (folded) passes: it matches, or doesn't for `!`.
    pub fn accepts(&self, name: &str) -> bool {
        let found = match self.how {
            Syntax::Contains | Syntax::Fuzzy => name.contains(&self.needle),
            Syntax::Prefix => name.starts_with(&self.needle),
            Syntax::Suffix => name.ends_with(&self.needle),
            Syntax::Exact => name == self.needle,
        };
        found != self.negative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_parts_stay_one_token() {
        assert_eq!(
            tokens(r#"tax "annual report" pdf"#),
            vec!["tax", r#""annual report""#, "pdf"]
        );
        assert_eq!(tokens(r#"in:"My Files" x"#), vec![r#"in:"My Files""#, "x"]);
        assert_eq!(tokens(r#"!"old copy""#), vec![r#"!"old copy""#]);
        assert_eq!(
            tokens(r#"open "to the end"#),
            vec!["open", r#""to the end"#]
        );
        assert_eq!(tokens("  a   b "), vec!["a", "b"]);
    }

    #[test]
    fn name_terms_match_whole_names() {
        let accepts = |token: &str, name: &str| NameTerm::parse(token).unwrap().accepts(name);
        assert!(accepts("^img_", "img_0042.jpg"));
        assert!(!accepts("^img_", "my img_0042.jpg"));
        assert!(accepts("final.pdf$", "report final.pdf"));
        assert!(accepts("^notes.txt$", "notes.txt"));
        assert!(!accepts("^notes$", "notes.txt"));
        assert!(accepts(r#""port fin""#, "report final.pdf"));
        assert!(accepts("!draft", "report.pdf"));
        assert!(!accepts("!draft", "report draft.pdf"));
        assert!(!accepts(r#"!"old copy""#, "a (old copy).txt"));
    }

    #[test]
    fn plain_words_and_empty_terms_are_not_name_terms() {
        assert_eq!(NameTerm::parse("report"), None);
        for empty in ["!", "'", "^", "\"\"", "!\"\""] {
            assert_eq!(NameTerm::parse(empty), None, "{empty}");
        }
    }

    #[test]
    fn needles_are_folded() {
        // Upper case and the decomposed spelling macOS file systems return.
        let term = NameTerm::parse("^Café").unwrap();
        assert!(term.accepts(&crate::fold::fold("CAFE\u{301} menu.pdf")));
        assert!(!term.accepts(&crate::fold::fold("cafe menu.pdf")));
    }
}
