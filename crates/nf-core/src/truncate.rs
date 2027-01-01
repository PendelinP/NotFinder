//! Shortening names to fit a width (spec 40 F35): like Finder, a name too
//! long for its space loses its middle, so the start and the end (a
//! version, a date, the extension) stay visible.

use std::borrow::Cow;

/// The ellipsis that stands for the removed middle.
pub const ELLIPSIS: char = '…';

/// `text` shortened in the middle with "…" so that its width fits `max`.
/// `width` gives the width of one character; a text's width is the sum of
/// its characters' widths. Combining marks, variation selectors and
/// zero-width-joined emoji stay with the character before them, so a cut
/// never leaves a stray accent (macOS often stores "ü" as "u" + "¨").
pub fn truncate_middle(text: &str, max: f32, mut width: impl FnMut(char) -> f32) -> Cow<'_, str> {
    let clusters = clusters(text, &mut width);
    let total: f32 = clusters.iter().map(|c| c.width).sum();
    if total <= max {
        return Cow::Borrowed(text);
    }
    let budget = max - width(ELLIPSIS);
    // `head` clusters from the front, the clusters from `tail` on at the end.
    let (mut head, mut tail) = (0, clusters.len());
    let (mut head_width, mut tail_width) = (0.0, 0.0);
    loop {
        // Grow the shorter half first so both stay about as wide.
        let front_first = head_width <= tail_width;
        let mut grew = false;
        for front in [front_first, !front_first] {
            if head >= tail {
                break;
            }
            let next = if front {
                clusters[head].width
            } else {
                clusters[tail - 1].width
            };
            if head_width + tail_width + next <= budget {
                if front {
                    head += 1;
                    head_width += next;
                } else {
                    tail -= 1;
                    tail_width += next;
                }
                grew = true;
                break;
            }
        }
        if !grew {
            break;
        }
    }
    let head_end = clusters.get(head).map_or(text.len(), |c| c.start);
    let tail_start = clusters.get(tail).map_or(text.len(), |c| c.start);
    Cow::Owned(format!(
        "{}{ELLIPSIS}{}",
        &text[..head_end],
        &text[tail_start..]
    ))
}

/// `path`, an item named by its folder ("Videos/Raw/beach.mov"), shortened
/// so that its width fits `max`: first the folder, and the name only when it
/// doesn't fit without. With the length of the folder and its slash in the
/// result, in bytes.
pub fn truncate_path(
    path: &str,
    max: f32,
    mut width: impl FnMut(char) -> f32,
) -> (Cow<'_, str>, usize) {
    let Some(slash) = path.rfind('/') else {
        return (truncate_middle(path, max, width), 0);
    };
    let (folder, name) = (&path[..slash], &path[slash + 1..]);
    let mut measure = |text: &str| text.chars().map(&mut width).sum::<f32>();
    let name_width = measure(name) + measure("/");
    if measure(folder) + name_width <= max {
        return (Cow::Borrowed(path), slash + 1);
    }
    let least = width(ELLIPSIS);
    let room = (max - name_width).max(least);
    let folder = truncate_middle(folder, room, &mut width);
    let room = max - folder.chars().chain(['/']).map(&mut width).sum::<f32>();
    let name = truncate_middle(name, room, &mut width);
    (Cow::Owned(format!("{folder}/{name}")), folder.len() + 1)
}

/// A character with the marks that belong to it.
struct Cluster {
    start: usize,
    width: f32,
}

fn clusters(text: &str, width: &mut impl FnMut(char) -> f32) -> Vec<Cluster> {
    let mut clusters: Vec<Cluster> = Vec::with_capacity(text.len());
    let mut joined = false;
    for (start, c) in text.char_indices() {
        let w = width(c);
        match clusters.last_mut() {
            Some(last) if joined || attaches(c) => last.width += w,
            _ => clusters.push(Cluster { start, width: w }),
        }
        joined = c == '\u{200D}';
    }
    clusters
}

/// Whether `c` belongs to the character before it.
fn attaches(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}'     // combining diacritical marks
        | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}'
        | '\u{FE00}'..='\u{FE0F}'   // variation selectors
        | '\u{FE20}'..='\u{FE2F}'
        | '\u{200D}'                // zero-width joiner
        | '\u{1F3FB}'..='\u{1F3FF}' // skin tones
        | '\u{E0100}'..='\u{E01EF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character 1 px wide, so widths are character counts.
    fn mono(text: &str, max: f32) -> String {
        truncate_middle(text, max, |_| 1.0).into_owned()
    }

    #[test]
    fn a_name_that_fits_is_kept() {
        assert!(matches!(
            truncate_middle("Roadmap.md", 10.0, |_| 1.0),
            Cow::Borrowed("Roadmap.md")
        ));
        assert_eq!(mono("Roadmap.md", 40.0), "Roadmap.md");
        assert_eq!(mono("", 0.0), "");
    }

    #[test]
    fn the_middle_goes_and_both_ends_stay() {
        let name = "Riverside_Library_Floor_Plan_Level_1_v4.pdf";
        let short = mono(name, 21.0);
        assert_eq!(short, "Riverside_…l_1_v4.pdf");
        assert_eq!(short.chars().count(), 21);
        // Names that differ only near the end stay apart.
        let other = mono("Riverside_Library_Floor_Plan_Level_1_v3.pdf", 21.0);
        assert_ne!(short, other);
    }

    #[test]
    fn folders_that_differ_deep_down_stay_apart() {
        // The folders of issue #144, about as wide as Found in shows them.
        let path = |version| format!("~/business/segment_A/client_G/project_X/version_{version}");
        assert_eq!(
            mono(&path("0.3"), 34.0),
            "~/business/segmen…ct_X/version_0.3"
        );
        for max in 8..path("0.3").len() {
            assert_ne!(
                mono(&path("0.3"), max as f32),
                mono(&path("1.1"), max as f32)
            );
        }
    }

    #[test]
    fn the_result_never_exceeds_the_width() {
        let name = "Meeting notes 2026-12-15 with structural engineer.md";
        for max in 1..name.len() {
            let short = mono(name, max as f32);
            assert!(short.chars().count() <= max, "{max}: {short}");
            assert!(short.contains(ELLIPSIS));
        }
    }

    #[test]
    fn uneven_widths_are_respected() {
        // "W" is 3 px, everything else 1 px.
        let width = |c: char| if c == 'W' { 3.0 } else { 1.0 };
        let short = truncate_middle("WWWWabcdefWWWW", 9.0, width);
        let total: f32 = short.chars().map(width).sum();
        assert!(total <= 9.0, "{short}");
        assert!(short.starts_with('W') && short.ends_with('W'), "{short}");
    }

    #[test]
    fn too_narrow_leaves_only_the_ellipsis() {
        assert_eq!(mono("Quarterly Report.pdf", 1.0), "…");
        assert_eq!(mono("Quarterly Report.pdf", 0.0), "…");
    }

    #[test]
    fn accents_stay_with_their_letter() {
        // "Bürogebäude Übersicht" with decomposed umlauts, as macOS stores them.
        let name = "Bu\u{308}rogeba\u{308}ude U\u{308}bersicht final.pdf";
        for max in 2..name.chars().count() {
            let short = mono(name, max as f32);
            let after = short.split(ELLIPSIS).nth(1).unwrap_or("");
            assert!(!after.starts_with('\u{308}'), "{max}: {short:?}");
            let before = short.split(ELLIPSIS).next().unwrap_or("");
            assert!(!before.ends_with('U'), "{max}: {short:?}");
        }
    }

    #[test]
    fn a_path_loses_its_folder_before_its_name() {
        let path = "Videos/Raw/beach.mov";
        let short = |max: f32| {
            let (short, folder) = truncate_path(path, max, |_| 1.0);
            (short[..folder].to_string(), short[folder..].to_string())
        };
        let parts = |folder: &str, name: &str| (folder.to_string(), name.to_string());
        assert_eq!(short(20.0), parts("Videos/Raw/", "beach.mov"));
        assert_eq!(short(17.0), parts("Vid…Raw/", "beach.mov"));
        assert_eq!(short(11.0), parts("…/", "beach.mov"));
        assert_eq!(short(9.0), parts("…/", "bea…mov"));
        for max in 4..20 {
            let (folder, name) = short(max as f32);
            assert!((folder + &name).chars().count() <= max, "{max}");
        }
        assert_eq!(truncate_path("beach.mov", 6.0, |_| 1.0).1, 0);
        assert_eq!(
            truncate_path("Gr\u{fc}n/\u{e4}.mov", 20.0, |_| 1.0).1,
            "Gr\u{fc}n/".len()
        );
    }

    #[test]
    fn joined_emoji_are_never_split() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let name = format!("{family}{family}{family}{family}");
        let short = mono(&name, 6.0);
        for part in short.split(ELLIPSIS) {
            assert_eq!(part.chars().count() % 5, 0, "{short:?}");
        }
    }
}
