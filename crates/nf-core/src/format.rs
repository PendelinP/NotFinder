//! Formatting sizes, dates and counts (docs/specs/12-listing-views.md,
//! "Cell contents").

use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDateTime};
use nf_i18n::format::{decimal, thousands};
use nf_i18n::{language, Language};

/// Format a byte count with decimal units (1 KB = 1000 bytes):
/// `0 B`, `512 B`, `2.5 KB`, `661.2 KB`, `1.0 GB`.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    format!("{} {}", decimal(value, 1), UNITS[unit])
}

/// Format a date in local time like `Nov 7, 2026 9:05 AM`, in German like
/// `07.11.2026 09:05`.
pub fn format_date(time: SystemTime) -> String {
    let dt: DateTime<Local> = time.into();
    format_naive_date(dt.naive_local())
}

/// The pure part of [`format_date`].
pub fn format_naive_date(dt: NaiveDateTime) -> String {
    let pattern = match language() {
        Language::English => "%b %-d, %Y %-I:%M %p",
        Language::German => "%d.%m.%Y %H:%M",
    };
    dt.format(pattern).to_string()
}

/// "1 item", "12 items". Give it translated words.
pub fn format_count(n: usize, singular: &str, plural: &str) -> String {
    let word = if n == 1 { singular } else { plural };
    format!("{} {word}", group_thousands(n as u64))
}

/// 1234567 → "1,234,567", in German "1.234.567".
pub fn group_thousands(n: u64) -> String {
    thousands(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(999), "999 B");
        assert_eq!(format_size(1_000), "1.0 KB");
        assert_eq!(format_size(2_500), "2.5 KB");
        assert_eq!(format_size(661_200), "661.2 KB");
        assert_eq!(format_size(999_999), "1.0 MB");
        assert_eq!(format_size(1_000_000_000), "1.0 GB");
        assert_eq!(format_size(5_500_000_000_000), "5.5 TB");
    }

    #[test]
    fn dates() {
        let at = |y, m, d, h, min| {
            NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(h, min, 0)
                .unwrap()
        };
        assert_eq!(
            format_naive_date(at(2026, 11, 7, 9, 5)),
            "Nov 7, 2026 9:05 AM"
        );
        assert_eq!(
            format_naive_date(at(2026, 12, 24, 0, 30)),
            "Dec 24, 2026 12:30 AM"
        );
        assert_eq!(
            format_naive_date(at(2025, 1, 13, 15, 45)),
            "Jan 13, 2025 3:45 PM"
        );
    }

    #[test]
    fn counts() {
        assert_eq!(format_count(1, "item", "items"), "1 item");
        assert_eq!(format_count(0, "item", "items"), "0 items");
        assert_eq!(format_count(100_000, "item", "items"), "100,000 items");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1000), "1,000");
    }

    #[test]
    fn german() {
        nf_i18n::with_language(Language::German, || {
            assert_eq!(format_size(661_200), "661,2 KB");
            assert_eq!(
                format_count(100_000, "Objekt", "Objekte"),
                "100.000 Objekte"
            );
            let at = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
            assert_eq!(
                format_naive_date(at.and_hms_opt(15, 5, 0).unwrap()),
                "07.11.2026 15:05"
            );
        });
    }
}
