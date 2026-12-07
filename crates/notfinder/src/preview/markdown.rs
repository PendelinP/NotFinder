//! Markdown previews (spec 32 §4.4): CommonMark parsed with
//! `pulldown-cmark` into simple blocks (pure, off the main thread), drawn
//! in the theme's colours.

use std::ops::Range;

use gpui::{
    div, prelude::*, px, AnyElement, FontStyle, FontWeight, HighlightStyle, ScrollHandle,
    SharedString, StyledText, UnderlineStyle,
};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::theme::Colors;

const MAX_BLOCKS: usize = 2_000;
const MAX_CODE_LINES: usize = 400;

/// Inline styling of a run of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: bool,
}

/// Text with inline style runs (byte ranges into `text`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    pub text: String,
    pub runs: Vec<(Range<usize>, Inline)>,
}

impl Rich {
    fn push(&mut self, text: &str, style: Inline) {
        let start = self.text.len();
        self.text.push_str(text);
        if style != Inline::default() {
            self.runs.push((start..self.text.len(), style));
        }
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Rich),
    Paragraph(Rich),
    /// `depth` starts at 0; `marker` is "•", "3." or a task box.
    ListItem {
        depth: usize,
        marker: String,
        text: Rich,
    },
    Quote(Rich),
    Code(Vec<String>),
    Rule,
}

/// A list being parsed: the next number of an ordered list.
struct ListState {
    next: Option<u64>,
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    current: Rich,
    style: Inline,
    lists: Vec<ListState>,
    /// The marker of the list item being filled.
    item_marker: Option<String>,
    quote_depth: usize,
    heading: Option<u8>,
    code: Option<String>,
}

impl Builder {
    /// Close the text collected so far into a block.
    fn flush(&mut self) {
        let text = std::mem::take(&mut self.current);
        if let Some(marker) = self.item_marker.take() {
            self.blocks.push(Block::ListItem {
                depth: self.lists.len().saturating_sub(1),
                marker,
                text,
            });
            return;
        }
        if text.is_blank() {
            return;
        }
        let block = match self.heading {
            Some(level) => Block::Heading(level, text),
            None if self.quote_depth > 0 => Block::Quote(text),
            None => Block::Paragraph(text),
        };
        self.blocks.push(block);
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.current.push(&text, self.style),
            },
            Event::Code(text) => self.current.push(
                &text,
                Inline {
                    code: true,
                    ..self.style
                },
            ),
            Event::Html(html) | Event::InlineHtml(html) => self.current.push(&html, self.style),
            Event::InlineMath(t) | Event::DisplayMath(t) => self.current.push(&t, self.style),
            Event::SoftBreak => self.current.push(" ", self.style),
            Event::HardBreak => self.current.push("\n", self.style),
            Event::Rule => {
                self.flush();
                self.blocks.push(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                self.item_marker = Some(if done { "☑" } else { "☐" }.to_string());
            }
            Event::FootnoteReference(name) => self.current.push(&format!("[{name}]"), self.style),
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(heading_level(level));
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quote_depth += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                // A nested list ends the parent item's own text.
                if self.item_marker.is_some() {
                    self.flush();
                }
                self.lists.push(ListState { next: start });
            }
            Tag::Item => {
                self.flush();
                let marker = match self.lists.last_mut().and_then(|l| l.next.as_mut()) {
                    Some(n) => {
                        let marker = format!("{n}.");
                        *n += 1;
                        marker
                    }
                    None => "•".to_string(),
                };
                self.item_marker = Some(marker);
            }
            Tag::Emphasis => self.style.italic = true,
            Tag::Strong => self.style.bold = true,
            Tag::Link { .. } => self.style.link = true,
            Tag::Paragraph if self.item_marker.is_none() => self.flush(),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::Paragraph => {
                // Paragraphs inside a list item stay in the item.
                if self.item_marker.is_none() {
                    self.flush();
                }
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote_depth = self.quote_depth.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                let lines = code
                    .trim_end_matches('\n')
                    .split('\n')
                    .take(MAX_CODE_LINES)
                    .map(|l| l.replace('\t', "    "))
                    .collect();
                self.blocks.push(Block::Code(lines));
            }
            TagEnd::Item => {
                if self.item_marker.is_some() {
                    self.flush();
                }
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Emphasis => self.style.italic = false,
            TagEnd::Strong => self.style.bold = false,
            TagEnd::Link => self.style.link = false,
            _ => {}
        }
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Parse Markdown into at most ~2,000 blocks.
pub fn parse(source: &str) -> Vec<Block> {
    let mut builder = Builder::default();
    let parser = Parser::new_ext(
        source,
        Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH,
    );
    for event in parser {
        builder.event(event);
        if builder.blocks.len() >= MAX_BLOCKS {
            break;
        }
    }
    builder.flush();
    builder.blocks.truncate(MAX_BLOCKS);
    builder.blocks
}

/// Estimated memory of parsed blocks.
pub fn byte_size(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            Block::Heading(_, r) | Block::Paragraph(r) | Block::Quote(r) => r.text.len() + 64,
            Block::ListItem { text, .. } => text.text.len() + 64,
            Block::Code(lines) => lines.iter().map(|l| l.len() + 32).sum(),
            Block::Rule => 16,
        })
        .sum()
}

fn styled(rich: &Rich, theme: &Colors) -> StyledText {
    let tint = theme.text.opacity(0.08);
    let accent = theme.accent;
    let runs = rich.runs.iter().map(|(range, inline)| {
        let mut style = HighlightStyle::default();
        if inline.bold {
            style.font_weight = Some(FontWeight::BOLD);
        }
        if inline.italic {
            style.font_style = Some(FontStyle::Italic);
        }
        if inline.code {
            style.background_color = Some(tint);
        }
        if inline.link {
            style.color = Some(accent);
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(accent),
                wavy: false,
            });
        }
        (range.clone(), style)
    });
    StyledText::new(SharedString::from(rich.text.clone())).with_highlights(runs.collect::<Vec<_>>())
}

fn render_block(block: &Block, theme: &Colors) -> AnyElement {
    match block {
        Block::Heading(level, text) => {
            let size = match level {
                1 => 22.,
                2 => 17.,
                _ => 13.,
            };
            div()
                .w_full()
                .text_size(px(size))
                .font_weight(FontWeight::BOLD)
                .when(*level == 1, |d| {
                    d.pb(px(4.)).border_b_1().border_color(theme.border)
                })
                .child(styled(text, theme))
                .into_any_element()
        }
        Block::Paragraph(text) => div().w_full().child(styled(text, theme)).into_any_element(),
        Block::ListItem {
            depth,
            marker,
            text,
        } => div()
            .w_full()
            .pl(px(16. * *depth as f32))
            .flex()
            .flex_row()
            .gap(px(6.))
            .child(
                div()
                    .flex_none()
                    .min_w(px(14.))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(marker.clone())),
            )
            .child(div().flex_1().min_w_0().child(styled(text, theme)))
            .into_any_element(),
        Block::Quote(text) => div()
            .w_full()
            .pl(px(12.))
            .border_l_2()
            .border_color(theme.border_strong)
            .text_color(theme.text_muted)
            .child(styled(text, theme))
            .into_any_element(),
        Block::Code(lines) => div()
            .w_full()
            .p(px(8.))
            .rounded(px(4.))
            .bg(theme.text.opacity(0.06))
            .overflow_hidden()
            .font_family("Menlo")
            .text_size(px(11.))
            .children(lines.iter().map(|line| {
                div()
                    .whitespace_nowrap()
                    .child(SharedString::from(if line.is_empty() {
                        " ".to_string()
                    } else {
                        line.clone()
                    }))
            }))
            .into_any_element(),
        Block::Rule => div().w_full().h(px(1.)).bg(theme.border).into_any_element(),
    }
}

/// The scrollable Markdown panel.
pub fn render(blocks: &[Block], scroll: &ScrollHandle, theme: &Colors) -> AnyElement {
    div()
        .id("preview-markdown")
        .size_full()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .overflow_y_scroll()
        .track_scroll(scroll)
        .child(
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(theme.text)
                .children(blocks.iter().map(|b| render_block(b, theme))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(block: &Block) -> &str {
        match block {
            Block::Heading(_, r) | Block::Paragraph(r) | Block::Quote(r) => &r.text,
            Block::ListItem { text, .. } => &text.text,
            _ => "",
        }
    }

    #[test]
    fn headings_paragraphs_and_inline() {
        let blocks = parse("# Title\n\nSome **bold** and *it* and `code`\nnext line\n\n---\n");
        assert_eq!(blocks.len(), 3);
        assert!(matches!(&blocks[0], Block::Heading(1, r) if r.text == "Title"));
        let Block::Paragraph(p) = &blocks[1] else {
            panic!("{blocks:?}")
        };
        assert_eq!(p.text, "Some bold and it and code next line");
        let bold = &p.runs[0];
        assert_eq!(&p.text[bold.0.clone()], "bold");
        assert!(bold.1.bold);
        assert!(p
            .runs
            .iter()
            .any(|(r, s)| s.code && &p.text[r.clone()] == "code"));
        assert_eq!(blocks[2], Block::Rule);
    }

    #[test]
    fn lists_nest_and_number() {
        let blocks = parse("- a\n  - b\n- c\n\n3. x\n4. y\n\n- [ ] todo\n- [x] done\n");
        let items: Vec<_> = blocks
            .iter()
            .map(|b| match b {
                Block::ListItem {
                    depth,
                    marker,
                    text,
                } => (*depth, marker.as_str(), text.text.as_str()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            items,
            vec![
                (0, "•", "a"),
                (1, "•", "b"),
                (0, "•", "c"),
                (0, "3.", "x"),
                (0, "4.", "y"),
                (0, "☐", "todo"),
                (0, "☑", "done"),
            ]
        );
    }

    #[test]
    fn quotes_code_and_html() {
        let blocks = parse("> quoted\n\n```rust\nfn a() {}\n\tb\n```\n\n<b>raw</b>\n");
        assert!(matches!(&blocks[0], Block::Quote(r) if r.text == "quoted"));
        assert_eq!(
            blocks[1],
            Block::Code(vec!["fn a() {}".into(), "    b".into()])
        );
        assert_eq!(text(&blocks[2]).trim(), "<b>raw</b>");
    }

    #[test]
    fn links_and_hard_breaks() {
        let blocks = parse("see [docs](http://x) now  \nnext");
        let Block::Paragraph(p) = &blocks[0] else {
            panic!()
        };
        assert_eq!(p.text, "see docs now\nnext");
        assert!(p
            .runs
            .iter()
            .any(|(r, s)| s.link && &p.text[r.clone()] == "docs"));
    }

    #[test]
    fn caps_blocks() {
        let source = "para\n\n".repeat(3_000);
        assert_eq!(parse(&source).len(), MAX_BLOCKS);
    }
}
