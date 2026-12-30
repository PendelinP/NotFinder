//! The "New Group" dialog (spec 13 "Groups"): a 360 px modal with a name
//! field and Cancel / Create. Return creates, Esc or a click on the
//! backdrop cancels. Blank names and names that already exist are ignored
//! (the dialog just closes).

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, Render, SharedString, Subscription, Window,
};
use nf_i18n::tr;

use super::store;
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

pub struct NewGroupDialog {
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for NewGroupDialog {}

impl Focusable for NewGroupDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl NewGroupDialog {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(cx).with_placeholder(tr("Group name")));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Submit => this.create(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {}
            },
        );
        NewGroupDialog {
            input,
            _subscription: subscription,
        }
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let name = self.input.read(cx).text().to_string();
        store::update_groups(cx, |groups| groups.create(&name));
        cx.emit(DismissEvent);
    }

    fn button(
        id: &'static str,
        label: &'static str,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let (bg, fg, hover) = if primary {
            (theme.accent, theme.on_accent, theme.accent)
        } else {
            (theme.surface, theme.text, theme.hover)
        };
        div()
            .id(SharedString::from(id))
            .px(px(14.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(bg)
            .text_color(fg)
            .border_1()
            .border_color(theme.border_strong)
            .cursor_pointer()
            .hover(move |s| s.bg(hover).opacity(0.9))
            .child(label)
    }
}

impl Render for NewGroupDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let cancel = Self::button("new-group-cancel", tr("Cancel"), false, cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let create = Self::button("new-group-create", tr("Create"), true, cx)
            .on_click(cx.listener(|this, _, _, cx| this.create(cx)));
        div()
            .id("new-group-dialog")
            .w(px(360.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .text_size(px(13.))
            // Clicks inside the card don't reach the backdrop.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(tr("New Group")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.accent)
                    .child(self.input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(px(8.))
                    .child(cancel)
                    .child(create),
            )
    }
}
