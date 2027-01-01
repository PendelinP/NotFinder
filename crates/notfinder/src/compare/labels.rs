//! The words of the comparison (spec 44 "Results"): what each result is
//! called, seen from the copy, and what it means. Every result has a color,
//! a mark and a word, so that nobody has to tell colors apart.

use nf_core::compare::{LeftOut, Status, Summary};
use nf_core::format::group_thousands;
use nf_i18n::{tf, tr, tr_in};

use super::rows::Outcome;
use crate::ui::glyphs::Glyph;

/// The four colors of the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Green: the same on both sides.
    Same,
    /// Yellow: on both sides, but different.
    Different,
    /// Red: only on one side.
    OneSide,
    /// Gray with a dashed line: nobody knows.
    Open,
}

/// A result as it is shown between the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    pub mark: Glyph,
    pub word: &'static str,
    /// The word with its sign, for texts without the mark.
    pub title: &'static str,
    /// The explanation on hover.
    pub meaning: &'static str,
    pub tone: Tone,
}

impl Label {
    /// "Newer: the copy is newer than the master"
    pub fn explanation(&self) -> String {
        format!("{}: {}", self.title, self.meaning)
    }
}

/// What a row's result means, one paragraph each. `subfolders`: the items in
/// the folders are listed already. `by_contents`: see [`label`].
pub fn explanation(result: &Outcome, subfolders: bool, by_contents: bool) -> Vec<String> {
    let Some(label) = label(result.status, by_contents) else {
        return Vec::new();
    };
    let inside = match (result.inside, result.status) {
        (Some(_), Status::NotChecked) if by_contents => {
            tr("not everything inside was compared yet").to_string()
        }
        (Some(_), Status::Same) => tr("everything inside is the same").to_string(),
        (Some(_), Status::DateDiffers) => tr("only dates inside are different").to_string(),
        (Some(_), Status::Unknown) => tr("something inside couldn't be read").to_string(),
        (Some(1), Status::ContentsDiffer) => {
            tr("1 item inside is different or only on one side").to_string()
        }
        (Some(n), Status::ContentsDiffer) if n > 1 => {
            let n = number(n);
            tf!("{n} items inside are different or only on one side")
        }
        _ => return vec![label.explanation()],
    };
    let mut paragraphs = vec![format!("{}: {inside}", label.title)];
    if !subfolders && result.status != Status::Same {
        paragraphs.push(tr("Turn on Subfolders below to see what is inside.").to_string());
    }
    paragraphs
}

/// `None` for system files, which have no row. `by_contents`: someone read
/// the files, instead of going by date and size.
pub fn label(status: Status, by_contents: bool) -> Option<Label> {
    let of = |mark, tone, word, meaning| Label {
        mark,
        word,
        title: word,
        meaning,
        tone,
    };
    let differs = |word, title, meaning| Label {
        title,
        ..of(Glyph::MarkDiffers, Tone::Different, word, meaning)
    };
    Some(match status {
        Status::Same if by_contents => of(
            Glyph::MarkSame,
            Tone::Same,
            tr("Identical"),
            tr("the contents were compared and match"),
        ),
        Status::Same => of(
            Glyph::MarkSame,
            Tone::Same,
            tr("Same"),
            tr("date and size match"),
        ),
        Status::OnlyLeft => of(
            Glyph::MarkMissing,
            Tone::OneSide,
            tr("Missing"),
            tr("in the master, but not in the copy"),
        ),
        Status::OnlyRight => of(
            Glyph::MarkExtra,
            Tone::OneSide,
            tr("Extra"),
            tr("in the copy, but not in the master"),
        ),
        Status::RightNewer => differs(
            tr("Newer"),
            tr("Newer"),
            tr("the copy is newer than the master"),
        ),
        Status::LeftNewer => differs(
            tr("Older"),
            tr("Older"),
            tr("the copy is older than the master"),
        ),
        // The mark in front of them is the ≠.
        Status::SizeDiffers => differs(tr("Size"), tr("≠ Size"), tr("the sizes are different")),
        Status::DateDiffers => {
            differs(tr("Date"), tr("≠ Date"), tr("only the dates are different"))
        }
        Status::ContentsDiffer => differs(
            tr("Differs"),
            tr("Differs"),
            tr("the contents are different"),
        ),
        Status::Renamed => differs(
            tr("Renamed"),
            tr("Renamed"),
            tr("the same contents under another name"),
        ),
        Status::KindDiffers => differs(
            tr("Differs"),
            tr("Differs"),
            tr("a folder on one side, a file on the other"),
        ),
        Status::NotChecked if by_contents => of(
            Glyph::MarkUnchecked,
            Tone::Open,
            tr("Not checked"),
            tr("the contents weren't compared yet"),
        ),
        Status::NotChecked => of(
            Glyph::MarkUnchecked,
            Tone::Open,
            tr("Not checked"),
            tr("the folder is on both sides, but nobody has looked inside yet"),
        ),
        Status::Unknown if by_contents => of(
            Glyph::MarkUnknown,
            Tone::Open,
            tr("Unknown"),
            tr("couldn't be read, or is only in the cloud, so not compared"),
        ),
        Status::Unknown => of(
            Glyph::MarkUnknown,
            Tone::Open,
            tr("Unknown"),
            tr("couldn't be read, so not compared"),
        ),
        Status::Ignored => return None,
    })
}

/// One of the totals below the lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Total {
    pub mark: Glyph,
    pub tone: Tone,
    pub text: String,
    pub meaning: &'static str,
}

/// "51,428": the folders can be large.
pub fn number(n: usize) -> String {
    group_thousands(n as u64)
}

/// The totals below the lists, without those that are zero. While
/// `only_differences` hides what is the same, its total says so.
pub fn totals(summary: &Summary, only_differences: bool, by_contents: bool) -> Vec<Total> {
    let total = |n: usize, status: Status, text: fn(String) -> String| {
        let label = label(status, by_contents).filter(|_| n > 0)?;
        Some(Total {
            mark: label.mark,
            tone: label.tone,
            text: text(number(n)),
            meaning: label.meaning,
        })
    };
    let same: fn(String) -> String = match (by_contents, only_differences) {
        (true, true) => |n| tf!("{n} identical (hidden)"),
        (true, false) => |n| tf!("{n} identical"),
        (false, true) => |n| tf!("{n} same (hidden)"),
        (false, false) => |n| tf!("{n} same"),
    };
    let not_checked: fn(String) -> String = match by_contents {
        // Files, too.
        true => |n| tf!("{n} not checked"),
        false => |n| match &*n {
            "1" => tr("1 folder not checked").to_string(),
            _ => tf!("{n} folders not checked"),
        },
    };
    let different = summary.different + summary.other_date;
    [
        total(summary.same, Status::Same, same),
        total(different, Status::SizeDiffers, |n| tf!("{n} different")).map(|total| Total {
            meaning: match by_contents {
                true => tr("newer, older, or with other contents"),
                false => tr("newer, older, or with another size or date"),
            },
            ..total
        }),
        total(summary.renamed, Status::Renamed, |n| tf!("{n} renamed")),
        total(summary.only_left, Status::OnlyLeft, |n| {
            tr_in("compared folders", "{n} missing").replace("{n}", &n)
        }),
        total(summary.only_right, Status::OnlyRight, |n| tf!("{n} extra")),
        total(summary.not_checked, Status::NotChecked, not_checked),
        total(summary.unknown, Status::Unknown, |n| tf!("{n} unknown")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What the button that selects files leaves out, in a few words: "Left
/// out: 1 newer in the copy, 2 folders on both sides". `None` if it leaves
/// out nothing.
pub fn left_out_line(left_out: &[(LeftOut, usize)]) -> Option<String> {
    let parts: Vec<String> = left_out
        .iter()
        .map(|&(why, n)| left_out_count(why, n))
        .collect();
    let list = parts.join(", ");
    (!parts.is_empty()).then(|| tf!("Left out: {list}"))
}

fn left_out_count(why: LeftOut, n: usize) -> String {
    let one = n == 1;
    let n = number(n);
    match (why, one) {
        (LeftOut::NewerInCopy, _) => tf!("{n} newer in the copy"),
        (LeftOut::OnlyDateDiffers, _) => tf!("{n} with another date"),
        (LeftOut::FolderOnBothSides, true) => tr("1 folder on both sides").to_string(),
        (LeftOut::FolderOnBothSides, _) => tf!("{n} folders on both sides"),
        (LeftOut::FolderAndFile, _) => tf!("{n} both folder and file"),
        (LeftOut::Renamed, _) => tf!("{n} renamed"),
        (LeftOut::NotCompared, _) => tf!("{n} not compared"),
        (LeftOut::NotShown, _) => tf!("{n} not in the list"),
    }
}

/// Why the button leaves these to the user, one paragraph for each reason.
/// `subfolders`: the items in the folders are listed already.
pub fn left_out_reasons(left_out: &[(LeftOut, usize)], subfolders: bool) -> Vec<String> {
    let paragraph = |&(why, n): &(LeftOut, usize)| {
        let (count, reason) = (left_out_count(why, n), left_out_reason(why, subfolders));
        format!("{count}: {reason}")
    };
    left_out.iter().map(paragraph).collect()
}

fn left_out_reason(why: LeftOut, subfolders: bool) -> &'static str {
    match why {
        LeftOut::NewerInCopy => tr("copying would replace the newer version with the older one."),
        LeftOut::OnlyDateDiffers => tr("the size is the same, so it is probably the same file."),
        LeftOut::FolderOnBothSides if subfolders => {
            tr("a folder is replaced as a whole, together with what is only in the copy.")
        }
        LeftOut::FolderOnBothSides => tr(
            "a folder is replaced as a whole, together with what is only in the copy. \
             Turn on Subfolders below to copy just the files inside.",
        ),
        LeftOut::FolderAndFile => {
            tr("the name belongs to a folder on one side and to a file on the other.")
        }
        LeftOut::Renamed => {
            tr("the copy has the same file under another name. Copying would store it twice.")
        }
        LeftOut::NotCompared => tr("it wasn't compared, so nobody knows whether it is the same."),
        LeftOut::NotShown => tr("it is hidden, or the filter leaves it out."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Status; 12] = [
        Status::Same,
        Status::OnlyLeft,
        Status::OnlyRight,
        Status::LeftNewer,
        Status::RightNewer,
        Status::SizeDiffers,
        Status::DateDiffers,
        Status::ContentsDiffer,
        Status::Renamed,
        Status::KindDiffers,
        Status::NotChecked,
        Status::Unknown,
    ];

    /// The words asked for in issue #52, seen from the copy.
    #[test]
    fn the_results_have_the_words_of_the_issue() {
        let titles = ALL.map(|status| label(status, false).unwrap().title);
        assert_eq!(
            titles,
            [
                "Same",
                "Missing",
                "Extra",
                "Older",
                "Newer",
                "≠ Size",
                "≠ Date",
                "Differs",
                "Renamed",
                "Differs",
                "Not checked",
                "Unknown"
            ]
        );
        assert_eq!(label(Status::Ignored, false), None);
        assert_eq!(
            label(Status::RightNewer, false).unwrap().explanation(),
            "Newer: the copy is newer than the master"
        );
    }

    /// Green is for what was compared and is the same, and for nothing else.
    #[test]
    fn only_the_same_is_green() {
        for status in ALL {
            let label = label(status, false).unwrap();
            let same = status == Status::Same;
            assert_eq!(label.tone == Tone::Same, same, "{status:?}");
            assert_eq!(label.mark == Glyph::MarkSame, same, "{status:?}");
            assert_eq!(label.word == "Same", same, "{status:?}");
        }
    }

    #[test]
    fn totals_leave_out_zeros() {
        let summary = Summary {
            same: 3,
            only_left: 2,
            only_right: 1,
            different: 4,
            other_date: 1,
            not_checked: 2,
            ..Default::default()
        };
        let texts = |only_differences| -> Vec<String> {
            let totals = totals(&summary, only_differences, false);
            totals.into_iter().map(|t| t.text).collect()
        };
        assert_eq!(
            texts(false),
            [
                "3 same",
                "5 different",
                "2 missing",
                "1 extra",
                "2 folders not checked"
            ]
        );
        assert_eq!(texts(true)[0], "3 same (hidden)");
        let large = Summary {
            unknown: 51_428,
            ..Default::default()
        };
        assert_eq!(totals(&large, false, false)[0].text, "51,428 unknown");
        assert!(totals(&Summary::default(), false, false).is_empty());
    }

    /// "Identical" is a promise: only what was read is called that.
    #[test]
    fn by_contents_the_same_is_identical() {
        let word = |status, by_contents| label(status, by_contents).unwrap().word;
        assert_eq!(word(Status::Same, false), "Same");
        assert_eq!(word(Status::Same, true), "Identical");
        for status in ALL.into_iter().filter(|s| *s != Status::Same) {
            assert_eq!(word(status, true), word(status, false), "{status:?}");
        }
        let summary = Summary {
            same: 3,
            renamed: 1,
            not_checked: 1,
            ..Default::default()
        };
        let texts = |only_differences| -> Vec<String> {
            let totals = totals(&summary, only_differences, true);
            totals.into_iter().map(|t| t.text).collect()
        };
        assert_eq!(texts(false), ["3 identical", "1 renamed", "1 not checked"]);
        assert_eq!(texts(true)[0], "3 identical (hidden)");
        let meaning =
            |status, inside| explanation(&Outcome { status, inside }, true, true).join(" ");
        assert_eq!(
            meaning(Status::ContentsDiffer, None),
            "Differs: the contents are different"
        );
        assert_eq!(
            meaning(Status::NotChecked, Some(0)),
            "Not checked: not everything inside was compared yet"
        );
    }

    #[test]
    fn what_is_left_out_is_listed_with_its_reason() {
        assert_eq!(left_out_line(&[]), None);
        let left_out = [(LeftOut::NewerInCopy, 1), (LeftOut::FolderOnBothSides, 2)];
        assert_eq!(
            left_out_line(&left_out).unwrap(),
            "Left out: 1 newer in the copy, 2 folders on both sides"
        );
        let reasons = left_out_reasons(&left_out, false);
        assert_eq!(reasons.len(), 2);
        assert!(reasons[0].starts_with("1 newer in the copy: copying would replace"));
        assert!(reasons[1].contains("as a whole"));
        assert!(reasons[1].contains("Turn on Subfolders"));
        assert!(!left_out_reasons(&left_out, true)[1].contains("Turn on"));
    }

    #[test]
    fn a_folder_says_how_much_is_different_inside() {
        let texts = |status, inside, subfolders| {
            let result = Outcome { status, inside };
            explanation(&result, subfolders, false).join(" ")
        };
        let hint = "Turn on Subfolders below to see what is inside.";
        assert_eq!(
            texts(Status::ContentsDiffer, Some(12), false),
            format!("Differs: 12 items inside are different or only on one side {hint}")
        );
        assert_eq!(
            texts(Status::ContentsDiffer, Some(1), true),
            "Differs: 1 item inside is different or only on one side"
        );
        assert_eq!(
            texts(Status::Same, Some(0), false),
            "Same: everything inside is the same"
        );
        assert_eq!(
            texts(Status::Same, None, false),
            "Same: date and size match"
        );
        assert_eq!(
            texts(Status::NotChecked, Some(0), false),
            "Not checked: the folder is on both sides, but nobody has looked inside yet"
        );
    }
}
