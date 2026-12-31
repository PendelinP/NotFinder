//! The inspector: the right-hand panel with the focused item's header,
//! preview and Information section (docs/specs/32-preview-and-inspector.md
//! §1–2, spec 10 "Right panel").
//!
//! The workspace creates one per window and tells it which listing is
//! active ([`Inspector::set_listing`]); from then on it follows that
//! listing's focused item and shows or hides itself through
//! `Workspace::set_right_panel`. Preview content lives in
//! `preview::pane`, the Information rows in `preview::info`.
//!
//! The item's tags stay up to date apart from the rest of the Information:
//! a listing reads them again whenever they change, and beside the other
//! views `preview::file_tags` does.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    div, img, prelude::*, px, App, Context, CursorStyle, DragMoveEvent, Entity, FontWeight,
    IntoElement, Render, SharedString, Subscription, WeakEntity, Window,
};
use nf_core::tags::{Tag, TagChange};
use nf_core::vfs::Vfs;
use nf_core::Entry;

use crate::disk_usage::{DiskUsageEvent, DiskUsageView};
use crate::duplicates::{DuplicatesEvent, DuplicatesView};
use crate::listing::{Listing, ListingEvent, TagEdit, ViewMode};
use crate::pane::TabLocation;
use crate::preview::file_tags::FileTags;
use crate::preview::info::{InfoPanel, InfoSubject};
use crate::preview::pane::{PreviewPane, PreviewSubject};
use crate::theme::ActiveTheme;
use crate::workspace::session::{clamp_inspector_width, DEFAULT_INSPECTOR_WIDTH};
use crate::workspace::Workspace;

const PADDING: f32 = 16.0;
const GRIP: f32 = 6.0;

/// The focused item and where it lives.
#[derive(Clone)]
struct Subject {
    entry: Entry,
    remote: Option<Arc<dyn Vfs>>,
}

/// Payload of the grip drag.
struct GripDrag;

struct EmptyDragView;

impl Render for EmptyDragView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub struct Inspector {
    workspace: WeakEntity<Workspace>,
    listing: Option<Entity<Listing>>,
    _listing_events: Option<Subscription>,
    /// The disk usage view, when the active tab shows one (spec 40 F28).
    disk_usage: Option<Entity<DiskUsageView>>,
    _disk_usage_events: Option<Subscription>,
    /// The duplicates view, when the active tab shows one (spec 40 F29).
    duplicates: Option<Entity<DuplicatesView>>,
    _duplicates_events: Option<Subscription>,
    _globals: [Subscription; 4],
    subject: Option<Subject>,
    /// Whether the inspector is currently the workspace's right panel.
    shown: bool,
    /// Which parts are visible.
    show_preview: bool,
    show_info: bool,
    /// Syntax highlighting data was loaded.
    warmed_up: bool,
    preview: Entity<PreviewPane>,
    info: Entity<InfoPanel>,
    /// The tags beside a view that doesn't know them.
    file_tags: Entity<FileTags>,
    _file_tags_read: Subscription,
    /// The tags being edited in the picker.
    tag_edit: Option<TagEdit>,
}

/// Which parts of the inspector show (`(preview, information)`), or
/// `None` if it is hidden (spec 32 §1): Preview must be on and an item
/// focused, Information only adds to it; Column view shows the preview as
/// its last column, Gallery shows its own (only Information can show
/// there); remote items have no Information.
pub fn visible_parts(
    prefs: &crate::prefs::InspectorPrefs,
    has_focus: bool,
    view_mode: ViewMode,
    local: bool,
) -> Option<(bool, bool)> {
    if !(prefs.preview && has_focus) {
        return None;
    }
    match view_mode {
        ViewMode::Columns => None,
        ViewMode::Gallery => prefs.information.then_some((false, local)),
        _ => Some((true, prefs.information && local)),
    }
}

impl Inspector {
    pub fn new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let prefs = cx.observe_global::<crate::prefs::PrefsGlobal>(|this, cx| this.refresh(cx));
        // The code-highlighting palette follows the theme.
        let theme = cx.observe_global::<crate::theme::ThemeGlobal>(|this, cx| this.refresh(cx));
        let language = cx.observe_global::<crate::language::LanguageGlobal>(|this, cx| {
            this.preview.update(cx, |p, cx| p.set_subject(None, cx));
            this.info.update(cx, |i, _| i.forget_all());
            this.refresh(cx);
        });
        let tag_colors = cx.observe_global::<crate::tags::ColorsKnown>(|this, cx| {
            this.read_tags_again(cx);
        });
        let file_tags = cx.new(|_| FileTags::default());
        Inspector {
            workspace,
            listing: None,
            _listing_events: None,
            disk_usage: None,
            _disk_usage_events: None,
            duplicates: None,
            _duplicates_events: None,
            _globals: [prefs, theme, language, tag_colors],
            subject: None,
            shown: false,
            show_preview: false,
            show_info: false,
            warmed_up: false,
            preview: cx.new(PreviewPane::new),
            info: cx.new(InfoPanel::new),
            _file_tags_read: cx.observe(&file_tags, |this, _, cx| this.refresh(cx)),
            file_tags,
            tag_edit: None,
        }
    }

    /// The width, kept by the workspace with the window session.
    fn width(&self, cx: &App) -> f32 {
        self.workspace
            .upgrade()
            .map(|ws| ws.read(cx).inspector_width())
            .unwrap_or(DEFAULT_INSPECTOR_WIDTH)
    }

    fn set_width(&mut self, width: f32, cx: &mut Context<Self>) {
        if let Some(ws) = self.workspace.upgrade() {
            ws.update(cx, |ws, cx| ws.set_inspector_width(width, cx));
        }
        cx.notify();
    }

    /// Follow another listing (the active pane's active tab changed).
    pub fn set_listing(&mut self, listing: Option<Entity<Listing>>, cx: &mut Context<Self>) {
        if self.listing == listing {
            self.refresh(cx);
            return;
        }
        self._listing_events = listing.as_ref().map(|listing| {
            cx.subscribe(listing, |this, _, event: &ListingEvent, cx| {
                if matches!(event, ListingEvent::Changed) {
                    this.refresh(cx);
                }
            })
        });
        self.listing = listing;
        self.refresh(cx);
    }

    /// Follow the selection of a disk usage view instead of a listing.
    pub fn set_disk_usage(&mut self, view: Option<Entity<DiskUsageView>>, cx: &mut Context<Self>) {
        if self.disk_usage == view {
            return;
        }
        self._disk_usage_events = view.as_ref().map(|view| {
            cx.subscribe(view, |this, _, event: &DiskUsageEvent, cx| {
                if matches!(event, DiskUsageEvent::SelectionChanged) {
                    this.refresh(cx);
                }
            })
        });
        self.disk_usage = view;
        self.refresh(cx);
    }

    /// Follow the focused copy of a duplicates view instead of a listing.
    pub fn set_duplicates(&mut self, view: Option<Entity<DuplicatesView>>, cx: &mut Context<Self>) {
        if self.duplicates == view {
            return;
        }
        self._duplicates_events = view.as_ref().map(|view| {
            cx.subscribe(view, |this, _, event: &DuplicatesEvent, cx| {
                if matches!(event, DuplicatesEvent::SelectionChanged) {
                    this.refresh(cx);
                }
            })
        });
        self.duplicates = view;
        self.refresh(cx);
    }

    /// Recompute the subject and what is visible.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let prefs = crate::prefs::prefs(cx).inspector.clone();
        let (subject, view_mode) = match &self.listing {
            Some(listing) => {
                let listing = listing.read(cx);
                crate::preview::quicklook::follow(listing);
                let remote = match listing.location() {
                    TabLocation::Remote(remote) => Some(remote.vfs.clone()),
                    _ => None,
                };
                let subject = listing.focused_entry().map(|entry| Subject {
                    entry: entry.clone(),
                    remote,
                });
                (subject, listing.view_mode())
            }
            None => {
                let entry = match (&self.disk_usage, &self.duplicates) {
                    (Some(view), _) => view.read(cx).selected_entry(),
                    (None, Some(view)) => view.read(cx).selected_entry(),
                    (None, None) => None,
                };
                let subject = entry.map(|entry| Subject {
                    entry,
                    remote: None,
                });
                (subject, ViewMode::List)
            }
        };
        let local = subject.as_ref().is_some_and(|s| s.remote.is_none());
        let parts = visible_parts(&prefs, subject.is_some(), view_mode, local);
        let show = parts.is_some();
        (self.show_preview, self.show_info) = parts.unwrap_or_default();

        self.subject = subject;
        // Unchanged requests are ignored by the pane; settings that change
        // the content (PDF page controls, theme) make a new one.
        let preview_subject = self
            .subject
            .as_ref()
            .filter(|_| self.show_preview)
            .map(|s| PreviewSubject {
                entry: s.entry.clone(),
                remote: s.remote.clone(),
            });
        if preview_subject.is_some() && !self.warmed_up {
            self.warmed_up = true;
            crate::preview::warm_up(cx);
        }
        self.preview
            .update(cx, |p, cx| p.set_subject(preview_subject, cx));
        if !self.show_preview {
            self.preview.read(cx).hide_player();
        }
        let shown = self.subject.as_ref().filter(|_| self.show_info);
        let unknown_tags = shown
            .filter(|_| self.listing.is_none())
            .map(|s| s.entry.path.as_path());
        self.file_tags
            .update(cx, |tags, cx| tags.follow(unknown_tags, cx));
        let info_subject = shown.map(|s| InfoSubject::new(&s.entry, self.tags_of(&s.entry, cx)));
        self.info
            .update(cx, |i, cx| i.set_subject(info_subject, cx));
        self.set_shown(show, cx);
        cx.notify();
    }

    /// The tags of `entry` with the ticks of an open picker; `None` while
    /// they are read.
    fn tags_of(&self, entry: &Entry, cx: &App) -> Option<Vec<Tag>> {
        let tags = match &self.listing {
            Some(_) => &entry.tags,
            None => self.file_tags.read(cx).tags()?,
        };
        let edited = self.tag_edit.as_ref();
        edited
            .and_then(|edit| edit.applied(&entry.path, tags))
            .or_else(|| Some(tags.to_vec()))
    }

    /// The tag picker opens for `paths`, wherever it is.
    pub fn start_tag_edit(&mut self, paths: &[PathBuf]) {
        self.tag_edit = Some(TagEdit::new(paths));
    }

    /// Show the item as it will be after `change`.
    pub fn preview_tags(&mut self, change: Option<TagChange>, cx: &mut Context<Self>) {
        if let Some(edit) = self.tag_edit.as_mut() {
            edit.change = change;
            self.refresh(cx);
        }
    }

    /// The picker closed. A listing has the new tags already.
    pub fn end_tag_edit(&mut self, change: Option<&TagChange>, cx: &mut Context<Self>) {
        if let Some(mut edit) = self.tag_edit.take() {
            edit.change = change.cloned();
            self.file_tags.update(cx, |tags, cx| tags.apply(&edit, cx));
            self.refresh(cx);
        }
    }

    /// NotFinder changed files, or knows more tags' colours.
    pub fn read_tags_again(&self, cx: &App) {
        self.file_tags.read(cx).read_again();
    }

    /// Become (or stop being) the workspace's right panel.
    fn set_shown(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.shown == show {
            return;
        }
        self.shown = show;
        if !show {
            self.preview.read(cx).hide_player();
        }
        let panel = show.then(|| cx.entity().into());
        let workspace = self.workspace.clone();
        // The workspace may be the one updating us right now.
        cx.defer(move |cx| {
            workspace
                .update(cx, |ws, cx| ws.set_right_panel(panel, cx))
                .ok();
        });
    }

    /// ⌥↑ / ⌥↓.
    pub fn scroll_preview(&mut self, delta: f32, cx: &mut Context<Self>) {
        if self.shown && self.show_preview {
            self.preview.update(cx, |p, cx| p.scroll_by(delta, cx));
        }
    }

    /// ⌘= / ⌘− / ⌘0 (PDFs). `false` when no PDF is shown.
    pub fn zoom_preview(&mut self, steps: isize, cx: &mut Context<Self>) -> bool {
        self.shown && self.show_preview && self.preview.update(cx, |p, cx| p.zoom(steps, cx))
    }

    fn render_header(&self, subject: &Subject, cx: &mut App) -> impl IntoElement {
        header(&subject.entry, subject.remote.is_none(), cx)
    }

    fn render_grip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = cx.theme().accent;
        let dragging = cx.has_active_drag();
        div()
            .id("inspector-grip")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-GRIP / 2.0 - 1.0))
            .w(px(GRIP))
            .cursor(CursorStyle::ResizeLeftRight)
            .when(dragging, |d| d.bg(accent.opacity(0.6)))
            .hover(move |s| s.bg(accent.opacity(0.35)))
            .on_drag(GripDrag, |_, _, _, cx| cx.new(|_| EmptyDragView))
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                if event.click_count() >= 2 {
                    this.set_width(DEFAULT_INSPECTOR_WIDTH, cx);
                }
            }))
    }
}

/// The header of the inspector and of Column view's preview column: a
/// 36 px icon, the name, and "kind · size · date".
pub fn header(entry: &Entry, local: bool, cx: &mut App) -> impl IntoElement {
    let theme = cx.theme().clone();
    let icon = crate::icons::entry_icon_at(entry, local, 36, cx);
    let name: SharedString = if entry.path == std::path::Path::new("/") {
        crate::sidebar::boot_volume_name(cx).into()
    } else {
        nf_core::entry::display_name(&entry.path).into()
    };
    let mut details = vec![entry.kind.to_string()];
    if !entry.is_dir {
        if let Some(size) = entry.size {
            details.push(nf_core::format::format_size(size));
        }
    }
    if let Some(modified) = entry.modified {
        details.push(nf_core::format::format_date(modified));
    }
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .flex_none()
                .size(px(36.))
                .children(icon.map(|i| img(i).size(px(36.)))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(name),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(theme.text_muted)
                        .child(SharedString::from(details.join(" · "))),
                ),
        )
}

impl Render for Inspector {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(subject) = self.subject.clone() else {
            return div().into_any_element();
        };
        let overlay_open = self
            .workspace
            .upgrade()
            .is_some_and(|ws| ws.read(cx).has_overlay());
        let width = self.width(cx);
        let content_width = width - 2.0 * PADDING;
        self.preview
            .update(cx, |p, cx| p.set_layout(content_width, !overlay_open, cx));
        self.info.update(cx, |i, _| i.set_width(content_width));
        let header = self.render_header(&subject, cx);
        let grip = self.render_grip(cx);
        let preview = self.show_preview.then(|| {
            div()
                .flex_1()
                .min_h(px(160.))
                .w_full()
                .child(self.preview.clone())
        });
        let info = self.show_info.then(|| {
            div()
                .when(!self.show_preview, |d| d.flex_1().min_h_0())
                .flex_none()
                .w_full()
                .child(self.info.clone())
        });
        div()
            .id("inspector")
            .relative()
            .flex_none()
            .w(px(width))
            .h_full()
            .p(px(PADDING))
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(13.))
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<GripDrag>, _, cx| {
                let right = event.bounds.right();
                let width = clamp_inspector_width(f32::from(right - event.event.position.x));
                if (width - this.width(cx)).abs() >= 0.5 {
                    this.set_width(width, cx);
                }
            }))
            .child(header)
            .children(preview)
            .children(info)
            .child(grip)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_rules() {
        use crate::prefs::InspectorPrefs;
        let prefs = |preview, information| InspectorPrefs {
            preview,
            information,
            ..InspectorPrefs::default()
        };
        let both = prefs(true, true);
        assert_eq!(
            visible_parts(&both, true, ViewMode::List, true),
            Some((true, true))
        );
        assert_eq!(visible_parts(&both, false, ViewMode::List, true), None);
        assert_eq!(
            visible_parts(&prefs(true, false), true, ViewMode::List, true),
            Some((true, false))
        );
        // Without Preview there is no inspector, whatever Information says.
        for view in [
            ViewMode::List,
            ViewMode::Icons,
            ViewMode::Columns,
            ViewMode::Gallery,
        ] {
            for information in [false, true] {
                assert_eq!(
                    visible_parts(&prefs(false, information), true, view, true),
                    None
                );
            }
        }
        // Column view: the preview is the last column, no inspector.
        assert_eq!(visible_parts(&both, true, ViewMode::Columns, true), None);
        // Gallery: only Information.
        assert_eq!(
            visible_parts(&both, true, ViewMode::Gallery, true),
            Some((false, true))
        );
        assert_eq!(
            visible_parts(&prefs(true, false), true, ViewMode::Gallery, true),
            None
        );
        // Remote: no Information.
        assert_eq!(
            visible_parts(&both, true, ViewMode::List, false),
            Some((true, false))
        );
    }
}
