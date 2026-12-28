//! Asking GitHub for the latest release (docs/specs/28-updater.md "Update
//! check"). Uses the system `curl`; no credentials, no telemetry.

use std::process::Command;

use anyhow::{anyhow, bail, Context, Result};
use nf_i18n::{tf, tr};

/// The repository releases come from (decision 5).
pub const REPOSITORY: &str = "PendelinP/NotFinder";
/// The stable DMG asset name of every release.
pub const DMG_ASSET: &str = "NotFinder.dmg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The tag, e.g. `v0.6.1`.
    pub tag: String,
    /// The release page.
    pub page_url: String,
    /// The DMG of exactly this tag.
    pub dmg_url: String,
}

impl Release {
    pub fn for_tag(tag: &str, page_url: Option<&str>) -> Self {
        Release {
            tag: tag.to_string(),
            page_url: page_url
                .map(str::to_string)
                .unwrap_or_else(|| format!("https://github.com/{REPOSITORY}/releases/tag/{tag}")),
            dmg_url: format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{DMG_ASSET}"),
        }
    }
}

/// Parse the REST API's "latest release" answer.
pub fn parse_latest(json: &str) -> Result<Release> {
    let value: serde_json::Value = serde_json::from_str(json).context(tr("unexpected response"))?;
    let tag = value
        .get("tag_name")
        .and_then(|t| t.as_str())
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| anyhow!(tr("the response has no release tag")))?;
    let page = value.get("html_url").and_then(|u| u.as_str());
    Ok(Release::for_tag(tag.trim(), page))
}

/// The latest published release. Blocks for up to about 8 s.
pub fn latest_release() -> Result<Release> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases/latest");
    let output = Command::new("/usr/bin/curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "8",
            "--header",
            "Accept: application/vnd.github+json",
            "--user-agent",
            "NotFinder-updater",
            &url,
        ])
        .output()
        .context(tr("can't run curl"))?;
    if !output.status.success() {
        bail!(tf!(
            "GitHub didn't answer: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_latest(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_latest_release() {
        let json = r#"{ "tag_name": "v0.6.1", "html_url": "https://github.com/PendelinP/NotFinder/releases/tag/v0.6.1", "draft": false }"#;
        let release = parse_latest(json).unwrap();
        assert_eq!(release.tag, "v0.6.1");
        assert_eq!(
            release.dmg_url,
            "https://github.com/PendelinP/NotFinder/releases/download/v0.6.1/NotFinder.dmg"
        );
        assert!(release.page_url.ends_with("/releases/tag/v0.6.1"));
    }

    #[test]
    fn rejects_unexpected_answers() {
        assert!(parse_latest("rate limited").is_err());
        assert!(parse_latest(r#"{ "message": "Not Found" }"#).is_err());
        assert!(parse_latest(r#"{ "tag_name": "" }"#).is_err());
        let fallback = parse_latest(r#"{ "tag_name": "v1.0.0" }"#).unwrap();
        assert!(fallback.page_url.ends_with("/releases/tag/v1.0.0"));
    }
}
