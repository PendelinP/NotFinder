//! Natural ("human") ordering of file names, close to Finder's
//! `localizedStandardCompare:`: case-insensitive, and runs of digits compare
//! by numeric value, so `file2` sorts before `file10`.

use std::cmp::Ordering;
use std::iter::Peekable;
use std::str::Chars;

/// Compare two names the way a person would.
///
/// Rules, in order:
/// 1. Split both names into runs of digits and runs of other characters.
/// 2. Digit runs compare by numeric value (any length, no overflow).
/// 3. Other characters compare case-insensitively.
/// 4. Leading zeros only break ties between otherwise equal names, more
///    zeros first (`a01` < `a1`, yet `a1b` < `a01c`); after that the exact
///    original spelling decides, so the order is total and stable.
///
/// Characters compare by code point after case folding; accents are not
/// folded (`é` sorts after `z`), as docs/specs/12-listing-views.md asks.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let primary = compare_chunks(a, b);
    if primary != Ordering::Equal {
        return primary;
    }
    a.cmp(b)
}

fn compare_chunks(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    let mut zero_tiebreak = Ordering::Equal;

    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return zero_tiebreak,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let (da, za) = take_number(&mut ai);
                    let (db, zb) = take_number(&mut bi);
                    let ord = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    if zero_tiebreak == Ordering::Equal {
                        // "x01" before "x1": more leading zeros first.
                        zero_tiebreak = zb.cmp(&za);
                    }
                } else {
                    ai.next();
                    bi.next();
                    let ord = fold(ca).cmp(&fold(cb));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
            }
        }
    }
}

/// Consume a run of ASCII digits. Returns the digits without leading zeros
/// and the number of leading zeros that were skipped.
fn take_number(it: &mut Peekable<Chars<'_>>) -> (String, usize) {
    let mut digits = String::new();
    let mut zeros = 0;
    while let Some(&c) = it.peek() {
        if !c.is_ascii_digit() {
            break;
        }
        it.next();
        if c == '0' && digits.is_empty() {
            zeros += 1;
        } else {
            digits.push(c);
        }
    }
    (digits, zeros)
}

/// Case-fold a single character. Multi-character lowercase forms (rare) use
/// their first character, which is good enough for ordering.
fn fold(c: char) -> char {
    if c.is_ascii() {
        c.to_ascii_lowercase()
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

/// True if `name` starts with `prefix`, ignoring case. Used by
/// type-to-select.
pub fn starts_with_ignore_case(name: &str, prefix: &str) -> bool {
    let mut n = name.chars().map(fold);
    for p in prefix.chars().map(fold) {
        match n.next() {
            Some(c) if c == p => {}
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<&str>) -> Vec<&str> {
        v.sort_by(|a, b| natural_cmp(a, b));
        v
    }

    #[test]
    fn numbers_compare_by_value() {
        assert_eq!(
            sorted(vec!["file10", "file2", "file1", "file20"]),
            vec!["file1", "file2", "file10", "file20"]
        );
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(
            sorted(vec!["beta", "Alpha", "alpha2", "Beta1"]),
            vec!["Alpha", "alpha2", "beta", "Beta1"]
        );
        assert_eq!(natural_cmp("abc", "ABD"), Ordering::Less);
    }

    #[test]
    fn leading_zeros_tiebreak() {
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("a1b", "a01c"), Ordering::Less);
        assert_eq!(natural_cmp("x01", "x2"), Ordering::Less);
        assert_eq!(natural_cmp("x001", "x01"), Ordering::Less);
    }

    #[test]
    fn accents_are_not_folded() {
        assert_eq!(natural_cmp("é", "z"), Ordering::Greater);
    }

    #[test]
    fn total_order_for_case_variants() {
        assert_ne!(natural_cmp("a", "A"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
    }

    #[test]
    fn huge_numbers_do_not_overflow() {
        assert_eq!(
            natural_cmp("v123456789012345678901234567890", "v99"),
            Ordering::Greater
        );
    }

    #[test]
    fn prefixes_sort_first() {
        assert_eq!(natural_cmp("abc", "abcd"), Ordering::Less);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
    }

    #[test]
    fn unicode_case_folding() {
        assert_eq!(natural_cmp("Äpfel", "äpfel2"), Ordering::Less);
        assert!(starts_with_ignore_case("Über", "üb"));
    }

    #[test]
    fn prefix_matching() {
        assert!(starts_with_ignore_case("Documents", "doc"));
        assert!(starts_with_ignore_case("Documents", ""));
        assert!(!starts_with_ignore_case("Doc", "docs"));
        assert!(!starts_with_ignore_case("Desktop", "do"));
    }
}
