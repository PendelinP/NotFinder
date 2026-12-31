//! The Find Files form above the results (spec 40 F32): the Location,
//! Date & Size and Media pages, Search / Stop, what the search has found
//! so far, and what is wrong with the form.

use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, Entity, IntoElement, SharedString, Window,
};
use nf_core::format::format_count;
use nf_i18n::{tf, tr, tr_in};
use nf_search::find::DateField;

use super::form::{ItemKind, SizeUnit};
use super::view::{DateEnd, FindView, Page};
use crate::settings::widgets::{accent_button, button, switch};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::text_input::TextInput;

/// Width of the labels on the left.
const LABEL_W: f32 = 112.0;

pub(super) fn render(
    view: &FindView,
    _window: &mut Window,
    cx: &mut Context<FindView>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let page = match view.page {
        Page::Location => location_page(view, &theme, cx),
        Page::DateSize => date_size_page(view, &theme, cx),
        Page::Media => media_page(view, &theme),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .text_size(px(12.))
                .border_b_1()
                .border_color(theme.border_strong)
                .child(top_row(view, &theme, cx))
                .child(page)
                .when_some(view.error.clone(), |d, error| {
                    d.child(div().text_color(theme.error).child(error))
                }),
        )
        .child(div().flex_1().min_h_0().child(view.listing.clone()))
}

/// The page switch, the status and Search / Stop. A page with criteria
/// set carries a dot, as they count while another page shows.
fn top_row(view: &FindView, theme: &Colors, cx: &mut Context<FindView>) -> Div {
    let form = view.form(cx);
    let marked = |page: Page| match page {
        Page::Location => false,
        Page::DateSize => form.has_date_or_size(),
        Page::Media => form.has_media(),
    };
    let tab = |page: Page, label: &'static str, cx: &mut Context<FindView>| {
        let current = view.page == page;
        let dot = if current {
            theme.accent
        } else {
            theme.text_muted
        };
        segment(label, current, theme)
            .when(marked(page), |d| {
                d.gap(px(5.))
                    .child(div().size(px(5.)).rounded_full().bg(dot))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.set_page(page, cx)))
    };
    let action = if view.is_running() {
        button("find-stop", tr("Stop"), theme).on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
    } else {
        accent_button("find-search", tr_in("button", "Search"), theme)
            .on_click(cx.listener(|this, _, _, cx| this.start(cx)))
    };
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(tab(Page::Location, tr("Location"), cx))
        .child(tab(Page::DateSize, tr("Date & Size"), cx))
        .child(tab(Page::Media, tr("Media"), cx))
        .child(div().flex_1())
        .child(
            div()
                .text_color(theme.text_muted)
                .mr(px(8.))
                .child(status(view)),
        )
        .child(action)
}

/// "Searching… 12 found · 3,456 looked at", then "12 found"; both with
/// " · 5 cloud-only files not searched" when the text skipped some.
fn status(view: &FindView) -> SharedString {
    let Some(job) = view.job() else {
        return SharedString::default();
    };
    // With Look for set, what the list shows.
    let count = match view.kind {
        ItemKind::Any => job.hit_count(),
        _ => view.handle.shown(),
    };
    let found = format_count(count, tr("item found"), tr("items found"));
    let skipped = job.cloud_skipped();
    let cloud = if skipped > 0 {
        let files = format_count(
            skipped,
            tr("cloud-only file not searched"),
            tr("cloud-only files not searched"),
        );
        format!(" · {files}")
    } else {
        String::new()
    };
    if !job.is_done() {
        let looked = format_count(job.scanned(), tr("item looked at"), tr("items looked at"));
        return tf!("Searching… {found} · {looked}{cloud}").into();
    }
    if job.is_stopped() {
        return tf!("Stopped · {found}{cloud}").into();
    }
    format!("{found}{cloud}").into()
}

fn location_page(view: &FindView, theme: &Colors, cx: &mut Context<FindView>) -> AnyElement {
    let f = &view.fields;
    let subfolders = switch("find-subfolders", view.subfolders, theme)
        .on_click(cx.listener(|this, _, _, cx| this.toggle_subfolders(cx)));
    let choose = button("find-choose", tr("Choose…"), theme)
        .on_click(cx.listener(|this, _, window, cx| this.choose_folder(window, cx)));
    let read_cloud = switch("find-read-cloud", view.read_cloud, theme)
        .on_click(cx.listener(|this, _, _, cx| this.toggle_read_cloud(cx)));
    let name_color = match view.form(cx).has_operator() {
        true => theme.accent,
        false => theme.text_muted,
    };
    let kind = |kind: ItemKind, label: &'static str, cx: &mut Context<FindView>| {
        segment(label, view.kind == kind, theme)
            .on_click(cx.listener(move |this, _, _, cx| this.set_kind(kind, cx)))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            // Like the filter's label: accent once an operator is understood.
            labelled(tr("File name"), name_color).child(field(&f.name, None, theme)),
        )
        .child(
            line(tr("Look for"), theme)
                .child(kind(ItemKind::Any, tr("Files and folders"), cx))
                .child(kind(ItemKind::Files, tr("Files"), cx))
                .child(kind(ItemKind::Folders, tr("Folders"), cx)),
        )
        .child(line(tr("Contained text"), theme).child(field(&f.text, None, theme)))
        .child(
            line("", theme)
                .child(read_cloud)
                .child(tr("Download cloud-only files to search their text")),
        )
        .child(
            line(tr("Search in"), theme)
                .child(field(&f.folder, None, theme))
                .child(choose),
        )
        .child(
            line("", theme)
                .child(subfolders)
                .child(tr("Search subfolders down to level"))
                .when(view.subfolders, |d| {
                    d.child(field(&f.levels, Some(48.), theme)).child(
                        div()
                            .text_color(theme.text_muted)
                            .child(tr("0 = all levels")),
                    )
                }),
        )
        .child(line(tr("Exclude"), theme).child(field(&f.exclude, None, theme)))
        .into_any_element()
}

fn date_size_page(view: &FindView, theme: &Colors, cx: &mut Context<FindView>) -> AnyElement {
    let f = &view.fields;
    let date = |field: Option<DateField>, label: &'static str, cx: &mut Context<FindView>| {
        segment(label, view.date_field == field, theme)
            .on_click(cx.listener(move |this, _, _, cx| this.set_date_field(field, cx)))
    };
    let unit = |unit: SizeUnit, cx: &mut Context<FindView>| {
        segment(unit.label(), view.size_unit == unit, theme)
            .on_click(cx.listener(move |this, _, _, cx| this.set_size_unit(unit, cx)))
    };
    let dated = view.date_field.is_some();
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            line(tr("Date"), theme)
                .child(date(None, tr("Any"), cx))
                .child(date(Some(DateField::Modified), tr("Modified"), cx))
                .child(date(Some(DateField::Created), tr("Created"), cx))
                .child(date(Some(DateField::Opened), tr("Last Opened"), cx))
                .child(date(Some(DateField::Taken), tr("Taken"), cx)),
        )
        .when(dated, |d| {
            d.child(
                line("", theme)
                    .child(tr("between"))
                    .child(date_field(DateEnd::From, &f.date_from, theme, cx))
                    .child(tr("and"))
                    .child(date_field(DateEnd::To, &f.date_to, theme, cx))
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child(tr("either may stay empty")),
                    ),
            )
        })
        .child(
            line(tr("Size"), theme)
                .child(tr("from"))
                .child(field(&f.size_min, Some(80.), theme))
                .child(tr("to"))
                .child(field(&f.size_max, Some(80.), theme))
                .child(unit(SizeUnit::Bytes, cx))
                .child(unit(SizeUnit::Kb, cx))
                .child(unit(SizeUnit::Mb, cx))
                .child(unit(SizeUnit::Gb, cx)),
        )
        .into_any_element()
}

/// Dimensions, duration and pages: the values of the List view's metadata
/// columns (spec 40 F30).
fn media_page(view: &FindView, theme: &Colors) -> AnyElement {
    let f = &view.fields;
    let small = |input| field(input, Some(64.), theme);
    let hint = |text: &'static str| div().text_color(theme.text_muted).child(text);
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            line(tr("Dimensions"), theme)
                .child(tr("from"))
                .child(small(&f.width_min))
                .child("×")
                .child(small(&f.height_min))
                .child(tr("to"))
                .child(small(&f.width_max))
                .child("×")
                .child(small(&f.height_max))
                .child(tr("pixels")),
        )
        .child(
            line(tr("Duration"), theme)
                .child(tr("from"))
                .child(field(&f.duration_min, Some(80.), theme))
                .child(tr("to"))
                .child(field(&f.duration_max, Some(80.), theme))
                .child(hint(tr("3:25, 90s, 10m or 1.5h"))),
        )
        .child(
            line(tr("Pages"), theme)
                .child(tr("from"))
                .child(small(&f.pages_min))
                .child(tr("to"))
                .child(small(&f.pages_max)),
        )
        .child(line("", theme).child(hint(tr(
            "Any field may stay empty. Only images and videos have dimensions, \
             audio and video a duration, PDFs and documents pages.",
        ))))
        .into_any_element()
}

/// A row with its label on the left.
fn line(label: &'static str, theme: &Colors) -> Div {
    labelled(label, theme.text_muted)
}

fn labelled(label: &'static str, color: gpui::Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(26.))
        .child(
            div()
                .flex_none()
                .w(px(LABEL_W))
                .text_color(color)
                .child(label),
        )
}

/// A date field with a calendar button that opens the date picker.
fn date_field(
    end: DateEnd,
    input: &Entity<TextInput>,
    theme: &Colors,
    cx: &mut Context<FindView>,
) -> Div {
    let hover = theme.hover;
    let id = match end {
        DateEnd::From => "find-date-from",
        DateEnd::To => "find-date-to",
    };
    let calendar = div()
        .id(id)
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(glyph(Glyph::Calendar, 14., theme.text_muted))
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                this.pick_date(end, event.position(), window, cx)
            }),
        );
    field(input, Some(130.), theme)
        .pr(px(3.))
        .gap(px(4.))
        .child(calendar)
}

/// A framed text field, `width` px wide or filling the row.
fn field(input: &Entity<TextInput>, width: Option<f32>, theme: &Colors) -> Div {
    let frame = div()
        .h(px(26.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(theme.background)
        .border_1()
        .border_color(theme.border_strong)
        .child(input.clone());
    match width {
        Some(w) => frame.flex_none().w(px(w)),
        None => frame.flex_1().min_w_0(),
    }
}

/// One choice of a row of choices (the page switch, the date, the unit).
fn segment(label: &'static str, current: bool, theme: &Colors) -> gpui::Stateful<Div> {
    let hover = theme.hover;
    div()
        .id(label)
        .flex_none()
        .px(px(8.))
        .h(px(22.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .when(current, |d| {
            d.bg(theme.accent_tint).text_color(theme.accent)
        })
        .when(!current, |d| {
            d.cursor_pointer()
                .text_color(theme.text_muted)
                .hover(move |s| s.bg(hover))
        })
        .child(label)
}
