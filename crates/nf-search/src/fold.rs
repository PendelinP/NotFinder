//! Folded text (docs/specs/30-search-index-and-palette.md, "Terms"):
//! lowercased and Unicode-composed (NFC), so the decomposed (NFD) names
//! that macOS file systems return compare equal to what the user types.
//!
//! Folding works grapheme by grapheme, so every grapheme of the folded text
//! can be traced back to the bytes of the original it came from (match
//! highlighting). The fuzzy matcher counts graphemes too.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// Lowercase + NFC.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for grapheme in text.graphemes(true) {
        fold_grapheme(grapheme, &mut out);
    }
    out
}

fn fold_grapheme(grapheme: &str, out: &mut String) {
    if grapheme.is_ascii() {
        out.push_str(&grapheme.to_ascii_lowercase());
    } else {
        out.extend(grapheme.to_lowercase().nfc());
    }
}

/// Fold `text` and map every grapheme of the result to the byte range of
/// the original grapheme it came from.
pub fn fold_with_map(text: &str) -> (String, Vec<Range<usize>>) {
    let mut out = String::with_capacity(text.len());
    let mut map = Vec::with_capacity(text.len());
    for (start, grapheme) in text.grapheme_indices(true) {
        let before = out.len();
        fold_grapheme(grapheme, &mut out);
        let produced = out[before..].graphemes(true).count().max(1);
        for _ in 0..produced {
            map.push(start..start + grapheme.len());
        }
    }
    (out, map)
}

/// Number of graphemes, as the fuzzy matcher counts characters.
pub fn grapheme_count(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.graphemes(true).count()
    }
}

/// Turn grapheme indices of a folded text into merged byte ranges of the
/// original, using the map from [`fold_with_map`]. `offset` is added to
/// every index first (a basename inside a path).
pub fn indices_to_ranges(
    indices: &[u32],
    offset: usize,
    map: &[Range<usize>],
) -> Vec<Range<usize>> {
    let mut sorted: Vec<usize> = indices.iter().map(|&i| i as usize + offset).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<Range<usize>> = Vec::new();
    for ix in sorted {
        let Some(range) = map.get(ix) else { continue };
        match out.last_mut() {
            Some(last) if last.end >= range.start => last.end = last.end.max(range.end),
            _ => out.push(range.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_and_composition() {
        assert_eq!(fold("Report.PDF"), "report.pdf");
        // NFD "Café" folds to NFC "café".
        let nfd = "Cafe\u{301}";
        assert_eq!(fold(nfd), "caf\u{e9}");
        assert_eq!(fold("CAF\u{c9}"), "caf\u{e9}");
        assert_eq!(fold("Me\u{301}xico"), "m\u{e9}xico");
    }

    #[test]
    fn map_points_back_to_original_graphemes() {
        let original = "Cafe\u{301}.txt";
        let (folded, map) = fold_with_map(original);
        assert_eq!(folded, "caf\u{e9}.txt");
        assert_eq!(map.len(), grapheme_count(&folded));
        // The é (grapheme 3) covers "e" + combining acute (3 bytes).
        assert_eq!(map[3], 3..6);
        assert_eq!(map[4], 6..7);
    }

    #[test]
    fn ascii_map_is_identity() {
        let (folded, map) = fold_with_map("Docs/Report.pdf");
        assert_eq!(folded, "docs/report.pdf");
        assert_eq!(map[5], 5..6);
    }

    #[test]
    fn indices_merge_into_ranges() {
        let (_, map) = fold_with_map("Report.pdf");
        assert_eq!(indices_to_ranges(&[0, 1, 2], 0, &map), vec![0..3]);
        assert_eq!(indices_to_ranges(&[2, 0], 0, &map), vec![0..1, 2..3]);
        let (_, map) = fold_with_map("Cafe\u{301}");
        assert_eq!(indices_to_ranges(&[3], 0, &map), vec![3..6]);
    }
}
