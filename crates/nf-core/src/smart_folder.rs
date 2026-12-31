//! Why one of Finder's Smart Folders shows nothing (spec 40 F43). What it
//! finds comes from `nf_search::smart_folders`.

use std::path::PathBuf;

use nf_i18n::{tf, tr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmartFolderProblem {
    /// Its file isn't there any more.
    Gone,
    /// Unix permissions don't allow reading its file.
    Unreadable,
    /// The file has no search in it, or isn't a Smart Folder at all.
    NoSearch,
    /// Spotlight refuses the search.
    NotUnderstood,
    /// Spotlight said nothing within the time it gets.
    NoAnswer,
    /// Spotlight doesn't index the startup disk, called `volume`.
    SpotlightOff { volume: String },
    /// Spotlight doesn't index the drive `volume`, where the Smart Folder
    /// looks in `folder`.
    NotIndexed { volume: String, folder: PathBuf },
}

impl SmartFolderProblem {
    /// A short headline.
    pub fn title(&self) -> String {
        match self {
            Self::Gone => tr("Smart Folder Not Found").into(),
            Self::Unreadable => tr("No Permission").into(),
            Self::NoSearch | Self::NotUnderstood => tr("Can't Run This Smart Folder").into(),
            Self::NoAnswer => tr("Spotlight Doesn't Answer").into(),
            Self::SpotlightOff { .. } => tr("Spotlight Is Turned Off").into(),
            Self::NotIndexed { volume, .. } => tf!("“{volume}” Isn't Indexed"),
        }
    }

    /// What is wrong with the Smart Folder `name`, and what helps.
    pub fn message(&self, name: &str) -> String {
        match self {
            Self::Gone => tf!("“{name}” may have been renamed or deleted in Finder."),
            Self::Unreadable => {
                tf!("You don't have permission to read the file of the Smart Folder “{name}”.")
            }
            Self::NoSearch => tf!("NotFinder can't find a search in the file of “{name}”. \
                 You can check it in Finder."),
            Self::NotUnderstood => tf!("Spotlight doesn't understand the search in “{name}”. \
                 You can check it in Finder."),
            Self::NoAnswer => tf!(
                "Smart Folders get their results from Spotlight, which took too long \
                 to look for “{name}”. It may be busy at the moment."
            ),
            Self::SpotlightOff { volume } => tf!(
                "Smart Folders get their results from Spotlight, which doesn't index \
                 “{volume}” at the moment."
            ),
            Self::NotIndexed { .. } => tr("This Smart Folder searches a drive that Spotlight \
                 doesn't index, so it can't find anything there. Find Files can search the \
                 drive without Spotlight.")
            .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_name_what_is_meant() {
        let drive = SmartFolderProblem::NotIndexed {
            volume: "Photo Drive".into(),
            folder: "/Volumes/Photo Drive/2026".into(),
        };
        assert_eq!(drive.title(), "“Photo Drive” Isn't Indexed");
        let off = SmartFolderProblem::SpotlightOff {
            volume: "Macintosh HD".into(),
        };
        assert!(off.message("Receipts").contains("“Macintosh HD”"));
        for problem in [
            SmartFolderProblem::Gone,
            SmartFolderProblem::Unreadable,
            SmartFolderProblem::NoSearch,
            SmartFolderProblem::NotUnderstood,
            SmartFolderProblem::NoAnswer,
        ] {
            assert!(problem.message("Receipts").contains("“Receipts”"));
        }
    }
}
