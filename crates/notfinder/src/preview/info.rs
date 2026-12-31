//! The inspector's Information section (spec 32 §6, spec 29): rows
//! gathered once per path in the background, only while the section is
//! visible, cached with a size + modification-time fingerprint. The tags
//! come with the item instead, and a button opens the tag picker for them.
//!
//! [`gather`] is shared with the Get Info card (decision 8: one model).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    canvas, div, prelude::*, px, Bounds, Context, Div, IntoElement, MouseButton, Pixels, Render,
    Task, Window,
};
use nf_core::info::{ColorModel, Fingerprint, ImageProps, ItemInfo, Signature, Value};
use nf_core::tags::Tag;
use nf_core::Entry;
use nf_i18n::tr;

use super::cache::Lru;
use super::info_rows::{path_value, row, table, tags_value, text_value, value_width};
use crate::actions::file_ops::{Command, FileCommand, TagPlace};
use crate::dialogs::tag_picker::{edit_tags_button, CellBounds};
use crate::theme::{ActiveTheme, Colors};

/// Everything about `path` except the owner name and folder totals:
/// `stat`, the image header (ImageIO) and the code signature (`codesign`).
/// Blocking.
pub fn gather(path: &Path) -> ItemInfo {
    let mut info = ItemInfo::basic(path);
    if info.wants_image_props() {
        info.image = nf_macos::image_props::image_header(path).map(|h| ImageProps {
            width: h.width,
            height: h.height,
            color: ColorModel::from_image_io(&h.color_model, h.has_alpha),
        });
    }
    if info.wants_signature() {
        info.signature = nf_macos::tools::codesign_details(path)
            .and_then(|(text, ok)| Signature::from_codesign(&text, ok, info.is_app()));
    }
    info
}

/// The group of the Tags row: its button shows while the pointer is in it.
const TAGS_ROW: &str = "information-tags";
/// Kept free for that button beside the tags.
const BUTTON_ROOM: f32 = 26.0;

/// The item the section describes.
#[derive(Clone, Debug, PartialEq)]
pub struct InfoSubject {
    path: PathBuf,
    fingerprint: Fingerprint,
    /// `None` while they are read. The information is kept by fingerprint,
    /// which a change of tags doesn't touch: the owner brings them.
    tags: Option<Vec<Tag>>,
}

impl InfoSubject {
    /// `entry` as its view lists it, with the tags to show.
    pub fn new(entry: &Entry, tags: Option<Vec<Tag>>) -> Self {
        InfoSubject {
            path: entry.path.clone(),
            fingerprint: Fingerprint::new(entry.size, entry.modified),
            tags,
        }
    }

    /// Whether `self` is about the same item in the same state as `other`,
    /// whatever its tags are.
    fn same_item(&self, other: &InfoSubject) -> bool {
        self.path == other.path && self.fingerprint == other.fingerprint
    }

    /// Tags can't be changed in the Trash.
    fn can_edit_tags(&self) -> bool {
        !nf_core::trash::is_in_trash(&self.path, &nf_core::places::home_dir())
    }
}

/// How many items' information is kept.
const CACHED: usize = 256;

pub struct InfoPanel {
    wanted: Option<InfoSubject>,
    info: Option<Arc<ItemInfo>>,
    cache: Lru<PathBuf, (Fingerprint, Arc<ItemInfo>)>,
    task: Option<Task<()>>,
    /// The width there is for the rows.
    width: f32,
    /// Where the tags are, for the picker.
    tags_bounds: CellBounds,
    /// The picker is open at the Tags row.
    editing_tags: bool,
}

impl InfoPanel {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        InfoPanel {
            wanted: None,
            info: None,
            cache: Lru::new(CACHED, usize::MAX),
            task: None,
            width: 0.0,
            tags_bounds: Default::default(),
            editing_tags: false,
        }
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    /// Show the information of an item, or stop following when `None`
    /// (section hidden).
    pub fn set_subject(&mut self, subject: Option<InfoSubject>, cx: &mut Context<Self>) {
        if self.wanted == subject {
            return;
        }
        let before = std::mem::replace(&mut self.wanted, subject);
        let Some(subject) = &self.wanted else {
            self.task = None;
            return;
        };
        if before.as_ref().is_some_and(|b| b.same_item(subject)) {
            cx.notify(); // Only the tags changed.
            return;
        }
        let changed = before.is_some_and(|b| b.path == subject.path);
        self.task = None;
        let (path, fingerprint) = (subject.path.clone(), subject.fingerprint);
        if let Some((cached_fp, info)) = self.cache.get(&path) {
            if *cached_fp == fingerprint {
                self.info = Some(info.clone());
                cx.notify();
                return;
            }
        }
        if !changed {
            self.info = None;
        } // Else the old information stays until the new one is there.
        let gather_path = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { gather(&gather_path) });
        self.task = Some(cx.spawn(async move |this, cx| {
            let info = Arc::new(task.await);
            this.update(cx, |this, cx| {
                this.cache
                    .insert(path.clone(), (fingerprint, info.clone()), 1);
                if this.wanted.as_ref().is_some_and(|s| s.path == path) {
                    this.info = Some(info);
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }

    /// Read everything again: the language changed, and the kinds are text.
    pub fn forget_all(&mut self) {
        self.cache = Lru::new(CACHED, usize::MAX);
        self.wanted = None;
    }

    /// Forget a cached entry (in-place edits by NotFinder).
    #[allow(dead_code)] // image tools call this after editing a file
    pub fn invalidate(&mut self, path: &Path) {
        self.cache.remove(&path.to_path_buf());
    }

    /// Where the tag picker for the item at `path` opens, if the section
    /// still shows that one.
    pub fn tags_bounds(&self, path: &Path) -> Option<CellBounds> {
        let shown = self.wanted.as_ref().is_some_and(|s| s.path == path);
        shown.then(|| self.tags_bounds.clone())
    }

    /// The tag picker opened at the Tags row, or closed.
    pub fn set_editing_tags(&mut self, editing: bool, cx: &mut Context<Self>) {
        self.editing_tags = editing;
        cx.notify();
    }

    /// The button: only for the item shown, also if more are selected.
    fn edit_tags(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(subject) = &self.wanted else { return };
        window.dispatch_action(
            Box::new(FileCommand {
                command: Command::EditTags(TagPlace::Information(cx.weak_entity())),
                targets: vec![subject.path.clone()],
                anchor: None,
            }),
            cx,
        );
    }

    /// The Tags row, with the button that opens the picker while the
    /// pointer is in it.
    fn render_tags(
        &self,
        label: &'static str,
        tags: Option<&[Tag]>,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let width = value_width(self.width);
        if !self.wanted.as_ref().is_some_and(|s| s.can_edit_tags()) {
            return row(label, tags_value(tags, width, theme, cx), theme);
        }
        let open = self.editing_tags;
        let button = edit_tags_button("edit-information-tags", theme)
            .top_0()
            .right_0()
            .when(!open, |d| {
                d.invisible().group_hover(TAGS_ROW, |s| s.visible())
            })
            .tooltip(crate::ui::tooltip(tr("Edit tags")))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.edit_tags(window, cx)));
        let cell = self.tags_bounds.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, window, _| {
                // The picker was laid out before this row was.
                if cell.replace(bounds) != bounds && open {
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        );
        let value = tags_value(tags, width - BUTTON_ROOM, theme, cx)
            .relative()
            .pr(px(BUTTON_ROOM))
            .child(measure.absolute().top_0().left_0().size_full())
            .child(button);
        row(label, value, theme).group(TAGS_ROW)
    }
}

impl Render for InfoPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let body = match &self.info {
            Some(info) => {
                let tags = self.wanted.as_ref().and_then(|s| s.tags.as_deref());
                let rows = info.inspector_rows(tags);
                table(rows.into_iter().map(|(label, value)| match value {
                    Value::Text(text) => row(label, text_value(text, &theme), &theme),
                    Value::Path(path) => row(label, path_value(path, &theme), &theme),
                    Value::Tags(tags) => self.render_tags(label, tags.as_deref(), &theme, cx),
                }))
                .into_any_element()
            }
            None => div()
                .text_size(px(12.))
                .text_color(theme.text_muted)
                .child(tr("Loading…"))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_muted)
                    .child(tr("INFORMATION")),
            )
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathers_a_signed_binary() {
        let info = gather(Path::new("/bin/ls"));
        assert!(info.exists);
        assert!(matches!(info.signature, Some(Signature::Authority(_))));
        assert_eq!(info.image, None);
    }

    #[test]
    fn a_change_of_tags_is_no_other_item() {
        let mut entry = Entry::synthetic("a.txt", false);
        let untagged = InfoSubject::new(&entry, Some(Vec::new()));
        let tagged = InfoSubject::new(&entry, Some(vec![Tag::new("Red", 6)]));
        // The section shows it, but doesn't gather the rest again.
        assert_ne!(tagged, untagged);
        assert!(tagged.same_item(&untagged));
        entry.size = Some(1);
        assert!(!InfoSubject::new(&entry, None).same_item(&untagged));
        assert!(!InfoSubject::new(&Entry::synthetic("b.txt", false), None).same_item(&untagged));
    }

    #[test]
    fn tags_are_only_shown_in_the_trash() {
        let at = |path: PathBuf| {
            let mut entry = Entry::synthetic("a.txt", false);
            entry.path = path;
            InfoSubject::new(&entry, None).can_edit_tags()
        };
        let home = nf_core::places::home_dir();
        assert!(at(home.join("Documents/a.txt")));
        assert!(!at(home.join(".Trash/a.txt")));
    }
}
