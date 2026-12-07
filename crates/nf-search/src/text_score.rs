//! Small name-scoring rules shared by the in-place filter, the palette's
//! path browsing, operator search and the Spotlight fallback
//! (spec 30 §4.2, §6, §8; spec 31 §2). All inputs are folded text.

/// Characters after which a match counts as a word start.
fn is_word_break(c: char) -> bool {
    matches!(c, '/' | ' ' | '_' | '-' | '.')
}

/// Subsequence quality (spec 30 §4.2): walk `name` left to right, greedily
/// matching each character of `query`. `None` if `query` is not a
/// subsequence. Each matched character earns +6 if it directly follows the
/// previous match, +10 at the start of the name or after `/`, space, `_`,
/// `-` or `.`, and loses its index ÷ 4; finally the name length ÷ 8 is
/// subtracted.
pub fn subsequence_quality(name: &str, query: &str) -> Option<i64> {
    let chars: Vec<char> = name.chars().collect();
    let mut score = 0i64;
    let mut pos = 0usize;
    let mut previous: Option<usize> = None;
    for q in query.chars() {
        let ix = (pos..chars.len()).find(|&i| chars[i] == q)?;
        if previous.is_some_and(|p| p + 1 == ix) {
            score += 6;
        }
        if ix == 0 || is_word_break(chars[ix - 1]) {
            score += 10;
        }
        score -= (ix / 4) as i64;
        previous = Some(ix);
        pos = ix + 1;
    }
    score -= (chars.len() / 8) as i64;
    Some(score)
}

/// Query bigrams considered by [`dice`].
const MAX_QUERY_BIGRAMS: usize = 64;

/// Sørensen–Dice coefficient over character bigrams (0…1). Each query
/// bigram can be consumed once; only the first 64 query bigrams count.
pub fn dice(query: &str, name: &str) -> f64 {
    let q: Vec<char> = query.chars().collect();
    let n: Vec<char> = name.chars().collect();
    dice_chars(&q, &n)
}

/// [`dice`] on pre-split characters (the typo pass reuses the query).
pub fn dice_chars(query: &[char], name: &[char]) -> f64 {
    if query.len() < 2 || name.len() < 2 {
        return if query == name && !query.is_empty() {
            1.0
        } else {
            0.0
        };
    }
    let query_bigrams = (query.len() - 1).min(MAX_QUERY_BIGRAMS);
    let mut used = 0u64;
    let mut common = 0usize;
    for pair in name.windows(2) {
        for i in 0..query_bigrams {
            if used & (1 << i) == 0 && query[i] == pair[0] && query[i + 1] == pair[1] {
                used |= 1 << i;
                common += 1;
                break;
            }
        }
    }
    let total = query_bigrams + name.len() - 1;
    2.0 * common as f64 / total as f64
}

/// The in-place filter's name score (spec 31 §2), or `None` when the item
/// is excluded. First matching case wins.
pub fn name_score(name: &str, query: &str) -> Option<i64> {
    let len = (name.len() / 4) as i64;
    if name == query {
        Some(100_000)
    } else if name.starts_with(query) {
        Some(50_000 - len)
    } else if let Some(quality) = subsequence_quality(name, query) {
        Some(10_000 + quality - len)
    } else {
        let similarity = dice(query, name);
        (similarity >= 0.5).then(|| (similarity * 5_000.0) as i64 - len)
    }
}

/// Path browsing score (spec 30 §4.2): every applicable signal adds up.
pub fn browse_score(name: &str, partial: &str) -> i64 {
    let mut score = 0i64;
    if name == partial {
        score += 10_000;
    }
    if name.starts_with(partial) {
        score += 4_000;
    }
    if name.contains(partial) {
        score += 1_500;
    }
    if let Some(quality) = subsequence_quality(name, partial) {
        score += 800 + quality;
    }
    score += (2_000.0 * dice(partial, name)) as i64;
    score - (name.chars().count() / 4) as i64
}

/// The stem of a name: without its last extension. `None` when the name
/// has no extension or starts with its only dot (`.zshrc`).
pub fn stem(name: &str) -> Option<&str> {
    let dot = name.rfind('.')?;
    (dot > 0).then(|| &name[..dot])
}

/// Spotlight name hits (spec 30 §8), scored on the folded basename.
/// `components` is the number of path components. `None` when the query
/// is not a subsequence of the name.
pub fn spotlight_score(name: &str, query: &str, components: usize) -> Option<i64> {
    let mut score = subsequence_quality(name, query)?;
    if name == query {
        score += 100_000;
    } else if stem(name) == Some(query) {
        score += 60_000;
    }
    if name.starts_with(query) {
        score += 5_000;
    } else if name.contains(query) {
        score += 1_500;
    }
    let extra = name.chars().count().saturating_sub(query.chars().count());
    score -= 4 * extra as i64;
    score -= 8 * components as i64;
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_rules() {
        // "doc" in "documents": d at 0 (+10 start), o at 1 (+6), c at 2 (+6),
        // index penalties 0, length 9/8 = 1.
        assert_eq!(
            subsequence_quality("documents", "doc"),
            Some(10 + 6 + 6 - 1)
        );
        assert_eq!(subsequence_quality("documents", "xyz"), None);
        // Word start after '_': "alpha_beta", query "b" at index 6.
        assert_eq!(subsequence_quality("alpha_beta", "b"), Some(10 - 1 - 1));
        assert!(subsequence_quality("dcm", "dcm").is_some());
        assert_eq!(subsequence_quality("ab", ""), Some(0));
    }

    #[test]
    fn dice_similarity() {
        assert!((dice("dcouments", "documents") - 0.625).abs() < 1e-9);
        assert!(dice("documnets", "documents") >= 0.5);
        assert!(dice("xyz", "documents") < 0.1);
        assert_eq!(dice("a", "a"), 1.0);
        assert_eq!(dice("a", "b"), 0.0);
        // A query bigram is consumed once: "aa" vs "aaaa".
        assert!((dice("aa", "aaaa") - 2.0 / 4.0).abs() < 1e-9);
    }

    #[test]
    fn filter_name_scores() {
        assert_eq!(name_score("documents", "documents"), Some(100_000));
        assert_eq!(name_score("documents", "doc"), Some(50_000 - 2));
        let sub = name_score("documents", "dcm").unwrap();
        assert!((10_000..50_000).contains(&sub));
        let typo = name_score("documents", "dcouments").unwrap();
        assert!(typo < 10_000 && typo > 0);
        assert_eq!(name_score("documents", "xyz"), None);
    }

    #[test]
    fn browse_prefers_exact_then_prefix() {
        let exact = browse_score("docs", "docs");
        let prefix = browse_score("docsite", "docs");
        let contains = browse_score("mydocs", "docs");
        let unrelated = browse_score("music", "docs");
        assert!(exact > prefix && prefix > contains && contains > unrelated);
    }

    #[test]
    fn stems() {
        assert_eq!(stem("plan.pdf"), Some("plan"));
        assert_eq!(stem("a.tar.gz"), Some("a.tar"));
        assert_eq!(stem(".zshrc"), None);
        assert_eq!(stem("README"), None);
    }

    #[test]
    fn spotlight_scores() {
        let exact = spotlight_score("plan", "plan", 4).unwrap();
        let stem = spotlight_score("plan.pdf", "plan", 4).unwrap();
        let prefix = spotlight_score("planning.txt", "plan", 4).unwrap();
        assert!(exact > stem && stem > prefix);
        assert_eq!(spotlight_score("xyz", "plan", 1), None);
        let shallow = spotlight_score("planning.txt", "plan", 2).unwrap();
        assert!(shallow > prefix);
    }
}
