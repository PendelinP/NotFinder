//! String literals of Rust source code and the placeholders in them. Shared
//! by the macro and by nf-i18n's check of the translations (`#[path]`).

/// The text a string literal stands for (`"a\u{2019}s"` → `a’s`), or `None`
/// if `source` isn't a plain or raw string literal.
pub fn unescape(source: &str) -> Option<String> {
    if let Some(raw) = source.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let inner = raw.get(hashes + 1..raw.len().checked_sub(hashes + 1)?)?;
        return Some(inner.to_string());
    }
    let inner = source.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                out.push(u8::from_str_radix(&hex, 16).ok()? as char);
            }
            'u' => {
                let hex: String = chars
                    .by_ref()
                    .skip(1)
                    .take_while(|c| *c != '}')
                    .filter(|c| *c != '_')
                    .collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            // A line that goes on: the break and the indentation don't count.
            '\n' => while chars.next_if(|c| c.is_whitespace()).is_some() {},
            other => out.push(other),
        }
    }
    Some(out)
}

/// A `{…}` in a format string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placeholder {
    /// What stands before the colon: a name, a number or nothing.
    pub name: String,
    /// The format after the colon, without it: `.1`, `>3`, or nothing.
    pub spec: String,
}

/// The placeholders of a format string in their order; `{{` and `}}` are
/// braces and don't count.
pub fn placeholders(text: &str) -> Vec<Placeholder> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        if let Some(after) = rest.strip_prefix('{') {
            rest = after;
            continue;
        }
        let Some(close) = rest.find('}') else { break };
        let (name, spec) = rest[..close]
            .split_once(':')
            .unwrap_or((&rest[..close], ""));
        found.push(Placeholder {
            name: name.trim().to_string(),
            spec: spec.to_string(),
        });
        rest = &rest[close + 1..];
    }
    found
}
