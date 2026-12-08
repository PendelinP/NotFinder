//! Small modals for remote items: Rename (a name field) and the delete
//! confirmation with honest "can't be undone" wording (00-decisions #3).
//! Return confirms, Esc or a click on the backdrop cancels.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, Render, SharedString, Stateful, Subscription, Window,
};

use crate::theme::ActiveTheme;
use crate::ui::text_input::{Cancel, Submit};
use crate::ui::{TextInput, TextInputEvent};

type OnConfirm<T> = Box<dyn Fn(T, &mut Window, &mut App)>;

/// "Rename “x”": the field starts with the name, its base name selected.
pub struct RenamePrompt {
    title: SharedString,
    input: Entity<TextInput>,
    on_confirm: OnConfirm<String>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for RenamePrompt {}

impl Focusable for RenamePrompt {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl RenamePrompt {
    pub fn new(
        name: &str,
        on_confirm: impl Fn(String, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let base_end = match name.rfind('.') {
            Some(dot) if dot > 0 => dot,
            _ => name.len(),
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(cx).with_text(name);
            input.select(0..base_end, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, window, cx| match event {
                TextInputEvent::Submit => this.confirm(window, cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {}
            },
        );
        RenamePrompt {
            title: format!("Rename \u{201c}{name}\u{201d}").into(),
            input,
            on_confirm: Box::new(on_confirm),
            _subscription: subscription,
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input.read(cx).text().to_string();
        cx.emit(DismissEvent);
        (self.on_confirm)(name, window, cx);
    }
}

impl Render for RenamePrompt {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let field = div()
            .flex()
            .items_center()
            .px(px(8.))
            .rounded(px(6.))
            .bg(theme.background)
            .border_1()
            .border_color(theme.accent)
            .child(self.input.clone());
        let buttons = div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(px(8.))
            .child(
                button("rename-cancel", "Cancel", false, cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
            .child(
                button("rename-ok", "Rename", true, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
            );
        card("remote-rename", 380., cx)
            .child(title(self.title.clone(), cx))
            .child(field)
            .child(buttons)
    }
}

/// "Delete … from <server>?" with Cancel / Delete.
pub struct DeletePrompt {
    title: SharedString,
    detail: SharedString,
    focus: FocusHandle,
    on_confirm: OnConfirm<()>,
}

impl EventEmitter<DismissEvent> for DeletePrompt {}

impl Focusable for DeletePrompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DeletePrompt {
    pub fn new(
        title: String,
        detail: String,
        on_confirm: impl Fn((), &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        DeletePrompt {
            title: title.into(),
            detail: detail.into(),
            focus: cx.focus_handle(),
            on_confirm: Box::new(on_confirm),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        (self.on_confirm)((), window, cx);
    }
}

impl Render for DeletePrompt {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let buttons = div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(px(8.))
            .child(
                button("delete-cancel", "Cancel", false, cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
            .child(
                button("delete-ok", "Delete", true, cx)
                    .bg(theme.error)
                    .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
            );
        // "TextInput" keeps the browser's keys (Return opens, ⌫ goes up)
        // away while the prompt has the keyboard; its Submit/Cancel keys
        // arrive as Return and Esc.
        card("remote-delete", 420., cx)
            .key_context("TextInput")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Submit, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .child(title(self.title.clone(), cx))
            .child(
                div()
                    .text_color(theme.text_muted)
                    .child(self.detail.clone()),
            )
            .child(buttons)
    }
}

/// The confirmation's title and text for `count` items, the first named
/// `first`, on a remote called `place` (spec 24, spec 41 §5 Delete).
pub fn delete_wording(count: usize, first: &str, place: &str, phone: bool) -> (String, String) {
    let title = if count == 1 {
        format!("Delete \u{201c}{first}\u{201d} from \u{201c}{place}\u{201d}?")
    } else {
        format!("Delete {count} items from \u{201c}{place}\u{201d}?")
    };
    let (thing, them) = if count == 1 {
        ("This item", "it")
    } else {
        ("These items", "them")
    };
    let kind = if phone { "phone" } else { "server" };
    let detail = format!(
        "{thing} will be deleted from the {kind} permanently, folders with everything in \
         them. There is no Trash on a {kind}, so this can\u{2019}t be undone and you won\u{2019}t \
         be able to get {them} back."
    );
    (title, detail)
}

fn card(id: &'static str, width: f32, cx: &App) -> Stateful<gpui::Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .w(px(width))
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
}

fn title(text: SharedString, cx: &App) -> impl IntoElement {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().text)
        .child(text)
}

pub(crate) fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    cx: &App,
) -> Stateful<gpui::Div> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_wording_is_honest() {
        let (title, detail) = delete_wording(1, "notes.txt", "Web", false);
        assert_eq!(
            title,
            "Delete \u{201c}notes.txt\u{201d} from \u{201c}Web\u{201d}?"
        );
        assert!(detail.contains("permanently"));
        assert!(detail.contains("can\u{2019}t be undone"));
        assert!(detail.contains("no Trash on a server"));
        assert!(!detail.to_lowercase().contains("move to the trash"));
        let (title, detail) = delete_wording(3, "a", "Pixel 8", true);
        assert_eq!(title, "Delete 3 items from \u{201c}Pixel 8\u{201d}?");
        assert!(detail.contains("from the phone permanently"));
        assert!(detail.contains("get them back"));
    }
}
