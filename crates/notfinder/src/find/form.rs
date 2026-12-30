//! The Find Files form as plain values, and turning it into a search
//! (spec 40 F32). Kept free of UI so it can be tested.

use std::path::PathBuf;
use std::time::SystemTime;

use chrono::{Days, NaiveDate, TimeZone};
use nf_core::entry::Entry;
use nf_i18n::{tf, tr};
use nf_search::find::{pattern_list, DateField, DateFilter, FindSpec};
use nf_search::query::media::{parse_count, parse_millis};
use nf_search::query::{IntRange, MediaQuery, SizeRange};
use nf_search::ParsedQuery;
use serde::{Deserialize, Serialize};

/// The unit of the size fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeUnit {
    Bytes,
    #[default]
    Kb,
    Mb,
    Gb,
}

impl SizeUnit {
    pub fn label(self) -> &'static str {
        match self {
            SizeUnit::Bytes => tr("bytes"),
            SizeUnit::Kb => "KB",
            SizeUnit::Mb => "MB",
            SizeUnit::Gb => "GB",
        }
    }

    fn bytes(self) -> f64 {
        match self {
            SizeUnit::Bytes => 1.0,
            SizeUnit::Kb => 1024.0,
            SizeUnit::Mb => 1024.0 * 1024.0,
            SizeUnit::Gb => 1024.0 * 1024.0 * 1024.0,
        }
    }
}

/// Which hits the list shows (Look for). The search finds both, so a
/// switch filters the list at once, in either direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    Any,
    Files,
    Folders,
}

impl ItemKind {
    /// Whether the list shows `entry`. A package (an app, a library) counts
    /// as a file and a link as what it points to: as the list shows them.
    pub fn shows(self, entry: &Entry) -> bool {
        let folder = entry.is_dir && !entry.is_package;
        match self {
            ItemKind::Any => true,
            ItemKind::Files => !folder,
            ItemKind::Folders => folder,
        }
    }
}

/// What the form's fields hold. A saved search keeps it as it is (spec 40
/// F14), so a field that is missing in the file has the value of a new form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    /// Name patterns and operators ([`Form::name_and_operators`]).
    pub name: String,
    /// Which hits the list shows; not part of the search.
    pub kind: ItemKind,
    pub text: String,
    pub folder: String,
    pub subfolders: bool,
    /// Levels of subfolders; empty or 0 = all.
    pub levels: String,
    pub exclude: String,
    /// `None`: no date filter.
    pub date_field: Option<DateField>,
    pub date_from: String,
    pub date_to: String,
    pub size_min: String,
    pub size_max: String,
    pub size_unit: SizeUnit,
    /// Download cloud-only files to search their contained text.
    pub read_cloud: bool,
    /// The Media page: pixels, a duration (`3:25`, `90s`, `10m`), pages.
    pub width_min: String,
    pub height_min: String,
    pub width_max: String,
    pub height_max: String,
    pub duration_min: String,
    pub duration_max: String,
    pub pages_min: String,
    pub pages_max: String,
}

/// A new form without a folder.
impl Default for Form {
    fn default() -> Form {
        Form::in_folder(String::new())
    }
}

/// Today in `tz`, which relative dates count from.
fn today<Tz: TimeZone>(tz: &Tz) -> NaiveDate {
    chrono::Utc::now().with_timezone(tz).date_naive()
}

impl Form {
    /// A new form searching `folder` and all its subfolders.
    pub fn in_folder(folder: String) -> Form {
        Form {
            name: String::new(),
            kind: ItemKind::Any,
            text: String::new(),
            folder,
            subfolders: true,
            levels: String::new(),
            exclude: String::new(),
            date_field: None,
            date_from: String::new(),
            date_to: String::new(),
            size_min: String::new(),
            size_max: String::new(),
            size_unit: SizeUnit::default(),
            read_cloud: false,
            width_min: String::new(),
            height_min: String::new(),
            width_max: String::new(),
            height_max: String::new(),
            duration_min: String::new(),
            duration_max: String::new(),
            pages_min: String::new(),
            pages_max: String::new(),
        }
    }

    /// Whether both search for the same, whatever blanks were typed around
    /// it and however the folder is written.
    pub fn is_same(&self, other: &Form) -> bool {
        self.tidy() == other.tidy()
    }

    fn tidy(&self) -> Form {
        let trim = |text: &String| text.trim().to_string();
        Form {
            name: trim(&self.name),
            kind: self.kind,
            text: trim(&self.text),
            folder: self.folder_path().display().to_string(),
            subfolders: self.subfolders,
            levels: trim(&self.levels),
            exclude: trim(&self.exclude),
            date_field: self.date_field,
            date_from: trim(&self.date_from),
            date_to: trim(&self.date_to),
            size_min: trim(&self.size_min),
            size_max: trim(&self.size_max),
            size_unit: self.size_unit,
            read_cloud: self.read_cloud,
            width_min: trim(&self.width_min),
            height_min: trim(&self.height_min),
            width_max: trim(&self.width_max),
            height_max: trim(&self.height_max),
            duration_min: trim(&self.duration_min),
            duration_max: trim(&self.duration_max),
            pages_min: trim(&self.pages_min),
            pages_max: trim(&self.pages_max),
        }
    }

    /// The folder typed, with `~` for the home folder and without a `/` at
    /// the end; it needn't exist.
    pub fn folder_path(&self) -> PathBuf {
        let path = expand(&self.folder, &nf_core::places::home_dir());
        path.components().collect()
    }

    /// The File name field read as name patterns and operators, which the
    /// filter and the palette understand, too (spec 31 §3). What isn't an
    /// operator is part of the patterns; without any, the text stays as it
    /// was typed. A `;` next to an operator separates nothing.
    fn name_and_operators(&self, today: NaiveDate) -> (String, Option<ParsedQuery>) {
        let mut patterns = Vec::new();
        let mut operators = Vec::new();
        for token in nf_search::query::syntax::tokens(&self.name) {
            let bare = token.trim_matches(';');
            if ParsedQuery::parse(bare, today).has_operator() {
                operators.push(bare);
            } else {
                patterns.push(token);
            }
        }
        if operators.is_empty() {
            return (self.name.clone(), None);
        }
        let query = ParsedQuery::parse(&operators.join(" "), today);
        (patterns.join(" "), Some(query))
    }

    /// Whether the File name field has an operator.
    pub fn has_operator(&self) -> bool {
        let today = chrono::Local::now().date_naive();
        self.name_and_operators(today).1.is_some()
    }

    /// Whether a criterion of the Date & Size page is set.
    pub fn has_date_or_size(&self) -> bool {
        self.date_field.is_some() || filled(&[&self.size_min, &self.size_max])
    }

    /// Whether a criterion of the Media page is set.
    pub fn has_media(&self) -> bool {
        filled(&[
            &self.width_min,
            &self.height_min,
            &self.width_max,
            &self.height_max,
            &self.duration_min,
            &self.duration_max,
            &self.pages_min,
            &self.pages_max,
        ])
    }

    /// The search, or what is wrong with the form. `home` expands `~`;
    /// dates are local midnights in `tz`; the "to" date counts whole.
    /// Hidden items are left out ([`FindSpec::include_hidden`]).
    pub fn to_spec<Tz: TimeZone>(
        &self,
        home: &std::path::Path,
        tz: &Tz,
    ) -> Result<FindSpec, String> {
        let root = folder_path(&self.folder, home)?;
        let (names, query) = self.name_and_operators(today(tz));
        let text = Some(self.text.trim().to_string()).filter(|text| !text.is_empty());
        let content = query.as_ref().and_then(ParsedQuery::content_term);
        Ok(FindSpec {
            root,
            names: pattern_list(&names),
            excludes: pattern_list(&self.exclude),
            texts: text.into_iter().chain(content).collect(),
            query: query.map(|query| query.matcher(tz)),
            depth: self.depth()?,
            date: self.date(tz)?,
            size: self.size()?,
            media: self.media()?,
            read_cloud: self.read_cloud,
            include_hidden: false,
        })
    }

    fn media(&self) -> Result<MediaQuery, String> {
        Ok(MediaQuery {
            width: range(&self.width_min, &self.width_max, parse_count, tr("width"))?,
            height: range(
                &self.height_min,
                &self.height_max,
                parse_count,
                tr("height"),
            )?,
            duration: range(
                &self.duration_min,
                &self.duration_max,
                parse_duration,
                tr("duration"),
            )?,
            pages: range(
                &self.pages_min,
                &self.pages_max,
                parse_count,
                tr("number of pages"),
            )?,
            ..MediaQuery::default()
        })
    }

    fn depth(&self) -> Result<Option<usize>, String> {
        if !self.subfolders {
            return Ok(Some(0));
        }
        let levels = self.levels.trim();
        if levels.is_empty() {
            return Ok(None);
        }
        match levels.parse::<usize>() {
            Ok(0) => Ok(None),
            Ok(n) => Ok(Some(n)),
            Err(_) => Err(tf!("“{levels}” is not a number of levels.")),
        }
    }

    fn date<Tz: TimeZone>(&self, tz: &Tz) -> Result<Option<DateFilter>, String> {
        let Some(field) = self.date_field else {
            return Ok(None);
        };
        let midnight = |date: NaiveDate| -> Option<SystemTime> {
            tz.from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                .earliest()
                .map(SystemTime::from)
        };
        let from = parse_day(&self.date_from)?;
        let to = parse_day(&self.date_to)?;
        if let (Some(from), Some(to)) = (from, to) {
            if from > to {
                return Err(tr("The first date is after the second.").into());
            }
        }
        Ok(Some(DateFilter {
            field,
            from: from.and_then(midnight),
            before: to
                .and_then(|to| to.checked_add_days(Days::new(1)))
                .and_then(midnight),
        }))
    }

    fn size(&self) -> Result<Option<SizeRange>, String> {
        let min = parse_amount(&self.size_min, self.size_unit)?;
        let max = parse_amount(&self.size_max, self.size_unit)?;
        if let (Some(min), Some(max)) = (min, max) {
            if min > max {
                return Err(tr("The minimum size is larger than the maximum.").into());
            }
        }
        Ok((min.is_some() || max.is_some()).then_some(SizeRange { min, max }))
    }
}

/// A typed path with `~` for the home folder.
fn expand(text: &str, home: &std::path::Path) -> PathBuf {
    let text = text.trim();
    match text.strip_prefix('~') {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(text),
    }
}

pub(super) fn folder_path(text: &str, home: &std::path::Path) -> Result<PathBuf, String> {
    let path = expand(text, home);
    if !path.is_absolute() {
        return Err(tr("Choose a folder to search in.").into());
    }
    if !path.is_dir() {
        return Err(tf!("“{}” is not a folder.", path.display()));
    }
    Ok(path)
}

/// The day in a date field; empty is `None`.
pub(super) fn parse_day(text: &str) -> Result<Option<NaiveDate>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    nf_core::format::parse_day(text)
        .map(Some)
        .ok_or_else(|| tf!("“{text}” is not a date (2026-12-31 or 31.12.2026)."))
}

/// Whether any of the fields holds something.
fn filled(fields: &[&String]) -> bool {
    fields.iter().any(|f| !f.trim().is_empty())
}

/// A range from two fields read with `number`; both empty is `None`.
/// `what` names the value in errors ("width").
fn range(
    min: &str,
    max: &str,
    number: fn(&str) -> Option<u64>,
    what: &str,
) -> Result<Option<IntRange>, String> {
    let read = |text: &str| -> Result<Option<u64>, String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        number(text)
            .map(Some)
            .ok_or_else(|| tf!("“{text}” is not a {what}."))
    };
    let (min, max) = (read(min)?, read(max)?);
    if let (Some(min), Some(max)) = (min, max) {
        if min > max {
            return Err(tf!("The minimum {what} is larger than the maximum."));
        }
    }
    Ok((min.is_some() || max.is_some()).then_some(IntRange { min, max }))
}

/// A duration as [`parse_millis`] reads it, decimals with `.` or `,`.
fn parse_duration(text: &str) -> Option<u64> {
    parse_millis(&text.replace(',', "."))
}

/// A size in `unit`, decimals with `.` or `,`; empty is `None`.
fn parse_amount(text: &str, unit: SizeUnit) -> Result<Option<u64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.replace(',', ".").parse::<f64>() {
        Ok(n) if n >= 0.0 && n.is_finite() => Ok(Some((n * unit.bytes()).round() as u64)),
        _ => Err(tf!("“{text}” is not a size.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn form() -> Form {
        Form::in_folder(std::env::temp_dir().display().to_string())
    }

    fn spec(form: &Form) -> Result<FindSpec, String> {
        form.to_spec(std::path::Path::new("/Users/me"), &Utc)
    }

    #[test]
    fn a_new_form_finds_everything_below_the_folder() {
        let spec = spec(&form()).unwrap();
        assert!(spec.names.is_empty() && spec.texts.is_empty() && spec.query.is_none());
        assert_eq!(spec.depth, None);
        assert_eq!(spec.date, None);
        assert_eq!(spec.size, None);
    }

    #[test]
    fn levels_limit_the_depth() {
        let mut f = form();
        f.levels = "2".into();
        assert_eq!(spec(&f).unwrap().depth, Some(2));
        f.levels = "0".into();
        assert_eq!(spec(&f).unwrap().depth, None);
        f.subfolders = false;
        assert_eq!(spec(&f).unwrap().depth, Some(0));
        f.subfolders = true;
        f.levels = "two".into();
        assert!(spec(&f).is_err());
    }

    #[test]
    fn dates_take_both_spellings_and_the_end_day_whole() {
        let mut f = form();
        f.date_field = Some(DateField::Created);
        f.date_from = "2026-01-01".into();
        f.date_to = "31.01.2026".into();
        let date = spec(&f).unwrap().date.unwrap();
        assert_eq!(date.field, DateField::Created);
        let day = |y, m, d| {
            SystemTime::from(
                Utc.from_utc_datetime(
                    &NaiveDate::from_ymd_opt(y, m, d)
                        .unwrap()
                        .and_hms_opt(0, 0, 0)
                        .unwrap(),
                ),
            )
        };
        assert_eq!(date.from, Some(day(2026, 1, 1)));
        assert_eq!(date.before, Some(day(2026, 2, 1)));
        f.date_to = String::new();
        assert_eq!(spec(&f).unwrap().date.unwrap().before, None);
        f.date_from = "soon".into();
        assert!(spec(&f).is_err());
        f.date_from = "2026-02-02".into();
        f.date_to = "2026-02-01".into();
        assert!(spec(&f).is_err());
        f.date_field = None;
        assert_eq!(spec(&f).unwrap().date, None);
    }

    #[test]
    fn sizes_use_the_unit_and_both_decimal_marks() {
        let mut f = form();
        f.size_min = "1,5".into();
        f.size_max = "2".into();
        f.size_unit = SizeUnit::Mb;
        let size = spec(&f).unwrap().size.unwrap();
        assert_eq!(size.min, Some(1_572_864));
        assert_eq!(size.max, Some(2 * 1024 * 1024));
        f.size_min = "3".into();
        assert!(spec(&f).is_err());
        f.size_min = "big".into();
        assert!(spec(&f).is_err());
    }

    #[test]
    fn media_ranges_and_taken() {
        let mut f = form();
        assert!(!f.has_media());
        f.width_min = "1920".into();
        f.height_max = " 1080 ".into();
        f.duration_min = "3:25".into();
        f.duration_max = "10,5m".into();
        f.pages_min = "2".into();
        assert!(f.has_media());
        let media = spec(&f).unwrap().media;
        assert_eq!(
            media.width,
            Some(IntRange {
                min: Some(1920),
                max: None
            })
        );
        assert_eq!(
            media.height,
            Some(IntRange {
                min: None,
                max: Some(1080)
            })
        );
        assert_eq!(
            media.duration,
            Some(IntRange {
                min: Some(205_000),
                max: Some(630_000)
            })
        );
        assert_eq!(media.pages.and_then(|p| p.min), Some(2));
        f.pages_max = "1".into();
        assert!(spec(&f).is_err());
        f.pages_max = String::new();
        f.duration_max = "long".into();
        assert!(spec(&f).is_err());
        f.duration_max = String::new();

        f.date_field = Some(DateField::Taken);
        f.date_from = "2026-06-01".into();
        let spec = spec(&f).unwrap();
        assert_eq!(spec.date.unwrap().field, DateField::Taken);
        assert!(spec.needs_media());
        assert!(f.has_date_or_size());
    }

    #[test]
    fn cloud_files_are_read_only_when_asked() {
        let mut f = form();
        assert!(!spec(&f).unwrap().read_cloud);
        f.read_cloud = true;
        assert!(spec(&f).unwrap().read_cloud);
        assert!(!spec(&f).unwrap().include_hidden);
    }

    #[test]
    fn look_for_shows_files_or_folders_and_packages_as_files() {
        let dir = crate::scripts::testdir::TestDir::new("find-kind");
        std::fs::create_dir(dir.path().join("Projects")).unwrap();
        std::fs::create_dir(dir.path().join("Tool.app")).unwrap();
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();
        let entry = |name| nf_core::listing::stat_entry(&dir.path().join(name)).unwrap();
        let (folder, app, file) = (entry("Projects"), entry("Tool.app"), entry("a.txt"));
        assert!([&folder, &app, &file]
            .iter()
            .all(|e| ItemKind::Any.shows(e)));
        assert!(ItemKind::Files.shows(&file) && ItemKind::Files.shows(&app));
        assert!(!ItemKind::Files.shows(&folder));
        assert!(ItemKind::Folders.shows(&folder));
        assert!(!ItemKind::Folders.shows(&file) && !ItemKind::Folders.shows(&app));
    }

    #[test]
    fn the_folder_must_exist() {
        let mut f = form();
        f.folder = String::new();
        assert!(spec(&f).is_err());
        f.folder = "relative/path".into();
        assert!(spec(&f).is_err());
        f.folder = "/no/such/folder/anywhere".into();
        assert!(spec(&f).is_err());
    }

    #[test]
    fn patterns_and_text() {
        let mut f = form();
        f.name = "*.pdf;report".into();
        f.exclude = "node_modules".into();
        f.text = "  invoice ".into();
        let spec = spec(&f).unwrap();
        assert_eq!(spec.names.len(), 2);
        assert_eq!(spec.excludes.len(), 1);
        assert_eq!(spec.texts, ["invoice"]);
        assert_eq!(spec.query, None);
        assert!(!f.has_operator());
    }

    #[test]
    fn operators_next_to_the_patterns() {
        let mut f = form();
        let mut read = |name: &str| {
            f.name = name.into();
            let spec = spec(&f).unwrap();
            assert_eq!(f.has_operator(), spec.query.is_some(), "{name}");
            (spec.names, spec.query)
        };
        let query = |text: &str| Some(ParsedQuery::parse(text, today(&Utc)).matcher(&Utc));
        assert_eq!(
            read("invoice kind:pdf date:month"),
            (pattern_list("invoice"), query("kind:pdf date:month"))
        );
        assert_eq!(
            read("*.pdf; report* size:>1mb"),
            (pattern_list("*.pdf;report*"), query("size:>1mb"))
        );
        // The list's separator may stand next to an operator.
        assert_eq!(
            read("kind:image; IMG*; date:60d"),
            (pattern_list("IMG*"), query("kind:image date:60d"))
        );
        assert_eq!(read("KIND:pdf"), (vec![], query("kind:pdf")));
        assert_eq!(
            read(r#"my notes in:"Client A""#),
            (pattern_list("my notes"), query(r#"in:"Client A""#))
        );
        // Not an operator: part of the name, blanks as typed.
        for name in ["two  words", "re:invent", "kind:spaceship", "TODO:"] {
            assert_eq!(read(name), (pattern_list(name), None));
        }
    }

    #[test]
    fn content_is_looked_for_like_the_contained_text() {
        let mut f = form();
        f.name = "ext:txt content:invoice".into();
        assert_eq!(spec(&f).unwrap().texts, ["invoice"]);
        f.text = "paid".into();
        assert_eq!(spec(&f).unwrap().texts, ["paid", "invoice"]);
    }

    #[test]
    fn a_form_comes_back_from_its_file() {
        let mut f = Form::in_folder("~/Projects".into());
        f.name = "invoice kind:pdf".into();
        f.kind = ItemKind::Files;
        f.date_field = Some(DateField::Opened);
        f.size_unit = SizeUnit::Mb;
        let json = serde_json::to_string(&f).unwrap();
        assert_eq!(serde_json::from_str::<Form>(&json).unwrap(), f);
        // What a file doesn't mention is as in a new form.
        let short: Form = serde_json::from_str(r#"{"folder": "/a", "later": 1}"#).unwrap();
        assert_eq!(short, Form::in_folder("/a".into()));
    }

    #[test]
    fn forms_are_the_same_whatever_blanks_they_have() {
        let home = nf_core::places::home_dir().display().to_string();
        let f = Form::in_folder(format!("{home}/Projects"));
        let mut other = Form::in_folder(" ~/Projects/ ".into());
        other.name = "  ".into();
        assert!(f.is_same(&other));
        other.name = "x".into();
        assert!(!f.is_same(&other));
        other.name = String::new();
        other.kind = ItemKind::Files;
        assert!(!f.is_same(&other));
    }
}
