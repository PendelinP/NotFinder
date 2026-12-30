//! The Find Files tab's view (spec 40 F32): the form's fields and state,
//! starting and stopping the search, and the results listing below it,
//! refreshed while the search runs.

use std::sync::Arc;
use std::time::Duration;

use chrono::{Local, NaiveDate};
use gpui::{
    prelude::*, App, Context, Entity, FocusHandle, Focusable, SharedString, Subscription, Task,
    Window,
};
use nf_core::format::format_day;
use nf_i18n::tr;
use nf_search::find::{DateField, FindJob};

use super::form::{Form, ItemKind, SizeUnit};
use super::state::FindHandle;
use crate::dialogs::date_picker::DatePicker;
use crate::dialogs::folder_picker::{self, FolderPicker, Pick};
use crate::listing::Listing;
use crate::ui::text_input::{TextInput, TextInputEvent};
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

/// How often the results listing re-reads the hits while searching.
const POLL: Duration = Duration::from_millis(400);

/// The form's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Location,
    DateSize,
    /// Dimensions, duration and pages (the metadata columns, spec 40 F30).
    Media,
}

/// Which of the two date fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateEnd {
    From,
    To,
}

/// The form's text fields.
pub struct Fields {
    pub name: Entity<TextInput>,
    pub text: Entity<TextInput>,
    pub folder: Entity<TextInput>,
    pub levels: Entity<TextInput>,
    pub exclude: Entity<TextInput>,
    pub date_from: Entity<TextInput>,
    pub date_to: Entity<TextInput>,
    pub size_min: Entity<TextInput>,
    pub size_max: Entity<TextInput>,
    pub width_min: Entity<TextInput>,
    pub height_min: Entity<TextInput>,
    pub width_max: Entity<TextInput>,
    pub height_max: Entity<TextInput>,
    pub duration_min: Entity<TextInput>,
    pub duration_max: Entity<TextInput>,
    pub pages_min: Entity<TextInput>,
    pub pages_max: Entity<TextInput>,
}

pub struct FindView {
    pub(super) handle: FindHandle,
    pub(super) listing: Entity<Listing>,
    pub(super) fields: Fields,
    pub(super) kind: ItemKind,
    pub(super) subfolders: bool,
    pub(super) date_field: Option<DateField>,
    pub(super) size_unit: SizeUnit,
    pub(super) read_cloud: bool,
    pub(super) page: Page,
    pub(super) error: Option<String>,
    poll: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl FindView {
    pub fn new(handle: FindHandle, listing: Entity<Listing>, cx: &mut Context<Self>) -> Self {
        let form = handle
            .form()
            .unwrap_or_else(|| Form::in_folder(nf_core::places::home_dir().display().to_string()));
        let mut subscriptions = Vec::new();
        let mut input = |text: &str, placeholder: fn() -> SharedString, cx: &mut Context<Self>| {
            let input = cx.new(|cx| {
                TextInput::new(cx)
                    .with_text(text)
                    .with_translated_placeholder(placeholder)
            });
            subscriptions.push(cx.subscribe(&input, |this, _, event: &TextInputEvent, cx| {
                match event {
                    TextInputEvent::Submit => this.start(cx),
                    TextInputEvent::Changed => this.changed(cx),
                    TextInputEvent::Cancel => {}
                }
            }));
            input
        };
        let fields = Fields {
            name: input(
                &form.name,
                || tr("*.pdf; report*  or  kind:image size:>1mb  (empty: every name)").into(),
                cx,
            ),
            text: input(&form.text, || tr("text inside the files").into(), cx),
            folder: input(&form.folder, || tr("/path or ~/path").into(), cx),
            levels: input(&form.levels, || "0".into(), cx),
            exclude: input(&form.exclude, || tr("node_modules; *.tmp").into(), cx),
            date_from: input(
                &form.date_from,
                || {
                    let example = NaiveDate::from_ymd_opt(2026, 1, 31);
                    example.map(format_day).unwrap_or_default().into()
                },
                cx,
            ),
            date_to: input(&form.date_to, || "31.12.2026".into(), cx),
            size_min: input(&form.size_min, || "min".into(), cx),
            size_max: input(&form.size_max, || "max".into(), cx),
            width_min: input(&form.width_min, || tr("width").into(), cx),
            height_min: input(&form.height_min, || tr("height").into(), cx),
            width_max: input(&form.width_max, || tr("width").into(), cx),
            height_max: input(&form.height_max, || tr("height").into(), cx),
            duration_min: input(&form.duration_min, || "0:30".into(), cx),
            duration_max: input(&form.duration_max, || "10m".into(), cx),
            pages_min: input(&form.pages_min, || "min".into(), cx),
            pages_max: input(&form.pages_max, || "max".into(), cx),
        };
        // The status counts what the list shows, read in the background.
        subscriptions.push(cx.observe(&listing, |_, _, cx| cx.notify()));
        let mut view = FindView {
            handle,
            listing,
            fields,
            kind: form.kind,
            subfolders: form.subfolders,
            date_field: form.date_field,
            size_unit: form.size_unit,
            read_cloud: form.read_cloud,
            page: Page::default(),
            error: None,
            poll: None,
            _subscriptions: subscriptions,
        };
        if view.handle.take_start() {
            view.start(cx);
        } else if view.job().is_some_and(|job| !job.is_done()) {
            // Back to a tab whose search still runs: follow it again.
            view.follow(cx);
        }
        view
    }

    /// The form changed: the tab knows it, to bring it back and to save it.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.handle.set_form(self.form(cx));
        cx.notify();
    }

    pub(super) fn job(&self) -> Option<Arc<FindJob>> {
        self.handle.job()
    }

    pub(super) fn is_running(&self) -> bool {
        self.job().is_some_and(|job| !job.is_done())
    }

    /// The form as the fields hold it.
    pub(super) fn form(&self, cx: &App) -> Form {
        let text = |input: &Entity<TextInput>| input.read(cx).text().to_string();
        let f = &self.fields;
        Form {
            name: text(&f.name),
            kind: self.kind,
            text: text(&f.text),
            folder: text(&f.folder),
            subfolders: self.subfolders,
            levels: text(&f.levels),
            exclude: text(&f.exclude),
            date_field: self.date_field,
            date_from: text(&f.date_from),
            date_to: text(&f.date_to),
            size_min: text(&f.size_min),
            size_max: text(&f.size_max),
            size_unit: self.size_unit,
            read_cloud: self.read_cloud,
            width_min: text(&f.width_min),
            height_min: text(&f.height_min),
            width_max: text(&f.width_max),
            height_max: text(&f.height_max),
            duration_min: text(&f.duration_min),
            duration_max: text(&f.duration_max),
            pages_min: text(&f.pages_min),
            pages_max: text(&f.pages_max),
        }
    }

    /// Search with the form as it is (a running search is replaced).
    pub fn start(&mut self, cx: &mut Context<Self>) {
        let form = self.form(cx);
        self.handle.set_searched(form.clone());
        self.handle.set_form(form.clone());
        let mut spec = match form.to_spec(&nf_core::places::home_dir(), &Local) {
            Ok(spec) => spec,
            Err(message) => {
                self.error = Some(message);
                cx.notify();
                return;
            }
        };
        // Hidden items as the listings show them.
        spec.include_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
        self.error = None;
        let job = Arc::new(FindJob::default());
        self.handle.set_job(job.clone());
        // The walk blocks for as long as it takes: its own thread, so the
        // executor's threads stay free. Metadata comes from the reader of
        // the List view's metadata columns, which never downloads a
        // cloud-only file.
        std::thread::spawn(move || {
            nf_search::find::run(&spec, &job, &crate::listing::media::read_meta_of)
        });
        self.listing.update(cx, |l, cx| l.reload(cx));
        self.follow(cx);
        cx.notify();
    }

    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = self.job() {
            job.stop();
        }
        cx.notify();
    }

    /// Re-read the hits into the listing while the search runs, and once
    /// more when it ends.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.job() else {
            return;
        };
        self.poll = Some(cx.spawn(async move |this, cx| {
            let mut shown = usize::MAX;
            loop {
                cx.background_executor().timer(POLL).await;
                let done = job.is_done();
                let count = job.hit_count();
                let changed = count != shown;
                shown = count;
                let alive = this
                    .update(cx, |this, cx| {
                        if changed || done {
                            this.listing.update(cx, |l, cx| l.reload(cx));
                        }
                        cx.notify();
                    })
                    .is_ok();
                if done || !alive {
                    break;
                }
            }
        }));
    }

    /// Pick the folder to search in with NotFinder's folder picker,
    /// opened at the folder typed so far (home if there is none).
    pub(super) fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = nf_core::places::home_dir();
        let typed = self.fields.folder.read(cx).text().to_string();
        let start = super::form::folder_path(&typed, &home).unwrap_or(home);
        let folder = self.fields.folder.clone();
        let picker = cx.new(|cx| {
            FolderPicker::new(
                tr("Search in"),
                Pick::Folder,
                start,
                move |path, _, cx| {
                    folder.update(cx, |input, cx| {
                        input.set_text(path.display().to_string(), cx)
                    });
                },
                cx,
            )
        });
        folder_picker::show(picker, window, cx);
    }

    /// Pick a day for a date field in the calendar popover at `at`.
    pub(super) fn pick_date(
        &mut self,
        end: DateEnd,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = match end {
            DateEnd::From => self.fields.date_from.clone(),
            DateEnd::To => self.fields.date_to.clone(),
        };
        let typed = super::form::parse_day(input.read(cx).text()).ok().flatten();
        let picker = cx.new(|cx| {
            DatePicker::new(
                typed,
                move |day, _, cx| {
                    let text = day.map(format_day);
                    input.update(cx, |input, cx| input.set_text(text.unwrap_or_default(), cx));
                },
                cx,
            )
        });
        if let Some(workspace) = window.root::<Workspace>().flatten() {
            workspace.update(cx, |ws, cx| {
                ws.show_overlay(picker, Placement::At(at), window, cx)
            });
        }
    }

    pub(super) fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    /// Show only files, only folders or both. As with a new filter query,
    /// nothing stays selected: the reload would otherwise select the
    /// neighbour of a hidden item, and the next command act on it.
    pub(super) fn set_kind(&mut self, kind: ItemKind, cx: &mut Context<Self>) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        self.changed(cx);
        self.listing.update(cx, |l, cx| {
            l.clear_selection_for_ops(cx);
            l.reload(cx)
        });
    }

    pub(super) fn toggle_subfolders(&mut self, cx: &mut Context<Self>) {
        self.subfolders = !self.subfolders;
        self.changed(cx);
    }

    pub(super) fn toggle_read_cloud(&mut self, cx: &mut Context<Self>) {
        self.read_cloud = !self.read_cloud;
        self.changed(cx);
    }

    pub(super) fn set_date_field(&mut self, field: Option<DateField>, cx: &mut Context<Self>) {
        self.date_field = field;
        self.changed(cx);
    }

    pub(super) fn set_size_unit(&mut self, unit: SizeUnit, cx: &mut Context<Self>) {
        self.size_unit = unit;
        self.changed(cx);
    }
}

impl Focusable for FindView {
    /// Typing goes into the file name field first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.fields.name.focus_handle(cx)
    }
}

impl Render for FindView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::panel::render(self, window, cx)
    }
}
