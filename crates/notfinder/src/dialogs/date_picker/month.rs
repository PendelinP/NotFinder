//! Calendar arithmetic for the date picker: the six weeks shown for a
//! month, weeks starting on Monday.

use chrono::{Datelike, Days, Months, NaiveDate};
use nf_i18n::tr;

/// Over the columns, translated as they are shown.
pub const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Days shown: six weeks, so every month fits and the size never changes.
pub const CELLS: usize = 42;

/// "March 2026", over the days.
pub fn title(day: NaiveDate) -> String {
    format!("{} {}", tr(MONTHS[day.month0() as usize]), day.year())
}

/// The days shown for the month of `day`: from the Monday on or before
/// its first day, six weeks long.
pub fn grid(day: NaiveDate) -> Vec<NaiveDate> {
    let first = day.with_day(1).unwrap_or(day);
    let lead = u64::from(first.weekday().num_days_from_monday());
    let start = first.checked_sub_days(Days::new(lead)).unwrap_or(first);
    start.iter_days().take(CELLS).collect()
}

/// `day` moved by `months`; a day past the end of the new month becomes
/// its last day (31 January + 1 = 28 February).
pub fn add_months(day: NaiveDate, months: i32) -> NaiveDate {
    let step = Months::new(months.unsigned_abs());
    let moved = if months >= 0 {
        day.checked_add_months(step)
    } else {
        day.checked_sub_months(step)
    };
    moved.unwrap_or(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn the_grid_starts_on_the_monday_before_the_first() {
        // 1 December 2026 is a Tuesday.
        let days = grid(date(2026, 12, 17));
        assert_eq!(days.len(), CELLS);
        assert_eq!(days[0], date(2026, 11, 30));
        assert_eq!(days[1], date(2026, 12, 1));
        assert_eq!(days[41], date(2027, 1, 10));
    }

    #[test]
    fn a_month_starting_on_monday_starts_the_grid() {
        assert_eq!(grid(date(2027, 2, 14))[0], date(2027, 2, 1));
    }

    #[test]
    fn the_title_is_in_the_language_of_the_interface() {
        assert_eq!(title(date(2027, 3, 1)), "March 2027");
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            assert_eq!(title(date(2027, 3, 1)), "März 2027");
        });
    }

    #[test]
    fn months_move_and_clamp_the_day() {
        assert_eq!(add_months(date(2026, 1, 31), 1), date(2026, 2, 28));
        assert_eq!(add_months(date(2026, 3, 31), -1), date(2026, 2, 28));
        assert_eq!(add_months(date(2026, 12, 5), 1), date(2027, 1, 5));
        assert_eq!(add_months(date(2026, 1, 5), -1), date(2025, 12, 5));
    }
}
