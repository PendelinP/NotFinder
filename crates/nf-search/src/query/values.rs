//! Parsing `size:` and `date:` values (spec 31 §3).

use chrono::{Duration, NaiveDate};

/// An inclusive byte range from a `size:` token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SizeRange {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl SizeRange {
    pub fn contains(&self, size: u64) -> bool {
        self.min.is_none_or(|m| size >= m) && self.max.is_none_or(|m| size <= m)
    }
}

/// A number with an optional unit: `500`, `10k`, `2mb`, `1.5g`.
fn parse_bytes(text: &str) -> Option<u64> {
    let lower = text.trim().to_ascii_lowercase();
    let split = lower
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(lower.len());
    let (number, unit) = lower.split_at(split);
    if number.is_empty() || number.starts_with('.') && number.len() == 1 {
        return None;
    }
    let value: f64 = number.parse().ok()?;
    let factor: f64 = match unit {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024.0 * 1024.0,
        "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    let bytes = value * factor;
    (bytes.is_finite() && bytes >= 0.0).then_some(bytes as u64)
}

/// A `size:` value, or `None` if it doesn't parse (the token stays text).
pub fn parse_size(value: &str) -> Option<SizeRange> {
    if let Some((a, b)) = value.split_once("..") {
        return Some(SizeRange {
            min: Some(parse_bytes(a)?),
            max: Some(parse_bytes(b)?),
        });
    }
    let (rest, is_max) = if let Some(rest) = value.strip_prefix(">=") {
        (rest, false)
    } else if let Some(rest) = value.strip_prefix('>') {
        (rest, false)
    } else if let Some(rest) = value.strip_prefix("<=") {
        (rest, true)
    } else if let Some(rest) = value.strip_prefix('<') {
        (rest, true)
    } else {
        (value, false)
    };
    let bytes = parse_bytes(rest)?;
    Some(if is_max {
        SizeRange {
            min: None,
            max: Some(bytes),
        }
    } else {
        SizeRange {
            min: Some(bytes),
            max: None,
        }
    })
}

/// What a `date:` token sets. Lower bounds are inclusive midnights, upper
/// bounds exclusive midnights (local time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateSetting {
    Lower(NaiveDate),
    Upper(NaiveDate),
    Both(NaiveDate, NaiveDate),
}

const WEEK: i64 = 7;
const MONTH: i64 = 30;
const YEAR: i64 = 365;

/// How many days `7d`, `2w`, `3m` or `1y` are. A week, a month and a year
/// are as long as the words `week`, `month` and `year` count them.
fn parse_days(text: &str) -> Option<i64> {
    let unit = text.chars().next_back()?;
    let days = match unit {
        'd' => 1,
        'w' => WEEK,
        'm' => MONTH,
        'y' => YEAR,
        _ => return None,
    };
    let number = &text[..text.len() - 1];
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse::<i64>().ok()?.checked_mul(days)
}

/// A `date:` value relative to `today`, or `None` if it doesn't parse.
pub fn parse_date(value: &str, today: NaiveDate) -> Option<DateSetting> {
    let days_ago = |n: i64| today.checked_sub_signed(Duration::try_days(n)?);
    let lower = value.to_ascii_lowercase();
    if let Some(days) = parse_days(&lower) {
        return days_ago(days).map(DateSetting::Lower);
    }
    let setting = match lower.as_str() {
        "today" => DateSetting::Lower(today),
        "yesterday" => DateSetting::Both(days_ago(1)?, today),
        "week" | "thisweek" => DateSetting::Lower(days_ago(WEEK)?),
        "month" | "thismonth" => DateSetting::Lower(days_ago(MONTH)?),
        "year" => DateSetting::Lower(days_ago(YEAR)?),
        _ => {
            if let Some(rest) = lower.strip_prefix(">=").or_else(|| lower.strip_prefix('>')) {
                DateSetting::Lower(parse_day(rest)?)
            } else {
                let rest = lower
                    .strip_prefix("<=")
                    .or_else(|| lower.strip_prefix('<'))?;
                DateSetting::Upper(parse_day(rest)?)
            }
        }
    };
    Some(setting)
}

/// `YYYY-MM-DD`, not before 1970.
fn parse_day(text: &str) -> Option<NaiveDate> {
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    (date >= NaiveDate::from_ymd_opt(1970, 1, 1)?).then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_bytes("500"), Some(500));
        assert_eq!(parse_bytes("10k"), Some(10_240));
        assert_eq!(parse_bytes("2MB"), Some(2 * 1_048_576));
        assert_eq!(parse_bytes("1.5g"), Some(1_610_612_736));
        assert_eq!(parse_bytes("big"), None);
        assert_eq!(parse_bytes(""), None);
        assert_eq!(parse_bytes("-5"), None);
        assert_eq!(parse_bytes("5tb"), None);

        let gt = parse_size(">1mb").unwrap();
        assert_eq!(gt.min, Some(1_048_576));
        assert!(gt.contains(1_048_576));
        assert_eq!(parse_size(">=1mb"), Some(gt));
        let lt = parse_size("<1k").unwrap();
        assert!(lt.contains(1_000) && lt.contains(1_024) && !lt.contains(1_025));
        assert_eq!(parse_size("<=1k"), Some(lt));
        let range = parse_size("100k..3mb").unwrap();
        assert!(range.contains(500_000) && !range.contains(50_000_000));
        assert_eq!(parse_size("500").unwrap().min, Some(500));
        assert_eq!(parse_size("big"), None);
        assert_eq!(parse_size(">"), None);
        assert_eq!(parse_size("1mb.."), None);
    }

    #[test]
    fn dates() {
        let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
        let d = |m, day| NaiveDate::from_ymd_opt(2024, m, day).unwrap();
        assert_eq!(parse_date("today", today), Some(DateSetting::Lower(today)));
        assert_eq!(
            parse_date("Yesterday", today),
            Some(DateSetting::Both(d(6, 14), today))
        );
        assert_eq!(parse_date("7d", today), Some(DateSetting::Lower(d(6, 8))));
        assert_eq!(
            parse_date("month", today),
            Some(DateSetting::Lower(d(5, 16)))
        );
        assert_eq!(
            parse_date(">=2024-01-01", today),
            Some(DateSetting::Lower(d(1, 1)))
        );
        assert_eq!(
            parse_date("<2024-02-01", today),
            Some(DateSetting::Upper(d(2, 1)))
        );
        assert_eq!(parse_date("2024-05-01", today), None);
        assert_eq!(parse_date(">1969-12-31", today), None);
        assert_eq!(parse_date(">2024-13-01", today), None);
        assert_eq!(parse_date("someday", today), None);
    }

    #[test]
    fn dates_go_back_any_number_of_days_weeks_months_and_years() {
        let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
        let back = |value: &str| match parse_date(value, today) {
            Some(DateSetting::Lower(from)) => Some((today - from).num_days()),
            _ => None,
        };
        assert_eq!(back("60d"), Some(60));
        assert_eq!(back("80D"), Some(80));
        assert_eq!(back("0d"), Some(0));
        assert_eq!(back("2w"), Some(14));
        assert_eq!(back("3m"), Some(90));
        assert_eq!(back("10y"), Some(3_650));
        // The words and their short forms are the same.
        for (word, short) in [("week", "1w"), ("month", "30d"), ("year", "1y")] {
            assert_eq!(parse_date(word, today), parse_date(short, today));
        }
        for value in ["d", "-5d", "+5d", "1.5d", "5 d", "5h", "60", "5é"] {
            assert_eq!(parse_date(value, today), None, "{value}");
        }
        // Longer ago than there are dates.
        assert_eq!(parse_date("99999999999d", today), None);
        assert_eq!(parse_date("9223372036854775807y", today), None);
    }
}
