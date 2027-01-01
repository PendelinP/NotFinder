//! Names and paths shortened in the middle (spec 40 F35) and names measured
//! for Column view's fitted widths. A text's width is the sum of its
//! characters' widths, each laid out on its own the way GPUI's line wrapper
//! measures them (so the font's size-specific spacing counts), and cached
//! per font size.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{div, prelude::*, px, Div, ElementId, Font, SharedString, Stateful, TextRun, Window};

/// The character widths of the UI font at one size.
struct CharWidths {
    size: f32,
    /// ASCII widths; NaN until measured.
    ascii: [f32; 128],
    other: HashMap<char, f32>,
}

thread_local! {
    static CACHE: RefCell<Vec<CharWidths>> = const { RefCell::new(Vec::new()) };
}

impl CharWidths {
    fn width(&mut self, c: char, font: &Font, window: &Window) -> f32 {
        let cached = match c as u32 {
            ascii @ 0..128 => self.ascii[ascii as usize],
            _ => self.other.get(&c).copied().unwrap_or(f32::NAN),
        };
        if !cached.is_nan() {
            return cached;
        }
        let mut buffer = [0; 4];
        let text = c.encode_utf8(&mut buffer);
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let width = f32::from(
            window
                .text_system()
                .layout_line(text, px(self.size), &[run], None)
                .width,
        );
        match c as u32 {
            ascii @ 0..128 => self.ascii[ascii as usize] = width,
            _ => {
                self.other.insert(c, width);
            }
        }
        width
    }
}

/// Run `f` with a function that gives a character's width at `font_size`
/// in the UI font.
fn with_widths<R>(
    font_size: f32,
    window: &Window,
    f: impl FnOnce(&mut dyn FnMut(char) -> f32) -> R,
) -> R {
    let font = gpui::TextStyle::default().font();
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let ix = match cache.iter().position(|w| w.size == font_size) {
            Some(ix) => ix,
            None => {
                cache.push(CharWidths {
                    size: font_size,
                    ascii: [f32::NAN; 128],
                    other: HashMap::new(),
                });
                cache.len() - 1
            }
        };
        let widths = &mut cache[ix];
        f(&mut |c| widths.width(c, &font, window))
    })
}

/// `name` shortened in the middle with "…" so it fits `width` px at
/// `font_size` in the UI font, like Finder: the start and the end (a
/// version, a date, the extension) stay visible.
pub fn fit_name(
    name: impl Into<SharedString>,
    width: f32,
    font_size: f32,
    window: &Window,
) -> SharedString {
    let name = name.into();
    if width <= 0.0 {
        return name;
    }
    with_widths(font_size, window, |measure| {
        // A little slack for kerning and rounding, as in `fit_text`.
        match nf_core::truncate::truncate_middle(&name, width - 2.0, measure) {
            Cow::Borrowed(_) => name.clone(),
            Cow::Owned(short) => short.into(),
        }
    })
}

/// The folder of an item in a column `width` px wide: `path` shortened in the
/// middle like a name, since similar folders often differ only at the end.
/// The tooltip has all of it, but only if something is missing.
pub fn path_text(
    id: impl Into<ElementId>,
    path: SharedString,
    width: f32,
    font_size: f32,
    window: &Window,
) -> Stateful<Div> {
    let shown = fit_name(path.clone(), width, font_size, window);
    let cut = shown != path;
    div()
        .id(id)
        .overflow_hidden()
        .whitespace_nowrap()
        .child(shown)
        .when(cut, |d| d.tooltip(crate::ui::path_tooltip(path)))
}

/// The width of `text` at `font_size` in the UI font.
pub fn text_width(text: &str, font_size: f32, window: &Window) -> f32 {
    with_widths(font_size, window, |measure| text.chars().map(measure).sum())
}

/// [`fit_name`] for an item named by its folder ("Videos/beach.mov"), which
/// loses its folder first. With the length of the folder in the result.
pub(super) fn fit_path(
    path: SharedString,
    width: f32,
    font_size: f32,
    window: &Window,
) -> (SharedString, usize) {
    if width <= 0.0 {
        return (path, 0);
    }
    with_widths(
        font_size,
        window,
        |measure| match nf_core::truncate::truncate_path(&path, width - 2.0, measure) {
            (Cow::Borrowed(_), folder) => (path.clone(), folder),
            (Cow::Owned(short), folder) => (short.into(), folder),
        },
    )
}

/// The widest of `names` at `font_size`, each with its extra width added
/// (the folder chevron, the tags' dots). Stops early once one reaches `cap`.
pub(super) fn widest<'a>(
    names: impl Iterator<Item = (&'a str, f32)>,
    cap: f32,
    font_size: f32,
    window: &Window,
) -> f32 {
    with_widths(font_size, window, |measure| {
        let mut widest = 0.0_f32;
        for (name, extra) in names {
            let width = name.chars().map(&mut *measure).sum::<f32>() + extra;
            widest = widest.max(width);
            if widest >= cap {
                break;
            }
        }
        widest
    })
}
