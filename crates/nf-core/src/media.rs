//! What the metadata columns of the List view show (docs/specs/40-extended-
//! features.md F30): when a photo or video was taken, its pixel size, the
//! length of audio and video, the page count of documents. Pure; reading
//! the values is `nf_macos::file_meta`'s job.

use std::time::SystemTime;

use chrono::{Local, NaiveDateTime, TimeZone};

use crate::entry::Entry;
use crate::group::{section_of, Section};

/// The metadata of one file. Every value is optional: a file has only
/// those that make sense for its kind, and only those a reader found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaMeta {
    /// When a photo or video was taken.
    pub taken: Option<SystemTime>,
    /// Pixel size of an image or video (as displayed).
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Length of audio or video, in milliseconds.
    pub duration_ms: Option<u64>,
    /// Pages of a PDF or office document.
    pub pages: Option<u32>,
}

/// What a reader found, before it is sorted into columns: Spotlight's
/// "content created" date is when a photo was taken, but when a document
/// was written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawMeta {
    pub content_created: Option<SystemTime>,
    /// EXIF `DateTimeOriginal` read from the image itself.
    pub exif_taken: Option<SystemTime>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<f64>,
    pub pages: Option<u32>,
}

/// What kind of metadata a file can have, by its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaClass {
    /// Date Taken and Dimensions.
    Image,
    /// Date Taken, Dimensions and Duration.
    Video,
    /// Duration.
    Audio,
    /// Pages.
    Document,
}

impl MediaClass {
    /// The class of a section of Group by Kind; `None` for kinds without
    /// metadata columns (folders, text, archives, apps).
    pub fn of_section(section: Section) -> Option<MediaClass> {
        match section {
            Section::Images => Some(MediaClass::Image),
            Section::Videos => Some(MediaClass::Video),
            Section::Audio => Some(MediaClass::Audio),
            Section::Pdf | Section::Office => Some(MediaClass::Document),
            _ => None,
        }
    }

    /// The class of a listed item: files and packages (a `.pages`
    /// document is one) of a kind with metadata.
    pub fn of(entry: &Entry) -> Option<MediaClass> {
        MediaClass::of_section(section_of(entry))
    }
}

impl MediaMeta {
    /// Keep the values that make sense for `class`. Images prefer the EXIF
    /// date and fall back to Spotlight's; durations under a millisecond
    /// and empty sizes count as unknown.
    pub fn assemble(class: MediaClass, raw: RawMeta) -> MediaMeta {
        let visual = matches!(class, MediaClass::Image | MediaClass::Video);
        let timed = matches!(class, MediaClass::Video | MediaClass::Audio);
        let size = match (raw.width, raw.height) {
            (Some(w), Some(h)) if visual && w > 0 && h > 0 => (Some(w), Some(h)),
            _ => (None, None),
        };
        MediaMeta {
            taken: if visual {
                raw.exif_taken.or(raw.content_created)
            } else {
                None
            },
            width: size.0,
            height: size.1,
            duration_ms: raw
                .duration_secs
                .filter(|s| timed && s.is_finite() && *s >= 0.001)
                .map(|s| (s * 1000.0).round() as u64),
            pages: raw
                .pages
                .filter(|&p| class == MediaClass::Document && p > 0),
        }
    }

    /// Width × height, for sorting by Dimensions.
    pub fn pixels(&self) -> Option<u64> {
        Some(u64::from(self.width?) * u64::from(self.height?))
    }

    /// "4032 × 3024".
    pub fn dimensions_text(&self) -> Option<String> {
        Some(crate::info::format::dimensions(self.width?, self.height?))
    }

    /// "3:25", "1:02:03".
    pub fn duration_text(&self) -> Option<String> {
        Some(crate::info::format::duration(
            self.duration_ms? as f64 / 1000.0,
        ))
    }
}

/// An EXIF date ("2024:06:01 09:00:00", local time without a zone) as a
/// time; `None` when it doesn't parse or is zeroed out.
pub fn parse_exif_date(text: &str) -> Option<SystemTime> {
    let text = text.trim().trim_end_matches('\0');
    let parsed = NaiveDateTime::parse_from_str(text, "%Y:%m:%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S"))
        .ok()?;
    Local
        .from_local_datetime(&parsed)
        .earliest()
        .map(SystemTime::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn raw() -> RawMeta {
        RawMeta {
            content_created: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(100)),
            exif_taken: None,
            width: Some(4032),
            height: Some(3024),
            duration_secs: Some(205.4),
            pages: Some(12),
        }
    }

    #[test]
    fn values_follow_the_kind() {
        let image = MediaMeta::assemble(MediaClass::Image, raw());
        assert_eq!(image.dimensions_text().as_deref(), Some("4032 × 3024"));
        assert!(image.taken.is_some());
        assert_eq!((image.duration_ms, image.pages), (None, None));
        assert_eq!(image.pixels(), Some(4032 * 3024));

        let video = MediaMeta::assemble(MediaClass::Video, raw());
        assert_eq!(video.duration_text().as_deref(), Some("3:25"));
        assert!(video.taken.is_some() && video.width.is_some());

        let song = MediaMeta::assemble(MediaClass::Audio, raw());
        assert_eq!(song.duration_ms, Some(205_400));
        assert_eq!((song.taken, song.width, song.pages), (None, None, None));

        // A document's "content created" is when it was written, not taken.
        let pdf = MediaMeta::assemble(MediaClass::Document, raw());
        assert_eq!(
            pdf,
            MediaMeta {
                pages: Some(12),
                ..MediaMeta::default()
            }
        );
    }

    #[test]
    fn exif_dates_win_and_bad_values_are_unknown() {
        let exif = SystemTime::UNIX_EPOCH + Duration::from_secs(7);
        let photo = MediaMeta::assemble(
            MediaClass::Image,
            RawMeta {
                exif_taken: Some(exif),
                width: Some(0),
                ..raw()
            },
        );
        assert_eq!(photo.taken, Some(exif));
        assert_eq!(photo.dimensions_text(), None);
        let silent = MediaMeta::assemble(
            MediaClass::Audio,
            RawMeta {
                duration_secs: Some(f64::NAN),
                ..raw()
            },
        );
        assert_eq!(silent.duration_ms, None);
    }

    #[test]
    fn classes_by_kind() {
        let file = |name: &str| Entry::synthetic(name, false);
        assert_eq!(MediaClass::of(&file("a.HEIC")), Some(MediaClass::Image));
        assert_eq!(MediaClass::of(&file("a.mov")), Some(MediaClass::Video));
        assert_eq!(MediaClass::of(&file("a.flac")), Some(MediaClass::Audio));
        assert_eq!(MediaClass::of(&file("a.pdf")), Some(MediaClass::Document));
        assert_eq!(MediaClass::of(&file("a.docx")), Some(MediaClass::Document));
        assert_eq!(MediaClass::of(&file("main.rs")), None);
        assert_eq!(MediaClass::of(&Entry::synthetic("Photos", true)), None);
        let mut pages = Entry::synthetic("Report.pages", true);
        pages.is_package = true;
        assert_eq!(MediaClass::of(&pages), Some(MediaClass::Document));
    }

    #[test]
    fn exif_dates() {
        use chrono::{Datelike, Timelike};
        let t = parse_exif_date("2024:06:01 09:30:15").unwrap();
        let local: chrono::DateTime<Local> = t.into();
        assert_eq!((local.year(), local.month(), local.day()), (2024, 6, 1));
        assert_eq!((local.hour(), local.minute(), local.second()), (9, 30, 15));
        assert!(parse_exif_date("2024-06-01 09:30:15").is_some());
        assert_eq!(parse_exif_date("0000:00:00 00:00:00"), None);
        assert_eq!(parse_exif_date("yesterday"), None);
    }
}
