//! Audio/video details from Spotlight metadata (docs/specs/32 §4.8).
//!
//! The text comes from `mdls` (indexed files) or `mdimport -t -d2` (runs
//! the importer on files Spotlight hasn't indexed, such as temporary or
//! external ones). Both print `kMDItemName = value` lines; this module
//! parses either form. Pure.

use std::collections::HashMap;

use super::format;

/// The attributes requested from Spotlight.
pub const ATTRIBUTES: &[&str] = &[
    "kMDItemTitle",
    "kMDItemAuthors",
    "kMDItemAlbum",
    "kMDItemDurationSeconds",
    "kMDItemPixelWidth",
    "kMDItemPixelHeight",
    "kMDItemCodecs",
    "kMDItemTotalBitRate",
    "kMDItemAudioBitRate",
    "kMDItemAudioSampleRate",
    "kMDItemAudioChannelCount",
];

/// Media details; every field is optional.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaDetails {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codecs: Vec<String>,
    pub bit_rate_kbps: Option<f64>,
    pub sample_rate: Option<f64>,
    pub channels: Option<u32>,
}

impl MediaDetails {
    /// True if Spotlight knew nothing useful.
    pub fn is_empty(&self) -> bool {
        self == &MediaDetails::default()
    }

    /// Parse `mdls` or `mdimport -t -d2` output.
    pub fn parse(text: &str) -> MediaDetails {
        let values = parse_values(text);
        let first = |key: &str| values.get(key).and_then(|v| v.first()).cloned();
        let number = |key: &str| first(key).and_then(|v| v.parse::<f64>().ok());
        // kMDItemTotalBitRate is in kbps; kMDItemAudioBitRate in bits/s.
        let bit_rate_kbps = number("kMDItemTotalBitRate")
            .filter(|&v| v > 0.0)
            .or_else(|| number("kMDItemAudioBitRate").map(|bps| bps / 1000.0))
            .filter(|&v| v > 0.0);
        MediaDetails {
            title: first("kMDItemTitle"),
            artist: values
                .get("kMDItemAuthors")
                .filter(|v| !v.is_empty())
                .map(|v| v.join(", ")),
            album: first("kMDItemAlbum"),
            duration: number("kMDItemDurationSeconds").filter(|&d| d > 0.0),
            width: number("kMDItemPixelWidth")
                .map(|v| v as u32)
                .filter(|&v| v > 0),
            height: number("kMDItemPixelHeight")
                .map(|v| v as u32)
                .filter(|&v| v > 0),
            codecs: values.get("kMDItemCodecs").cloned().unwrap_or_default(),
            bit_rate_kbps,
            sample_rate: number("kMDItemAudioSampleRate").filter(|&v| v > 0.0),
            channels: number("kMDItemAudioChannelCount")
                .map(|v| v as u32)
                .filter(|&v| v > 0),
        }
    }

    /// Label/value rows, unknown ones omitted.
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = Vec::new();
        let mut push = |label, value: Option<String>| {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                rows.push((label, value));
            }
        };
        push("Title", self.title.clone());
        push("Artist", self.artist.clone());
        push("Album", self.album.clone());
        push("Duration", self.duration.map(format::duration));
        push(
            "Dimensions",
            self.width
                .zip(self.height)
                .map(|(w, h)| format::dimensions(w, h)),
        );
        push(
            "Codecs",
            (!self.codecs.is_empty()).then(|| self.codecs.join(", ")),
        );
        push(
            "Bit rate",
            self.bit_rate_kbps
                .map(|kbps| format::bit_rate(kbps * 1000.0)),
        );
        push("Sample rate", self.sample_rate.map(format::sample_rate));
        push("Channels", self.channels.map(format::channels));
        rows
    }
}

/// `kMDItem…` keys with their values (arrays give several, `(null)` none).
fn parse_values(text: &str) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = unquote(key.trim());
        if !key.starts_with("kMDItem") {
            continue;
        }
        let value = value.trim().trim_end_matches(';').trim();
        let values = if value == "(null)" || value.is_empty() {
            Vec::new()
        } else if value.starts_with('(') {
            let mut items = Vec::new();
            let inline = value.trim_start_matches('(').trim_end_matches(')');
            if value.ends_with(')') {
                items.extend(split_items(inline));
            } else {
                for line in lines.by_ref() {
                    let line = line.trim().trim_end_matches(';');
                    if line.starts_with(')') {
                        break;
                    }
                    items.extend(split_items(line));
                }
            }
            items
        } else if value.starts_with('{') {
            // Localized dictionaries (kMDItemKind, …) aren't used.
            if !value.ends_with('}') {
                for line in lines.by_ref() {
                    if line.trim().starts_with('}') {
                        break;
                    }
                }
            }
            continue;
        } else {
            vec![unquote(value)]
        };
        if !values.is_empty() {
            out.insert(key, values);
        }
    }
    out
}

fn split_items(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split(',')
        .map(|item| unquote(item.trim()))
        .filter(|item| !item.is_empty())
}

/// Strip surrounding quotes and decode `\"`, `\\` and `\Uxxxx` escapes.
fn unquote(value: &str) -> String {
    let inner = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('U') | Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => out.push_str(&hex),
                }
            }
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MDLS: &str = r#"kMDItemAlbum             = "Greatest Hits"
kMDItemAudioBitRate      = 256000
kMDItemAudioChannelCount = 2
kMDItemAudioSampleRate   = 44100
kMDItemAuthors           = (
    "The Band",
    "Guest"
)
kMDItemCodecs            = (
    "H.264",
    AAC
)
kMDItemDurationSeconds   = 3725.4
kMDItemPixelHeight       = (null)
kMDItemPixelWidth        = (null)
kMDItemTitle             = "Song \"One\""
kMDItemTotalBitRate      = (null)
"#;

    const MDIMPORT: &str = r#"Imported '/tmp/a.mov' of type 'com.apple.quicktime-movie' with plugIn /System/Library/Spotlight/Video.mdimporter.
33 attributes returned
{
    "_kMDItemFileName" = "a.mov";
    kMDItemCodecs =     (
        "H.264"
    );
    kMDItemDurationSeconds = "9.248333333333333";
    kMDItemKind =     {
        "" = "QuickTime movie";
        de = "QuickTime-Film";
    };
    kMDItemPixelHeight = 280;
    kMDItemPixelWidth = 512;
    kMDItemTitle = "Caf\U00e9";
    kMDItemTotalBitRate = 685;
}
"#;

    #[test]
    fn parses_mdls() {
        let d = MediaDetails::parse(MDLS);
        assert_eq!(d.title.as_deref(), Some("Song \"One\""));
        assert_eq!(d.artist.as_deref(), Some("The Band, Guest"));
        assert_eq!(d.album.as_deref(), Some("Greatest Hits"));
        assert_eq!(d.duration, Some(3725.4));
        assert_eq!(d.width, None);
        assert_eq!(d.codecs, vec!["H.264", "AAC"]);
        assert_eq!(d.bit_rate_kbps, Some(256.0));
        assert_eq!(d.sample_rate, Some(44100.0));
        assert_eq!(d.channels, Some(2));
        let rows = d.rows();
        assert_eq!(
            rows,
            vec![
                ("Title", "Song \"One\"".to_string()),
                ("Artist", "The Band, Guest".to_string()),
                ("Album", "Greatest Hits".to_string()),
                ("Duration", "1:02:05".to_string()),
                ("Codecs", "H.264, AAC".to_string()),
                ("Bit rate", "256 kbps".to_string()),
                ("Sample rate", "44.1 kHz".to_string()),
                ("Channels", "Stereo".to_string()),
            ]
        );
    }

    #[test]
    fn parses_mdimport() {
        let d = MediaDetails::parse(MDIMPORT);
        assert_eq!(d.title.as_deref(), Some("Café"));
        assert_eq!(d.duration.map(|d| d.round()), Some(9.0));
        assert_eq!((d.width, d.height), (Some(512), Some(280)));
        assert_eq!(d.codecs, vec!["H.264"]);
        assert_eq!(d.bit_rate_kbps, Some(685.0));
        let rows = d.rows();
        assert!(rows.contains(&("Dimensions", "512 × 280".to_string())));
        assert!(rows.contains(&("Duration", "0:09".to_string())));
    }

    #[test]
    fn empty_when_unknown() {
        let d = MediaDetails::parse("kMDItemTitle = (null)\nkMDItemCodecs = (null)\n");
        assert!(d.is_empty());
        assert!(d.rows().is_empty());
    }
}
