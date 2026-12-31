//! Text and code previews (spec 32 §4.3): text detection, decoding, line
//! preparation and syntax highlighting with `syntect` (pure-Rust regex
//! engine, bundled syntaxes and themes). Building runs off the main thread.

use std::io::Read;
use std::ops::Range;
use std::path::Path;
use std::sync::OnceLock;

use gpui::{div, prelude::*, AnyElement, StyledText, UniformListScrollHandle};
use gpui::{px, uniform_list, FontStyle, FontWeight, HighlightStyle, Hsla, Rgba, SharedString};
use nf_i18n::tr;
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle as SynFontStyle, ThemeSet};
use syntect::parsing::{SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

use crate::theme::Colors;

/// Most bytes read for a text preview.
pub const READ_LIMIT: usize = 1024 * 1024;
/// Most lines shown.
const MAX_LINES: usize = 20_000;
/// Highlighting only for files up to this size and line count.
const HIGHLIGHT_BYTES: usize = 256 * 1024;
const HIGHLIGHT_LINES: usize = 4_000;
/// Longer lines are clipped for display (they clip visually anyway).
const MAX_LINE_CHARS: usize = 1_000;
/// Binary detection window.
const SNIFF_BYTES: usize = 8 * 1024;
const SNIFF_CHARS: usize = 8_192;
const MAX_BAD_CHARS: usize = 32;
pub const ROW_HEIGHT: f32 = 17.0;

/// Read at most [`READ_LIMIT`] bytes of `path`; the flag says whether the
/// file has more.
pub fn read_head(path: &Path) -> std::io::Result<(Vec<u8>, bool)> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::with_capacity(READ_LIMIT.min(64 * 1024));
    file.take(READ_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    let more = bytes.len() > READ_LIMIT;
    bytes.truncate(READ_LIMIT);
    Ok((bytes, more))
}

/// Decode bytes as text, or `None` if they look binary: UTF-16 with a
/// byte-order mark; otherwise binary if the first 8 KiB contain a NUL, or
/// lossy UTF-8 gives more than 32 replacement characters within the first
/// 8,192 characters.
pub fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |little: bool| {
        let units = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if little {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => return Some(utf16(true)),
        [0xFE, 0xFF, ..] => return Some(utf16(false)),
        _ => {}
    }
    if bytes[..bytes.len().min(SNIFF_BYTES)].contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let bad = text
        .chars()
        .take(SNIFF_CHARS)
        .filter(|&c| c == char::REPLACEMENT_CHARACTER)
        .count();
    if bad > MAX_BAD_CHARS {
        return None;
    }
    let text = text.into_owned();
    Some(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

/// Read `path` as text: `(text, more_than_1_MiB)`, or `None` if binary or
/// unreadable.
pub fn read_text(path: &Path) -> Option<(String, bool)> {
    let (bytes, more) = read_head(path).ok()?;
    decode(&bytes).map(|text| (text, more))
}

/// One display line with its highlight runs.
#[derive(Clone, Debug)]
pub struct TextLine {
    pub text: SharedString,
    pub runs: Vec<(Range<usize>, HighlightStyle)>,
}

#[derive(Clone, Debug)]
pub struct TextPreview {
    pub lines: Vec<TextLine>,
    /// The file is longer than what was read.
    pub truncated: bool,
    /// Whether highlighting was applied (otherwise theme text colour).
    #[cfg_attr(not(test), allow(dead_code))]
    pub highlighted: bool,
}

impl TextPreview {
    /// Estimated memory: characters plus a per-line overhead.
    pub fn byte_size(&self) -> usize {
        self.lines
            .iter()
            .map(|l| l.text.len() + 64 + l.runs.len() * 48)
            .sum()
    }
}

/// Expand tabs to the next multiple of four columns.
fn expand_tabs(segment: &str, column: &mut usize, out: &mut String) {
    for c in segment.chars() {
        if c == '\t' {
            let spaces = 4 - (*column % 4);
            out.extend(std::iter::repeat_n(' ', spaces));
            *column += spaces;
        } else {
            out.push(c);
            *column += 1;
        }
    }
}

/// Prepare display lines: strip line endings, expand tabs, clip very long
/// lines, keep at most 20,000.
pub fn plain_lines(text: &str) -> Vec<String> {
    text.split('\n')
        .take(MAX_LINES)
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let mut out = String::with_capacity(line.len());
            let mut column = 0;
            let clipped: String = line.chars().take(MAX_LINE_CHARS).collect();
            expand_tabs(&clipped, &mut column, &mut out);
            out
        })
        .collect()
}

struct Syntaxes {
    syntaxes: SyntaxSet,
    themes: ThemeSet,
}

fn syntaxes() -> &'static Syntaxes {
    static SYNTAXES: OnceLock<Syntaxes> = OnceLock::new();
    SYNTAXES.get_or_init(|| Syntaxes {
        syntaxes: SyntaxSet::load_defaults_newlines(),
        themes: ThemeSet::load_defaults(),
    })
}

/// The syntax for a file: by extension, else by file name, else by the
/// first line. "Plain Text" counts as none.
fn find_syntax<'a>(set: &'a SyntaxSet, name: &str, text: &str) -> Option<&'a SyntaxReference> {
    let ext = nf_core::entry::extension_of(name);
    let syntax = ext
        .as_deref()
        .and_then(|e| set.find_syntax_by_extension(e))
        .or_else(|| set.find_syntax_by_extension(name))
        .or_else(|| set.find_syntax_by_first_line(text.lines().next().unwrap_or("")));
    syntax.filter(|s| s.name != "Plain Text")
}

fn color(c: syntect::highlighting::Color) -> Hsla {
    Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: c.a as f32 / 255.0,
    }
    .into()
}

/// Highlight `text` (the name chooses the syntax). `None` if no syntax
/// applies or the file is over the limits.
fn highlight(name: &str, text: &str, dark: bool) -> Option<Vec<TextLine>> {
    if text.len() > HIGHLIGHT_BYTES || text.lines().count() > HIGHLIGHT_LINES {
        return None;
    }
    let s = syntaxes();
    let syntax = find_syntax(&s.syntaxes, name, text)?;
    let theme = &s.themes.themes[if dark {
        "base16-ocean.dark"
    } else {
        "InspiredGitHub"
    }];
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut lines = Vec::new();
    for line in LinesWithEndings::from(text).take(MAX_LINES) {
        let content = line.trim_end_matches(['\n', '\r']);
        match highlighter.highlight_line(line, &s.syntaxes) {
            Ok(regions) => {
                let mut out = String::with_capacity(content.len());
                let mut runs = Vec::new();
                let mut column = 0;
                let mut chars = 0;
                for (style, piece) in regions {
                    let piece = piece.trim_end_matches(['\n', '\r']);
                    if piece.is_empty() || chars >= MAX_LINE_CHARS {
                        continue;
                    }
                    let take: String = piece.chars().take(MAX_LINE_CHARS - chars).collect();
                    chars += take.chars().count();
                    let start = out.len();
                    expand_tabs(&take, &mut column, &mut out);
                    let fs = style.font_style;
                    runs.push((
                        start..out.len(),
                        HighlightStyle {
                            color: Some(color(style.foreground)),
                            font_weight: fs
                                .contains(SynFontStyle::BOLD)
                                .then_some(FontWeight::BOLD),
                            font_style: fs
                                .contains(SynFontStyle::ITALIC)
                                .then_some(FontStyle::Italic),
                            ..Default::default()
                        },
                    ));
                }
                lines.push(TextLine {
                    text: out.into(),
                    runs,
                });
            }
            // A line that fails to highlight is shown plain.
            Err(_) => lines.push(TextLine {
                text: plain_lines(content).remove(0).into(),
                runs: Vec::new(),
            }),
        }
    }
    if text.ends_with('\n') {
        lines.push(TextLine {
            text: SharedString::default(),
            runs: Vec::new(),
        });
    }
    Some(lines)
}

/// Build the text preview for `name` with content `text`.
pub fn build(name: &str, text: &str, truncated: bool, dark: bool) -> TextPreview {
    match highlight(name, text, dark) {
        Some(lines) => TextPreview {
            lines,
            truncated,
            highlighted: true,
        },
        None => TextPreview {
            lines: plain_lines(text)
                .into_iter()
                .map(|l| TextLine {
                    text: l.into(),
                    runs: Vec::new(),
                })
                .collect(),
            truncated,
            highlighted: false,
        },
    }
}

/// Load syntaxes and themes ahead of the first highlighted preview.
pub fn warm_up() {
    syntaxes();
}

/// The virtualised text panel: line numbers in a muted gutter, no wrapping.
pub fn render(
    preview: &std::sync::Arc<super::content::PreviewContent>,
    text: &TextPreview,
    scroll: &UniformListScrollHandle,
    theme: &Colors,
) -> AnyElement {
    let digits = text.lines.len().max(1).to_string().len();
    let gutter = px(digits as f32 * 7.5 + 12.0);
    let count = text.lines.len();
    let content = preview.clone();
    let muted = theme.text_muted;
    let text_color = theme.text;
    let list = uniform_list("preview-text-lines", count, move |range, _window, _cx| {
        let super::content::PreviewContent::Text(text) = &*content else {
            return Vec::new();
        };
        range
            .filter_map(|ix| text.lines.get(ix).map(|line| (ix, line)))
            .map(|(ix, line)| {
                div()
                    .h(px(ROW_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_none()
                            .w(gutter)
                            .pr(px(8.))
                            .flex()
                            .justify_end()
                            .text_color(muted)
                            .child(SharedString::from((ix + 1).to_string())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_color(text_color)
                            .child(
                                StyledText::new(line.text.clone())
                                    .with_highlights(line.runs.clone()),
                            ),
                    )
                    .into_any_element()
            })
            .collect()
    })
    .track_scroll(scroll.clone())
    .size_full();
    let panel = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .py(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .overflow_hidden()
        .font_family("Menlo")
        .text_size(px(11.))
        .child(list);
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(panel)
        .when(text.truncated, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(theme.text_muted)
                    .child(tr("Showing the first 1 MB")),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_binary() {
        assert!(decode(b"hello\nworld").is_some());
        assert!(decode(b"abc\0def").is_none());
        let mut bad = Vec::new();
        for _ in 0..40 {
            bad.extend_from_slice(&[0xC3, 0x28]); // invalid UTF-8
        }
        assert!(decode(&bad).is_none());
        let mut few = b"text ".to_vec();
        for _ in 0..10 {
            few.extend_from_slice(&[0xC3, 0x28]);
        }
        assert!(decode(&few).is_some());
    }

    #[test]
    fn decodes_utf16_and_strips_bom() {
        let le = [0xFF, 0xFE, b'h', 0, b'i', 0];
        assert_eq!(decode(&le).as_deref(), Some("hi"));
        let be = [0xFE, 0xFF, 0, b'o', 0, b'k'];
        assert_eq!(decode(&be).as_deref(), Some("ok"));
        assert_eq!(decode("\u{feff}abc".as_bytes()).as_deref(), Some("abc"));
    }

    #[test]
    fn prepares_lines() {
        let lines = plain_lines("a\tb\r\n\tc\nlast");
        assert_eq!(lines, vec!["a   b", "    c", "last"]);
        let many = "x\n".repeat(30_000);
        assert_eq!(plain_lines(&many).len(), MAX_LINES);
        let long = "y".repeat(5_000);
        assert_eq!(plain_lines(&long)[0].len(), MAX_LINE_CHARS);
    }

    #[test]
    fn highlights_rust() {
        let preview = build("main.rs", "fn main() {\n\tlet x = 1;\n}\n", false, true);
        assert!(preview.highlighted);
        assert_eq!(preview.lines.len(), 4);
        assert_eq!(preview.lines[1].text.as_ref(), "    let x = 1;");
        let runs = &preview.lines[0].runs;
        assert!(runs.len() > 1);
        assert_eq!(runs.last().unwrap().0.end, "fn main() {".len());
    }

    #[test]
    fn plain_text_is_not_highlighted() {
        let preview = build("notes.txt", "just words", false, false);
        assert!(!preview.highlighted);
        assert_eq!(preview.lines.len(), 1);
        let big = "a = 1\n".repeat(HIGHLIGHT_LINES + 1);
        assert!(!build("big.py", &big, false, false).highlighted);
    }

    #[test]
    fn syntax_by_name_and_first_line() {
        let s = syntaxes();
        assert!(find_syntax(&s.syntaxes, "Makefile", "all:\n").is_some());
        assert!(find_syntax(&s.syntaxes, "script", "#!/bin/bash\necho hi\n").is_some());
        assert!(find_syntax(&s.syntaxes, "notes", "hello").is_none());
    }
}
