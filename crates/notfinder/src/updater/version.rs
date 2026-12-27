//! Versions and the build id (docs/specs/28-updater.md, 40 F26). Pure.

use std::cmp::Ordering;

use nf_i18n::tf;

/// The running version (the workspace version).
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The build id: the short git commit baked in at compile time, or "dev".
///
/// Release builds can stamp it explicitly with `NOTFINDER_BUILD_ID`; builds
/// on GitHub Actions (the release workflow) get it from `GITHUB_SHA`, which
/// Actions sets for every job. Local builds have neither and say "dev".
pub fn build_id() -> String {
    build_id_from(option_env!("NOTFINDER_BUILD_ID"), option_env!("GITHUB_SHA"))
}

/// [`build_id`]'s rule, testable without the compile-time environment.
pub fn build_id_from(explicit: Option<&str>, github_sha: Option<&str>) -> String {
    fn clean(s: Option<&str>) -> Option<&str> {
        s.map(str::trim).filter(|s| !s.is_empty())
    }
    if let Some(id) = clean(explicit) {
        return id.to_string();
    }
    if let Some(sha) = clean(github_sha) {
        return sha.chars().take(7).collect();
    }
    "dev".to_string()
}

/// "Version 0.3.0 (1a2b3c4)".
pub fn version_line() -> String {
    tf!("Version {CURRENT} ({})", build_id())
}

/// The numeric components of a version tag: a leading `v`/`V` is dropped,
/// each dot-separated part counts by its leading digits (none = 0).
pub fn components(tag: &str) -> Vec<u64> {
    let tag = tag.trim();
    let tag = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag);
    tag.split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

/// Compare two version tags component-wise; missing parts count as 0.
pub fn compare(a: &str, b: &str) -> Ordering {
    let (a, b) = (components(a), components(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// Whether `tag` is strictly newer than `current`.
pub fn is_newer(tag: &str, current: &str) -> bool {
    compare(tag, current) == Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison() {
        assert!(is_newer("v0.6.1", "0.6.0"));
        assert!(is_newer("V1.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("v0.6.0", "0.6.0"));
        assert!(!is_newer("v0.6", "0.6.0"));
        assert!(!is_newer("v0.5.9", "0.6.0"));
        // Non-numeric parts count as 0; leading digits count.
        assert_eq!(components("v1.2-beta.x"), vec![1, 2, 0]);
        assert_eq!(components("2.0.0-rc1"), vec![2, 0, 0]);
        assert!(!is_newer("v0.6.0-rc1", "0.6.0"));
    }

    #[test]
    fn build_ids() {
        assert_eq!(build_id_from(None, None), "dev");
        assert_eq!(build_id_from(Some(""), Some("  ")), "dev");
        assert_eq!(build_id_from(None, Some("1a2b3c4d5e6f7a8b9c0d")), "1a2b3c4");
        assert_eq!(build_id_from(Some("abc1234"), Some("ffff")), "abc1234");
        assert!(version_line().starts_with(&format!("Version {CURRENT} (")));
    }
}
