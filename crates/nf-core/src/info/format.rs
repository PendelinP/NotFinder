//! Value formats of the Get Info card and the Information section
//! (docs/specs/29-get-info.md, 32 §6). Pure.

use std::time::SystemTime;

use nf_i18n::{tf, tr};

use crate::format::{format_date, format_size, group_thousands};

/// A local date like `Mar 4, 2026 9:41 AM`, or `--` when unknown.
pub fn date_or_dash(time: Option<SystemTime>) -> String {
    time.map(format_date).unwrap_or_else(|| "--".to_string())
}

/// A file size with the exact byte count: `2.4 MB (2,401,337 bytes)`.
/// Sizes under 1 KB are just `512 bytes` (`1 byte`).
pub fn size_with_bytes(bytes: u64) -> String {
    let exact = match bytes {
        1 => tr("1 byte").to_string(),
        n => tf!("{} bytes", group_thousands(n)),
    };
    if bytes < 1000 {
        exact
    } else {
        format!("{} ({exact})", format_size(bytes))
    }
}

/// A folder total: `1.2 GB on disk · 3,456 items`.
pub fn folder_total(bytes: u64, items: usize) -> String {
    tf!(
        "{} on disk · {}",
        format_size(bytes),
        crate::format::format_count(items, tr("item"), tr("items"))
    )
}

/// `ls -l` style permissions plus octal: `drwxr-xr-x (755)`,
/// `-rw-r----- (640)`. Set-id and sticky bits show as `s`/`S`/`t`/`T` and
/// make the octal four digits (`-rwsr-xr-x (4755)`).
pub fn permissions(mode: u32, is_dir: bool) -> String {
    let mut out = String::with_capacity(16);
    out.push(if is_dir { 'd' } else { '-' });
    let special = [(0o4000, 's'), (0o2000, 's'), (0o1000, 't')];
    for (who, (special_bit, special_char)) in special.into_iter().enumerate() {
        let shift = 6 - who * 3;
        let bits = (mode >> shift) & 0o7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        let exec = bits & 1 != 0;
        out.push(match (mode & special_bit != 0, exec) {
            (true, true) => special_char,
            (true, false) => special_char.to_ascii_uppercase(),
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    format!("{out} ({:o})", mode & 0o7777)
}

/// "user (group)".
pub fn owner(user: &str, group: &str) -> String {
    format!("{user} ({group})")
}

/// "W × H".
pub fn dimensions(width: u32, height: u32) -> String {
    format!("{width} × {height}")
}

/// A media duration rounded to whole seconds: `m:ss`, or `h:mm:ss` from one
/// hour.
pub fn duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// A bit rate given in bits per second: `N kbps`.
pub fn bit_rate(bits_per_second: f64) -> String {
    tf!("{} kbps", (bits_per_second / 1000.0).round() as u64)
}

/// A sample rate in Hz: `44.1 kHz`.
pub fn sample_rate(hz: f64) -> String {
    tf!("{} kHz", nf_i18n::format::decimal(hz / 1000.0, 1))
}

/// An audio channel count: Mono, Stereo or `N channels`.
pub fn channels(count: u32) -> String {
    match count {
        1 => tr("Mono").to_string(),
        2 => tr("Stereo").to_string(),
        n => tf!("{n} channels"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_with_bytes() {
        assert_eq!(size_with_bytes(0), "0 bytes");
        assert_eq!(size_with_bytes(1), "1 byte");
        assert_eq!(size_with_bytes(999), "999 bytes");
        assert_eq!(size_with_bytes(2_401_337), "2.4 MB (2,401,337 bytes)");
        assert_eq!(size_with_bytes(1_234_567), "1.2 MB (1,234,567 bytes)");
    }

    #[test]
    fn folder_totals() {
        assert_eq!(
            folder_total(1_200_000_000, 3456),
            "1.2 GB on disk · 3,456 items"
        );
        assert_eq!(folder_total(0, 1), "0 B on disk · 1 item");
    }

    #[test]
    fn permission_strings() {
        assert_eq!(permissions(0o40755, true), "drwxr-xr-x (755)");
        assert_eq!(permissions(0o100640, false), "-rw-r----- (640)");
        assert_eq!(permissions(0o104755, false), "-rwsr-xr-x (4755)");
        assert_eq!(permissions(0o41777, true), "drwxrwxrwt (1777)");
        assert_eq!(permissions(0o102644, false), "-rw-r-Sr-- (2644)");
        assert_eq!(permissions(0, false), "---------- (0)");
    }

    #[test]
    fn media_values() {
        assert_eq!(duration(0.0), "0:00");
        assert_eq!(duration(59.6), "1:00");
        assert_eq!(duration(125.2), "2:05");
        assert_eq!(duration(3600.0), "1:00:00");
        assert_eq!(duration(3725.0), "1:02:05");
        assert_eq!(bit_rate(320_000.0), "320 kbps");
        assert_eq!(sample_rate(44_100.0), "44.1 kHz");
        assert_eq!(sample_rate(48_000.0), "48.0 kHz");
        assert_eq!(channels(1), "Mono");
        assert_eq!(channels(2), "Stereo");
        assert_eq!(channels(6), "6 channels");
        assert_eq!(dimensions(1920, 1080), "1920 × 1080");
        assert_eq!(owner("me", "staff"), "me (staff)");
    }

    #[test]
    fn unknown_dates() {
        assert_eq!(date_or_dash(None), "--");
    }
}
