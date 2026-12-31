//! "What are you used to?" (spec 40 F42): asked over the main window at the
//! very first start, and again with "Choose…" in Settings › General ›
//! Explorer. Picking Windows Explorer or Finder changes the app behind it at
//! once, and four switches fine-tune that. Start keeps it, Skip and Esc go
//! back. What gets changed is in `setup.rs`.

use std::f32::consts::FRAC_PI_2;

use gpui::{
    div, img, prelude::*, px, radians, AnyElement, AnyWindowHandle, App, Context, DismissEvent,
    Div, EventEmitter, FocusHandle, Focusable, FontWeight, Global, IntoElement, Render, Stateful,
    Transformation, WeakEntity, Window,
};
use nf_i18n::{tf, tr};

use super::common::{button, card, note, ButtonKind};
use crate::settings::widgets::{row, switch};
use crate::setup::{self, Habit, Settings, Switches};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::text_input::{Cancel, Left, Right, Submit};
use crate::workspace::overlays::Placement;
use crate::workspace::windows;

const WIDTH: f32 = 580.;
/// Room kept free above and below it in a small window.
const MARGIN: f32 = 16.;

/// The question that is open, and its window. There is one at a time: a
/// second one would take what the first one shows for the user's settings.
#[derive(Default)]
struct OpenQuestion(Option<(WeakEntity<Welcome>, AnyWindowHandle)>);

impl Global for OpenQuestion {}

/// Ask in the front main window. `first_start`: nobody asked for it, so it
/// says hello, and tells afterwards where to find all this.
pub fn show(first_start: bool, cx: &mut App) {
    if let Some((question, window)) = cx.default_global::<OpenQuestion>().0.clone() {
        if question.upgrade().is_some() {
            window
                .update(cx, |_, window, _| window.activate_window())
                .ok();
            return;
        }
    }
    let Some(front) = windows::front(cx) else {
        return;
    };
    let shown = front.update(cx, |ws, window, cx| {
        let question = cx.new(|cx| Welcome::new(first_start, cx));
        let open = question.downgrade();
        ws.show_overlay(question, Placement::Question, window, cx);
        window.activate_window();
        open
    });
    if let Ok(question) = shown {
        cx.set_global(OpenQuestion(Some((question, front.into()))));
    }
}

pub struct Welcome {
    focus: FocusHandle,
    first_start: bool,
    before: Settings,
    /// The card that was picked, and the switches as they are now.
    picked: Option<(Habit, Switches)>,
}

impl EventEmitter<DismissEvent> for Welcome {}

impl Focusable for Welcome {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Welcome {
    fn new(first_start: bool, cx: &mut Context<Self>) -> Self {
        // Another overlay takes its place, or the window closes: a "Skip".
        cx.on_release(|this, cx| this.undo(cx)).detach();
        Welcome {
            focus: cx.focus_handle(),
            first_start,
            before: Settings::now(cx),
            picked: None,
        }
    }

    fn pick(&mut self, habit: Habit, cx: &mut Context<Self>) {
        // Again on the same card: the switches stay as they were flipped.
        if self.picked.is_none_or(|(it, _)| it != habit) {
            self.set(habit, Switches::for_habit(habit), cx);
        }
    }

    fn set(&mut self, habit: Habit, switches: Switches, cx: &mut Context<Self>) {
        self.picked = Some((habit, switches));
        setup::try_out(&self.before, switches, cx);
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.picked.take().is_none() {
            return;
        }
        setup::save(cx);
        cx.emit(DismissEvent);
        if self.first_start {
            let text = match crate::keymap::display_binding("help.shortcuts", cx) {
                Some(key) => tf!(
                    "All set. You can change it in Settings › General, and {key} shows all \
                     shortcuts."
                ),
                None => tr("All set. You can change it in Settings › General.").to_string(),
            };
            crate::notices::show(cx, text);
        }
    }

    fn skip(&mut self, cx: &mut Context<Self>) {
        self.undo(cx);
        cx.emit(DismissEvent);
    }

    fn undo(&mut self, cx: &mut App) {
        if self.picked.take().is_some() {
            setup::undo(&self.before, cx);
        }
    }

    fn choice(&self, habit: Habit, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, title, text) = match habit {
            Habit::Explorer => (
                "welcome-explorer",
                "Windows Explorer",
                tr("A folder tree, and the keys you know."),
            ),
            Habit::Finder => (
                "welcome-finder",
                "Finder",
                tr("The Mac's look and shortcuts, with more to it."),
            ),
        };
        let picture = sketch(habit, cx);
        let theme = cx.theme();
        let picked = self.picked.is_some_and(|(it, _)| it == habit);
        let hover = theme.hover;
        div()
            .id(id)
            .flex_1()
            // Without this a card is never narrower than its text on one line.
            .min_w_0()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(if picked {
                theme.accent
            } else {
                theme.border_strong
            })
            .bg(theme.background)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(habit, cx)))
            .child(picture)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(note(text, cx)),
                    )
                    .child(check(picked, theme)),
            )
    }

    fn switches(&self, habit: Habit, now: Switches, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let lines = [
            (
                tr("Folder tree in the sidebar"),
                tr("Browse every folder and drive without leaving the one you're in."),
                now.folder_tree,
                Switches {
                    folder_tree: !now.folder_tree,
                    ..now
                },
            ),
            (
                tr("Windows shortcuts"),
                tr("Return opens, F2 renames, Backspace goes back."),
                now.windows_shortcuts,
                Switches {
                    windows_shortcuts: !now.windows_shortcuts,
                    ..now
                },
            ),
            (
                tr("Double-click to open folders"),
                tr("Off: one click is enough."),
                now.double_click,
                Switches {
                    double_click: !now.double_click,
                    ..now
                },
            ),
            (
                tr("Finder's colors"),
                tr("Light or dark, like the rest of your Mac."),
                now.finder_colors,
                Switches {
                    finder_colors: !now.finder_colors,
                    ..now
                },
            ),
        ];
        div()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.background)
            .children(
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(index, (title, text, on, flipped))| {
                        let control = switch(("welcome-switch", index), on, &theme).on_click(
                            cx.listener(move |this, _, _, cx| this.set(habit, flipped, cx)),
                        );
                        row(title, text, control, &theme)
                            .py(px(8.))
                            .when(index > 0, |d| d.border_t_1().border_color(theme.border))
                    }),
            )
    }
}

/// The circle that shows which card is picked.
fn check(picked: bool, theme: &Colors) -> Div {
    let circle = div()
        .flex_none()
        .size(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_size(px(11.));
    if picked {
        circle
            .bg(theme.accent)
            .text_color(theme.on_accent)
            .child("✓")
    } else {
        circle.border_1().border_color(theme.border_strong)
    }
}

/// The small picture on a card: a sidebar, with folders inside each other or
/// a plain list of places, next to a few files.
fn sketch(habit: Habit, cx: &mut App) -> Div {
    let icons: Vec<_> = ["", "", "photo.jpg", "letter.pdf", "notes.txt"]
        .into_iter()
        .map(|name| match name {
            "" => crate::icons::folder_icon(cx),
            name => crate::icons::name_icon(name, cx),
        })
        .collect();
    let theme = cx.theme();
    let bar = |width: f32, selected: bool| {
        div()
            .h(px(5.))
            .w(px(width))
            .rounded(px(3.))
            .bg(if selected {
                theme.accent
            } else {
                theme.text_muted.opacity(0.45)
            })
    };
    let line = |before: Option<AnyElement>, bar: Div| {
        div()
            .h(px(10.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .children(before)
            .child(bar)
    };
    let triangle = |open: bool| {
        let turned = if open { FRAC_PI_2 } else { 0. };
        glyph(Glyph::Disclosure, 7., theme.text_muted)
            .with_transformation(Transformation::rotate(radians(turned)))
            .into_any_element()
    };
    let places: Vec<Div> = match habit {
        // Indent, whether its folders show, width.
        Habit::Explorer => [
            (0., true, 40.),
            (9., true, 34.),
            (18., false, 26.),
            (18., false, 30.),
            (9., false, 36.),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (indent, open, width))| {
            line(Some(triangle(open)), bar(width, i == 2)).pl(px(indent))
        })
        .collect(),
        Habit::Finder => [24., 50., 42., 54., 46.]
            .into_iter()
            .enumerate()
            .map(|(i, width)| line(None, bar(width, i == 2)))
            .collect(),
    };
    let files = icons
        .into_iter()
        .zip([74., 52., 88., 64., 46.])
        .enumerate()
        .map(|(i, (icon, width))| {
            let icon = icon.map(|icon| img(icon).size(px(10.)).flex_none().into_any_element());
            line(icon, bar(width, i == 1))
        });
    let column = || div().p(px(9.)).flex().flex_col().gap(px(6.));
    div()
        .h(px(92.))
        .flex()
        .flex_row()
        .overflow_hidden()
        .rounded(px(7.))
        .border_1()
        .border_color(theme.border_strong)
        .bg(theme.background)
        .child(
            column()
                .flex_none()
                .w(px(92.))
                .bg(theme.sidebar)
                .border_r_1()
                .border_color(theme.border)
                .children(places),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .children(files),
        )
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, lead) = match self.first_start {
            true => (
                tr("Welcome to NotFinder"),
                tr("What are you used to? NotFinder sets itself up to match."),
            ),
            false => (
                tr("What are you used to?"),
                tr("NotFinder sets itself up to match."),
            ),
        };
        let (keep, leave) = match self.first_start {
            true => (tr("Start"), tr("Skip")),
            false => (tr("Done"), tr("Cancel")),
        };
        let explorer = self.choice(Habit::Explorer, cx);
        let finder = self.choice(Habit::Finder, cx);
        let switches = self
            .picked
            .map(|(habit, switches)| self.switches(habit, switches, cx));
        let keep = self.picked.map(|_| {
            button("welcome-start", keep, ButtonKind::Primary, true, cx)
                .on_click(cx.listener(|this, _, _, cx| this.start(cx)))
        });
        let leave = button("welcome-skip", leave, ButtonKind::Normal, true, cx)
            .on_click(cx.listener(|this, _, _, cx| this.skip(cx)));
        let room = window.viewport_size().height - px(2. * MARGIN);
        card(WIDTH, cx)
            .id("welcome")
            // Browser shortcuts stay quiet, and the keys of a text field
            // arrive as its actions.
            .key_context("TextInput")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.skip(cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| this.start(cx)))
            .on_action(cx.listener(|this, _: &Left, _, cx| this.pick(Habit::Explorer, cx)))
            .on_action(cx.listener(|this, _: &Right, _, cx| this.pick(Habit::Finder, cx)))
            .max_h(room)
            .px(px(28.))
            .pt(px(24.))
            .pb(px(20.))
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(21.))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(div().text_color(cx.theme().text_muted).child(lead)),
            )
            .child(
                // Scrolls when the window is lower than the question.
                div()
                    .id("welcome-choices")
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .gap(px(12.))
                            .child(explorer)
                            .child(finder),
                    )
                    .children(switches.map(|switches| switches.flex_none())),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        note(tr("You can change all of this later in Settings."), cx)
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(leave)
                    .children(keep),
            )
    }
}
