//! Formatting sizes, dates and counts the way Finder shows them.

use chrono::{DateTime, Local, NaiveDateTime};
use std::time::SystemTime;

/// Format a byte count with decimal units (1 KB = 1000 bytes), like Finder.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["KB", "MB", "GB", "TB", "PB", "EB"];
    match bytes {
        0 => "Zero bytes".to_string(),
        1 => "1 byte".to_string(),
        n if n < 1000 => format!("{n} bytes"),
        n => {
            let mut value = n as f64 / 1000.0;
            let mut unit = 0;
            while value >= 999.95 && unit < UNITS.len() - 1 {
                value /= 1000.0;
                unit += 1;
            }
            if unit == 0 {
                // Finder rounds kilobytes to whole numbers.
                format!("{} KB", value.round() as u64)
            } else {
                let text = format!("{value:.1}");
                let text = text.strip_suffix(".0").unwrap_or(&text);
                format!("{text} {}", UNITS[unit])
            }
        }
    }
}

/// Format a modification date relative to now: "Today at 14:03",
/// "Yesterday at 09:15", otherwise "7 Dec 2026 at 14:03".
pub fn format_date(time: SystemTime) -> String {
    let dt: DateTime<Local> = time.into();
    format_date_relative(dt.naive_local(), Local::now().naive_local())
}

/// The pure part of [`format_date`], testable with fixed times.
pub fn format_date_relative(dt: NaiveDateTime, now: NaiveDateTime) -> String {
    let day = dt.date();
    let today = now.date();
    let time = dt.format("%H:%M");
    if day == today {
        format!("Today at {time}")
    } else if today.pred_opt() == Some(day) {
        format!("Yesterday at {time}")
    } else {
        format!("{} at {time}", dt.format("%-d %b %Y"))
    }
}

/// "1 item", "12 items".
pub fn format_count(n: usize, singular: &str, plural: &str) -> String {
    let word = if n == 1 { singular } else { plural };
    format!("{} {word}", group_thousands(n as u64))
}

/// 1234567 → "1,234,567".
pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "Zero bytes");
        assert_eq!(format_size(1), "1 byte");
        assert_eq!(format_size(999), "999 bytes");
        assert_eq!(format_size(1_000), "1 KB");
        assert_eq!(format_size(1_499), "1 KB");
        assert_eq!(format_size(12_345), "12 KB");
        assert_eq!(format_size(1_234_567), "1.2 MB");
        assert_eq!(format_size(2_000_000), "2 MB");
        assert_eq!(format_size(999_999), "1 MB");
        assert_eq!(format_size(5_500_000_000), "5.5 GB");
    }

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    #[test]
    fn dates() {
        let now = at(2026, 12, 7, 18, 0);
        assert_eq!(format_date_relative(at(2026, 12, 7, 9, 5), now), "Today at 09:05");
        assert_eq!(format_date_relative(at(2026, 12, 6, 23, 59), now), "Yesterday at 23:59");
        assert_eq!(format_date_relative(at(2025, 1, 3, 14, 3), now), "3 Jan 2025 at 14:03");
        let new_year = at(2027, 1, 1, 0, 30);
        assert_eq!(format_date_relative(at(2026, 12, 31, 22, 0), new_year), "Yesterday at 22:00");
    }

    #[test]
    fn counts() {
        assert_eq!(format_count(1, "item", "items"), "1 item");
        assert_eq!(format_count(0, "item", "items"), "0 items");
        assert_eq!(format_count(100_000, "item", "items"), "100,000 items");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1000), "1,000");
    }
}
