//! The metadata operators (spec 31 §3, spec 40 F30): `taken:`,
//! `duration:`, `pages:`, `width:` and `height:`. Their values are those
//! of the List view's metadata columns (`Entry::media`), not file-system
//! facts: whoever tests items has to read them first.

use std::time::SystemTime;

use chrono::NaiveDate;
use nf_core::media::MediaMeta;

use super::values::{parse_date, DateSetting};

/// An inclusive range of whole numbers (`>N` and `>=N` both include N, as
/// `size:` does).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntRange {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl IntRange {
    pub fn contains(&self, value: u64) -> bool {
        self.min.is_none_or(|m| value >= m) && self.max.is_none_or(|m| value <= m)
    }
}

/// `>N`, `>=N`, `<N`, `<=N`, `A..B`, or a bare `N` (at least N), with
/// `number` reading each N.
pub fn parse_range(value: &str, number: impl Fn(&str) -> Option<u64>) -> Option<IntRange> {
    if let Some((a, b)) = value.split_once("..") {
        return Some(IntRange {
            min: Some(number(a)?),
            max: Some(number(b)?),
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
    let n = number(rest)?;
    Some(if is_max {
        IntRange {
            min: None,
            max: Some(n),
        }
    } else {
        IntRange {
            min: Some(n),
            max: None,
        }
    })
}

/// A length in milliseconds: `90` and `90s` (seconds), `10m`, `1.5h`, or
/// a clock `3:25` / `1:02:03`.
pub fn parse_millis(text: &str) -> Option<u64> {
    let text = text.trim().to_ascii_lowercase();
    if text.contains(':') {
        let parts: Vec<u64> = text
            .split(':')
            .map(|p| p.parse::<u64>().ok())
            .collect::<Option<_>>()?;
        let secs = match parts.as_slice() {
            [m, s] if *s < 60 => m * 60 + s,
            [h, m, s] if *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
            _ => return None,
        };
        return Some(secs * 1000);
    }
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let value: f64 = number.parse().ok()?;
    let factor = match unit {
        "" | "s" | "sec" => 1.0,
        "m" | "min" => 60.0,
        "h" | "hr" => 3600.0,
        _ => return None,
    };
    let millis = value * factor * 1000.0;
    (millis.is_finite() && millis >= 0.0).then(|| millis.round() as u64)
}

/// A whole count (`12`).
pub fn parse_count(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

/// The metadata operators of a query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaQuery {
    /// Inclusive lower bound of `taken:` (midnight, local).
    pub taken_from: Option<NaiveDate>,
    /// Exclusive upper bound of `taken:` (midnight, local).
    pub taken_before: Option<NaiveDate>,
    /// `duration:` in milliseconds.
    pub duration: Option<IntRange>,
    pub pages: Option<IntRange>,
    pub width: Option<IntRange>,
    pub height: Option<IntRange>,
}

impl MediaQuery {
    /// Take `key:value` if it is a valid metadata operator; `false` keeps
    /// the token as text. The last valid token of a key wins.
    pub fn apply(&mut self, key: &str, value: &str, today: NaiveDate) -> bool {
        let range = |number: fn(&str) -> Option<u64>| parse_range(value, number);
        match key {
            "taken" | "shot" => match parse_date(value, today) {
                Some(DateSetting::Lower(d)) => self.taken_from = Some(d),
                Some(DateSetting::Upper(d)) => self.taken_before = Some(d),
                Some(DateSetting::Both(from, before)) => {
                    self.taken_from = Some(from);
                    self.taken_before = Some(before);
                }
                None => return false,
            },
            "duration" | "length" => match range(parse_millis) {
                Some(r) => self.duration = Some(r),
                None => return false,
            },
            "pages" => match range(parse_count) {
                Some(r) => self.pages = Some(r),
                None => return false,
            },
            "width" => match range(parse_count) {
                Some(r) => self.width = Some(r),
                None => return false,
            },
            "height" => match range(parse_count) {
                Some(r) => self.height = Some(r),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    pub fn is_empty(&self) -> bool {
        self == &MediaQuery::default()
    }

    /// Resolve the `taken:` dates with `midnight` (local midnight of a day).
    pub fn matcher(&self, midnight: impl Fn(NaiveDate) -> Option<SystemTime>) -> MediaMatcher {
        MediaMatcher {
            active: !self.is_empty(),
            taken_from: self.taken_from.and_then(&midnight),
            taken_before: self.taken_before.and_then(&midnight),
            has_taken: self.taken_from.is_some() || self.taken_before.is_some(),
            duration: self.duration,
            pages: self.pages,
            width: self.width,
            height: self.height,
        }
    }
}

/// Metadata operators ready to test items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaMatcher {
    active: bool,
    taken_from: Option<SystemTime>,
    taken_before: Option<SystemTime>,
    has_taken: bool,
    duration: Option<IntRange>,
    pages: Option<IntRange>,
    width: Option<IntRange>,
    height: Option<IntRange>,
}

impl MediaMatcher {
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Whether `media` satisfies every metadata operator. Items without a
    /// value never match: folders, kinds without it, and files whose
    /// metadata isn't read yet.
    pub fn matches(&self, media: Option<&MediaMeta>) -> bool {
        if !self.active {
            return true;
        }
        let Some(m) = media else {
            return false;
        };
        let within = |range: Option<IntRange>, value: Option<u64>| {
            range.is_none_or(|r| value.is_some_and(|v| r.contains(v)))
        };
        if self.has_taken {
            let Some(taken) = m.taken else {
                return false;
            };
            if self.taken_from.is_some_and(|from| taken < from)
                || self.taken_before.is_some_and(|before| taken >= before)
            {
                return false;
            }
        }
        within(self.duration, m.duration_ms)
            && within(self.pages, m.pages.map(u64::from))
            && within(self.width, m.width.map(u64::from))
            && within(self.height, m.height.map(u64::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use std::time::Duration;

    #[test]
    fn lengths() {
        assert_eq!(parse_millis("90"), Some(90_000));
        assert_eq!(parse_millis("90s"), Some(90_000));
        assert_eq!(parse_millis("10m"), Some(600_000));
        assert_eq!(parse_millis("1.5h"), Some(5_400_000));
        assert_eq!(parse_millis("3:25"), Some(205_000));
        assert_eq!(parse_millis("1:02:03"), Some(3_723_000));
        assert_eq!(parse_millis("3:75"), None);
        assert_eq!(parse_millis("long"), None);
        assert_eq!(parse_millis(""), None);
        assert_eq!(parse_millis("5d"), None);
    }

    #[test]
    fn ranges() {
        let r = parse_range(">10m", parse_millis).unwrap();
        assert!(r.contains(600_000) && !r.contains(599_999));
        let r = parse_range("<=20", parse_count).unwrap();
        assert!(r.contains(20) && !r.contains(21));
        let r = parse_range("5..20", parse_count).unwrap();
        assert!(r.contains(5) && r.contains(20) && !r.contains(4));
        assert_eq!(parse_range("12", parse_count).unwrap().min, Some(12));
        assert_eq!(parse_range(">", parse_count), None);
        assert_eq!(parse_range("x..3", parse_count), None);
    }

    fn query(tokens: &[(&str, &str)]) -> MediaQuery {
        let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
        let mut q = MediaQuery::default();
        for (key, value) in tokens {
            assert!(q.apply(key, value, today), "{key}:{value}");
        }
        q
    }

    fn matcher(q: &MediaQuery) -> MediaMatcher {
        q.matcher(|d| {
            Local
                .from_local_datetime(&d.and_hms_opt(0, 0, 0)?)
                .earliest()
                .map(SystemTime::from)
        })
    }

    #[test]
    fn unknown_keys_and_bad_values_stay_text() {
        let today = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
        let mut q = MediaQuery::default();
        assert!(!q.apply("size", ">1", today));
        assert!(!q.apply("duration", "forever", today));
        assert!(!q.apply("pages", "many", today));
        assert!(q.is_empty());
        assert!(!matcher(&q).is_active());
        assert!(matcher(&q).matches(None));
    }

    #[test]
    fn items_match_their_values() {
        let clip = MediaMeta {
            duration_ms: Some(700_000),
            width: Some(3840),
            height: Some(2160),
            taken: Local
                .with_ymd_and_hms(2024, 3, 1, 12, 0, 0)
                .earliest()
                .map(SystemTime::from),
            pages: None,
        };
        let long = matcher(&query(&[("duration", ">10m")]));
        assert!(long.matches(Some(&clip)));
        assert!(!long.matches(Some(&MediaMeta {
            duration_ms: Some(5_000),
            ..clip.clone()
        })));
        // Unknown or not read: no match.
        assert!(!long.matches(Some(&MediaMeta::default())));
        assert!(!long.matches(None));

        let four_k = matcher(&query(&[("width", ">=3840"), ("height", ">=2160")]));
        assert!(four_k.matches(Some(&clip)));
        assert!(!matcher(&query(&[("pages", ">1")])).matches(Some(&clip)));

        let early = matcher(&query(&[("taken", "<2024-04-01")]));
        assert!(early.matches(Some(&clip)));
        let recent = matcher(&query(&[("taken", "30d")]));
        assert!(!recent.matches(Some(&clip)));
        let later = SystemTime::now() + Duration::from_secs(0);
        assert!(
            matcher(&query(&[("taken", ">2024-01-01")])).matches(Some(&MediaMeta {
                taken: Some(later),
                ..MediaMeta::default()
            }))
        );
    }
}
