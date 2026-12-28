//! Group by date (Recents, docs/specs/40-extended-features.md F27): the
//! sections Finder uses for "Date Last Opened". Today, Yesterday,
//! Previous 7 Days and Previous 30 Days, then the earlier months of this
//! year by name, then earlier years by number.

use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, NaiveDate};
use nf_i18n::tr;

/// A date section, newest first in declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateSection {
    Today,
    Yesterday,
    /// Two to seven days ago.
    Previous7Days,
    /// Eight to thirty days ago.
    Previous30Days,
    /// An earlier month of the current year (1 = January).
    Month(u32),
    /// An earlier year.
    Year(i32),
    /// The item has no date.
    Unknown,
}

impl DateSection {
    pub fn label(self) -> String {
        match self {
            DateSection::Today => tr("Today").to_string(),
            DateSection::Yesterday => tr("Yesterday").to_string(),
            DateSection::Previous7Days => tr("Previous 7 Days").to_string(),
            DateSection::Previous30Days => tr("Previous 30 Days").to_string(),
            DateSection::Month(month) => u8::try_from(month)
                .ok()
                .and_then(|m| chrono::Month::try_from(m).ok())
                .map(|m| tr(m.name()).to_string())
                .unwrap_or_else(|| month.to_string()),
            DateSection::Year(year) => year.to_string(),
            DateSection::Unknown => tr("No Date").to_string(),
        }
    }
}

/// The section of the calendar day `day`, seen from `today`. Days after
/// today (a clock that was ahead) count as today.
pub fn section_of_day(day: NaiveDate, today: NaiveDate) -> DateSection {
    match (today - day).num_days() {
        ..=0 => DateSection::Today,
        1 => DateSection::Yesterday,
        2..=7 => DateSection::Previous7Days,
        8..=30 => DateSection::Previous30Days,
        _ if day.year() == today.year() => DateSection::Month(day.month()),
        _ => DateSection::Year(day.year()),
    }
}

/// The section of `time` in the local time zone.
pub fn section_of_time(time: Option<SystemTime>, today: NaiveDate) -> DateSection {
    match time {
        Some(time) => {
            let local: DateTime<Local> = time.into();
            section_of_day(local.date_naive(), today)
        }
        None => DateSection::Unknown,
    }
}

/// Today's date in the local time zone.
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn recent_days() {
        let today = day(2026, 12, 8);
        assert_eq!(section_of_day(today, today), DateSection::Today);
        assert_eq!(section_of_day(day(2026, 12, 9), today), DateSection::Today);
        assert_eq!(
            section_of_day(day(2026, 12, 7), today),
            DateSection::Yesterday
        );
        assert_eq!(
            section_of_day(day(2026, 12, 6), today),
            DateSection::Previous7Days
        );
        assert_eq!(
            section_of_day(day(2026, 12, 1), today),
            DateSection::Previous7Days
        );
        assert_eq!(
            section_of_day(day(2026, 11, 30), today),
            DateSection::Previous30Days
        );
        assert_eq!(
            section_of_day(day(2026, 11, 8), today),
            DateSection::Previous30Days
        );
    }

    #[test]
    fn older_items_by_month_then_year() {
        let today = day(2026, 12, 8);
        assert_eq!(
            section_of_day(day(2026, 11, 7), today),
            DateSection::Month(11)
        );
        assert_eq!(
            section_of_day(day(2026, 1, 1), today),
            DateSection::Month(1)
        );
        assert_eq!(
            section_of_day(day(2025, 12, 31), today),
            DateSection::Year(2025)
        );
        // Early January: last December is within 30 days, older ones are
        // last year.
        let today = day(2027, 1, 3);
        assert_eq!(
            section_of_day(day(2026, 12, 20), today),
            DateSection::Previous30Days
        );
        assert_eq!(
            section_of_day(day(2026, 11, 20), today),
            DateSection::Year(2026)
        );
    }

    #[test]
    fn labels() {
        assert_eq!(DateSection::Today.label(), "Today");
        assert_eq!(DateSection::Previous7Days.label(), "Previous 7 Days");
        assert_eq!(DateSection::Previous30Days.label(), "Previous 30 Days");
        assert_eq!(DateSection::Month(10).label(), "October");
        assert_eq!(DateSection::Year(2024).label(), "2024");
    }

    #[test]
    fn missing_dates_have_their_own_section() {
        assert_eq!(
            section_of_time(None, day(2026, 12, 8)),
            DateSection::Unknown
        );
    }

    #[test]
    fn german() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            let today = day(2026, 12, 8);
            let label = |date| section_of_day(date, today).label();
            assert_eq!(label(day(2026, 12, 7)), "Gestern");
            assert_eq!(label(day(2026, 3, 1)), "März");
        });
    }
}
