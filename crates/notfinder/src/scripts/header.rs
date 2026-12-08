//! The optional metadata header of a script action (spec 26): within the
//! first 40 lines, comment lines such as
//!
//! ```text
//! # @notfinder.name: Copy Path
//! # @notfinder.types: image, pdf
//! # @notfinder.timeout: 5m
//! ```
//!
//! Keys are case-insensitive; empty values are ignored; the first value of
//! a key wins. Comments start with `#` (shell, Python, Ruby, …), `//`
//! (JavaScript, Swift) or `--` (Lua, AppleScript). Pure and tested.

use std::time::Duration;

/// How many lines from the top are searched for header keys.
pub const HEADER_LINES: usize = 40;

/// The longest run time a header may ask for.
pub const MAX_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);

/// How long a script may run before it is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// No limit (`@notfinder.timeout: none`).
    Unlimited,
    After(Duration),
}

/// The keys found in a script's header.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    /// `@notfinder.name`: the menu label.
    pub name: Option<String>,
    /// `@notfinder.types`: the raw, comma-separated type filter list.
    pub types: Option<String>,
    /// `@notfinder.timeout`: seconds, or with an `s`/`m`/`h` suffix, or
    /// `none`.
    pub timeout: Option<Limit>,
}

/// Read the header from the start of a script's text.
pub fn parse(text: &str) -> Header {
    let mut header = Header::default();
    for line in text.lines().take(HEADER_LINES) {
        let Some((key, value)) = field(line) else {
            continue;
        };
        match key.as_str() {
            "name" if header.name.is_none() => header.name = Some(value.to_string()),
            "types" | "type" if header.types.is_none() => header.types = Some(value.to_string()),
            "timeout" if header.timeout.is_none() => header.timeout = parse_timeout(value),
            _ => {}
        }
    }
    header
}

/// `# @notfinder.key: value` → (lowercase key, trimmed value). `None` for
/// other lines and for empty keys or values.
fn field(line: &str) -> Option<(String, &str)> {
    let line = line.trim_start();
    let marker = match line.as_bytes() {
        [b'#', b'!', ..] => return None,
        [b'#', ..] => '#',
        [b'/', b'/', ..] => '/',
        [b'-', b'-', ..] => '-',
        _ => return None,
    };
    let rest = line.trim_start_matches(marker).trim_start();
    const PREFIX: &str = "@notfinder.";
    let head = rest.get(..PREFIX.len())?;
    if !head.eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let (key, value) = rest[PREFIX.len()..].split_once(':')?;
    let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
    (!key.is_empty() && !value.is_empty()).then_some((key, value))
}

/// `90`, `90s`, `5m`, `5 min`, `1h`, or `none` / `never` / `off` / `0`.
/// Anything else is ignored (`None`), so the default applies.
pub fn parse_timeout(value: &str) -> Option<Limit> {
    let value = value.trim().to_ascii_lowercase();
    if matches!(value.as_str(), "none" | "never" | "off" | "0") {
        return Some(Limit::Unlimited);
    }
    let digits_end = value
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(value.len());
    let number: u64 = value[..digits_end].parse().ok()?;
    let unit = match value[digits_end..].trim() {
        "" | "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "h" | "hr" | "hour" | "hours" => 60 * 60,
        _ => return None,
    };
    if number == 0 {
        return Some(Limit::Unlimited);
    }
    let secs = number.saturating_mul(unit);
    Some(Limit::After(Duration::from_secs(secs).min(MAX_TIMEOUT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_name_types_and_timeout() {
        let text = "#!/bin/sh\n# @notfinder.name: Copy Path\n#  @NotFinder.TYPES :  png, JPG \n\
                    # @notfinder.timeout: 5m\necho hi\n";
        let header = parse(text);
        assert_eq!(header.name.as_deref(), Some("Copy Path"));
        assert_eq!(header.types.as_deref(), Some("png, JPG"));
        assert_eq!(header.timeout, Some(Limit::After(Duration::from_secs(300))));
    }

    #[test]
    fn other_comment_styles() {
        let js = "#!/usr/bin/env node\n// @notfinder.name: Resize\n";
        assert_eq!(parse(js).name.as_deref(), Some("Resize"));
        let lua = "-- @notfinder.types: folder\n";
        assert_eq!(parse(lua).types.as_deref(), Some("folder"));
        let hashes = "## @notfinder.name: Twice\n";
        assert_eq!(parse(hashes).name.as_deref(), Some("Twice"));
    }

    #[test]
    fn ignores_empty_values_code_lines_and_the_shebang() {
        let text = "#!/bin/sh @notfinder.name: no\n# @notfinder.name:\n\
                    echo '# @notfinder.types: png'\n# @notfinder.name: Real\n";
        let header = parse(text);
        assert_eq!(header.name.as_deref(), Some("Real"));
        assert_eq!(header.types, None);
    }

    #[test]
    fn first_value_wins_and_unknown_keys_are_ignored() {
        let text = "# @notfinder.name: One\n# @notfinder.name: Two\n# @notfinder.color: red\n";
        assert_eq!(parse(text).name.as_deref(), Some("One"));
    }

    #[test]
    fn only_the_first_40_lines_count() {
        let mut text = "# filler\n".repeat(HEADER_LINES);
        text.push_str("# @notfinder.name: Late\n");
        assert_eq!(parse(&text).name, None);
        let mut text = "# filler\n".repeat(HEADER_LINES - 1);
        text.push_str("# @notfinder.name: Just In\n");
        assert_eq!(parse(&text).name.as_deref(), Some("Just In"));
    }

    #[test]
    fn timeouts() {
        let secs = |s| Some(Limit::After(Duration::from_secs(s)));
        assert_eq!(parse_timeout("90"), secs(90));
        assert_eq!(parse_timeout("90s"), secs(90));
        assert_eq!(parse_timeout("2 min"), secs(120));
        assert_eq!(parse_timeout("1H"), secs(3600));
        assert_eq!(parse_timeout("none"), Some(Limit::Unlimited));
        assert_eq!(parse_timeout("0"), Some(Limit::Unlimited));
        assert_eq!(parse_timeout("99999h"), Some(Limit::After(MAX_TIMEOUT)));
        assert_eq!(parse_timeout("soon"), None);
        assert_eq!(parse_timeout("5 days"), None);
        assert_eq!(parse_timeout("-3"), None);
    }
}
