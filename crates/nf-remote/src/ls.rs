//! Parsing sftp's long listing (`ls -lna`).
//!
//! With `-n`, the sftp client formats every line itself (like `ls -ln`), so
//! the format doesn't depend on the server:
//!
//! ```text
//! drwxr-xr-x    ? 501      20            160 Dec  8 08:46 Documents
//! -rw-r--r--    ? 501      20           1234 Mar  3  2023 old notes.txt
//! lrwxr-xr-x    ? 501      20             11 Dec  8 08:46 www -> /var/www
//! ```
//!
//! Mode, links, owner, group, size, then the date as "month day time" for
//! the last six months or "month day year" otherwise (in the Mac's local
//! time, English month names), a single space, and the name, which may
//! contain spaces. Symlinks may carry " -> target", which is dropped.

use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, TimeZone};

/// What a listed item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    File,
    Dir,
    Symlink,
    /// Devices, sockets, pipes.
    Other,
}

/// One line of a long listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongEntry {
    pub name: String,
    pub file_type: FileType,
    /// Permission bits (`0o755`), from the mode string.
    pub permissions: u32,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// Every entry of a listing, without `.` and `..`. Lines that don't parse
/// (sftp's own messages) are skipped.
pub fn parse_listing(output: &str, now: DateTime<Local>) -> Vec<LongEntry> {
    output
        .lines()
        .filter_map(|line| parse_line(line, now))
        .filter(|e| e.name != "." && e.name != "..")
        .collect()
}

/// One listing line.
pub fn parse_line(line: &str, now: DateTime<Local>) -> Option<LongEntry> {
    let tokens = tokens(line, 8);
    let (mode, _) = *tokens.first()?;
    let (file_type, permissions) = parse_mode(mode)?;
    let size: u64 = tokens.get(4)?.0.parse().ok()?;
    let (modified, name_start) = match (tokens.get(5), tokens.get(6), tokens.get(7)) {
        (Some(&(month, _)), Some(&(day, _)), Some(&(time_or_year, end))) => {
            match parse_date(month, day, time_or_year, now) {
                Some(date) => (Some(date), end + 1),
                None => (None, tokens[4].1 + 2),
            }
        }
        // No date (sftp prints nothing when it can't convert one).
        _ => (None, tokens[4].1 + 2),
    };
    let mut name = line.get(name_start..)?.to_string();
    if file_type == FileType::Symlink {
        if let Some(arrow) = name.find(" -> ") {
            name.truncate(arrow);
        }
    }
    if name.is_empty() {
        return None;
    }
    Some(LongEntry {
        name,
        file_type,
        permissions,
        size,
        modified,
    })
}

/// The first `count` whitespace-separated tokens with the byte offset just
/// past each.
fn tokens(line: &str, count: usize) -> Vec<(&str, usize)> {
    let mut out = Vec::with_capacity(count);
    let mut start = None;
    for (i, c) in line.char_indices() {
        match (c.is_ascii_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                out.push((&line[s..i], i));
                start = None;
                if out.len() == count {
                    return out;
                }
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((&line[s..], line.len()));
    }
    out
}

/// `drwxr-xr-x` (optionally with a trailing `+` or `@`) → type and bits.
pub fn parse_mode(mode: &str) -> Option<(FileType, u32)> {
    let bytes = mode.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    let file_type = match bytes[0] {
        b'd' => FileType::Dir,
        b'-' => FileType::File,
        b'l' => FileType::Symlink,
        b'c' | b'b' | b'p' | b's' | b'D' => FileType::Other,
        _ => return None,
    };
    let mut bits = 0u32;
    for (i, &b) in bytes[1..10].iter().enumerate() {
        let expected = b"rwxrwxrwx"[i];
        let on = match b {
            b'-' => false,
            _ if b == expected => true,
            // setuid/setgid/sticky: s/t mean the x bit is also set.
            b's' | b't' if i % 3 == 2 => true,
            b'S' | b'T' if i % 3 == 2 => false,
            _ => return None,
        };
        if on {
            bits |= 1 << (8 - i);
        }
        let special = match (i, b) {
            (2, b's' | b'S') => 0o4000,
            (5, b's' | b'S') => 0o2000,
            (8, b't' | b'T') => 0o1000,
            _ => 0,
        };
        bits |= special;
    }
    Some((file_type, bits))
}

/// "Dec", "8", "08:46" or "2023" → a local time. A "time" date is in the
/// last six months, so it is this year unless that would be in the future.
pub fn parse_date(
    month: &str,
    day: &str,
    time_or_year: &str,
    now: DateTime<Local>,
) -> Option<SystemTime> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS.iter().position(|m| *m == month)? as u32 + 1;
    let day: u32 = day.parse().ok()?;
    let (date, time) = if let Some((h, m)) = time_or_year.split_once(':') {
        let time = NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)?;
        let this_year = NaiveDate::from_ymd_opt(now.year(), month, day)
            .map(|d| d.and_time(time))
            .filter(|dt| *dt <= now.naive_local() + chrono::Duration::days(1));
        let date = match this_year {
            Some(dt) => dt.date(),
            None => NaiveDate::from_ymd_opt(now.year() - 1, month, day)?,
        };
        (date, time)
    } else {
        let year: i32 = time_or_year.parse().ok()?;
        (NaiveDate::from_ymd_opt(year, month, day)?, NaiveTime::MIN)
    };
    let local = Local.from_local_datetime(&date.and_time(time)).earliest()?;
    Some(local.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 8, 9, 0, 0).unwrap()
    }

    fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> SystemTime {
        Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap().into()
    }

    #[test]
    fn client_formatted_lines() {
        let out = "\
drwxr-xr-x    ? 501      20            160 Dec  8 08:46 .
drwxr-xr-x    ? 0        0             640 Nov 30 12:00 ..
drwxr-xr-x    ? 501      20            160 Dec  8 08:46 Documents
-rw-r--r--    ? 501      20           1234 Mar  3  2023 old notes.txt
-rw-------    ? 501      20              0 Jan  1  1970  leading space
lrwxr-xr-x    ? 501      20             11 Dec  8 08:46 www -> /var/www
-rwsr-xr-t    ? 0        0          999999 Jul 14 23:59 tool
";
        let list = parse_listing(out, now());
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Documents",
                "old notes.txt",
                " leading space",
                "www",
                "tool"
            ]
        );
        assert_eq!(list[0].file_type, FileType::Dir);
        assert_eq!(list[0].permissions, 0o755);
        assert_eq!(list[0].modified, Some(local(2026, 12, 8, 8, 46)));
        assert_eq!(list[1].size, 1234);
        assert_eq!(list[1].modified, Some(local(2023, 3, 3, 0, 0)));
        assert_eq!(list[1].permissions, 0o644);
        assert_eq!(list[2].permissions, 0o600);
        assert_eq!(list[3].file_type, FileType::Symlink);
        assert_eq!(list[4].permissions, 0o4755 | 0o1000);
        assert_eq!(list[4].modified, Some(local(2026, 7, 14, 23, 59)));
    }

    #[test]
    fn server_formatted_lines_and_noise() {
        // OpenSSH's sftp-server long names have the same shape.
        let line = "-rw-r--r--    1 deploy   www-data     4096 Feb 29  2024 leap.txt";
        let e = parse_line(line, now()).unwrap();
        assert_eq!(e.name, "leap.txt");
        assert_eq!(e.modified, Some(local(2024, 2, 29, 0, 0)));
        assert!(parse_line("Remote working directory: /home/me", now()).is_none());
        assert!(parse_line("sftp> ls -lna", now()).is_none());
        assert!(parse_line("", now()).is_none());
    }

    #[test]
    fn time_dates_never_lie_in_the_future() {
        // Seen on Dec 8, "Dec 20 10:00" can only be last year.
        assert_eq!(
            parse_date("Dec", "20", "10:00", now()),
            Some(local(2025, 12, 20, 10, 0))
        );
        // Early January: a "Nov" time date is from the year before.
        let jan = Local.with_ymd_and_hms(2027, 1, 3, 9, 0, 0).unwrap();
        assert_eq!(
            parse_date("Nov", "2", "07:05", jan),
            Some(local(2026, 11, 2, 7, 5))
        );
        assert_eq!(parse_date("Foo", "2", "07:05", jan), None);
        assert_eq!(parse_date("Feb", "30", "2023", jan), None);
    }

    #[test]
    fn missing_date_still_gives_the_name() {
        let line = "-rw-r--r--    ? 501      20             12  odd name";
        let e = parse_line(line, now()).unwrap();
        assert_eq!(e.name, "odd name");
        assert_eq!(e.modified, None);
    }

    #[test]
    fn modes() {
        assert_eq!(parse_mode("drwxr-xr-x"), Some((FileType::Dir, 0o755)));
        assert_eq!(parse_mode("-rw-r--r--@"), Some((FileType::File, 0o644)));
        assert_eq!(parse_mode("crw-rw-rw-"), Some((FileType::Other, 0o666)));
        assert_eq!(parse_mode("drwxrwxrwT"), Some((FileType::Dir, 0o1776)));
        assert_eq!(parse_mode("-rwSr--r--"), Some((FileType::File, 0o4644)));
        assert_eq!(parse_mode("xrwxrwxrwx"), None);
        assert_eq!(parse_mode("-rw"), None);
    }
}
