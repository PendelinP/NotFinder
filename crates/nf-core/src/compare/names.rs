//! Which items of the two folders belong together.
//!
//! The same file can be spelled differently on another drive: HFS+, FAT and
//! exFAT answer with decomposed accents ("u" + "¨"), APFS keeps what it was
//! given, Linux servers usually have composed ones. And most Mac drives
//! treat "Photo.JPG" and "photo.jpg" as one name.

use std::collections::{HashMap, VecDeque};

use unicode_normalization::UnicodeNormalization;

use crate::entry::Entry;

/// The positions of an item in the two lists; `None` where it is missing.
pub(super) type Match = (Option<usize>, Option<usize>);

/// Every item of both lists exactly once: the pairs and the items only on
/// the left in the left list's order, then those only on the right.
///
/// The closest spelling wins, so a case-sensitive server that holds both
/// "a.txt" and "A.txt" gets the right one paired.
pub(super) fn pair_up(left: &[Entry], right: &[Entry], case_sensitive: bool) -> Vec<Match> {
    let mut found: Vec<Option<usize>> = vec![None; left.len()];
    let mut taken = vec![false; right.len()];
    let spellings: &[fn(&str) -> String] = if case_sensitive {
        &[str::to_string, composed]
    } else {
        &[str::to_string, composed, folded]
    };
    for spelling in spellings {
        let mut open: HashMap<String, VecDeque<usize>> = HashMap::new();
        for (ix, entry) in right.iter().enumerate().filter(|(ix, _)| !taken[*ix]) {
            open.entry(spelling(&entry.name)).or_default().push_back(ix);
        }
        for (ix, entry) in left.iter().enumerate() {
            if found[ix].is_some() || open.is_empty() {
                continue;
            }
            let other = open.get_mut(&spelling(&entry.name));
            if let Some(other) = other.and_then(VecDeque::pop_front) {
                found[ix] = Some(other);
                taken[other] = true;
            }
        }
    }
    let on_the_left = found.into_iter().enumerate().map(|(ix, r)| (Some(ix), r));
    let only_right = (0..right.len()).filter(|ix| !taken[*ix]);
    on_the_left
        .chain(only_right.map(|ix| (None, Some(ix))))
        .collect()
}

fn composed(name: &str) -> String {
    name.nfc().collect()
}

/// The same for all spellings that most Mac drives take for one name.
pub(super) fn folded(name: &str) -> String {
    name.to_lowercase().nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<Entry> {
        names.iter().map(|n| Entry::synthetic(n, false)).collect()
    }

    fn pairs(left: &[&str], right: &[&str], case_sensitive: bool) -> Vec<Match> {
        pair_up(&files(left), &files(right), case_sensitive)
    }

    #[test]
    fn equal_names_and_the_rest() {
        assert_eq!(
            pairs(&["a", "b", "c"], &["c", "x", "a"], false),
            [
                (Some(0), Some(2)),
                (Some(1), None),
                (Some(2), Some(0)),
                (None, Some(1)),
            ]
        );
        assert_eq!(pairs(&[], &[], false), []);
    }

    #[test]
    fn accents_match_in_both_unicode_forms() {
        let (composed, decomposed) = ("Gr\u{fc}n.txt", "Gru\u{308}n.txt");
        for case_sensitive in [true, false] {
            assert_eq!(
                pairs(&[composed], &[decomposed], case_sensitive),
                [(Some(0), Some(0))]
            );
        }
        assert_eq!(
            pairs(&[composed], &["Grun.txt"], false),
            [(Some(0), None), (None, Some(0))]
        );
        // A Linux server can hold both; each keeps its own counterpart.
        assert_eq!(
            pairs(&[decomposed], &[composed, decomposed], false),
            [(Some(0), Some(1)), (None, Some(0))]
        );
    }

    #[test]
    fn case_counts_only_where_both_drives_tell_it_apart() {
        assert_eq!(
            pairs(&["IMG_1.JPG"], &["img_1.jpg"], false),
            [(Some(0), Some(0))]
        );
        assert_eq!(
            pairs(&["\u{dc}BER"], &["u\u{308}ber"], false),
            [(Some(0), Some(0))]
        );
        assert_eq!(
            pairs(&["IMG_1.JPG"], &["img_1.jpg"], true),
            [(Some(0), None), (None, Some(0))]
        );
    }

    #[test]
    fn the_closest_spelling_wins() {
        assert_eq!(
            pairs(&["a.txt"], &["A.txt", "a.txt"], false),
            [(Some(0), Some(1)), (None, Some(0))]
        );
        assert_eq!(
            pairs(&["README", "readme"], &["readme"], false),
            [(Some(0), None), (Some(1), Some(0))]
        );
    }
}
