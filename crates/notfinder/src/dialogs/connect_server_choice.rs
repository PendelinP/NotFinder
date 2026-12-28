//! "Connect over SSH" (spec 24 "First-run choice"): asked the first time
//! Connect to Server opens. Choosing a card saves the choice and opens the
//! dialog on the matching tab; Esc or a click outside closes it without
//! choosing, so it asks again next time.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, Render, WeakEntity, Window,
};
use nf_i18n::tr;

use super::connect_server::{show_page, Page};
use crate::theme::ActiveTheme;
use crate::ui::text_input::Cancel;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

pub fn show(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let workspace = cx.entity().downgrade();
    let choice = cx.new(|cx| SshChoice {
        workspace,
        focus: cx.focus_handle(),
    });
    ws.show_overlay(choice, Placement::Modal, window, cx);
}

pub struct SshChoice {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
}

impl EventEmitter<DismissEvent> for SshChoice {}

impl Focusable for SshChoice {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SshChoice {
    fn choose(&mut self, use_ssh_config: bool, window: &mut Window, cx: &mut Context<Self>) {
        crate::prefs::update(cx, |p| {
            p.connections.use_ssh_config = use_ssh_config;
            p.connections.ssh_choice_made = true;
        });
        let page = if use_ssh_config {
            Page::QuickConnect
        } else {
            Page::Credentials
        };
        self.workspace
            .update(cx, |ws, cx| show_page(ws, None, page, window, cx))
            .ok();
    }
}

impl Render for SshChoice {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let choice_card = |id: &'static str,
                           title: &'static str,
                           text: &'static str,
                           recommended: bool,
                           use_config: bool,
                           cx: &mut Context<Self>| {
            let border = if recommended {
                theme.accent
            } else {
                theme.border_strong
            };
            div()
                .id(id)
                .flex_1()
                // Without this a card is never narrower than its text on
                // one line, so both spill out of the 520px dialog.
                .min_w_0()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(border)
                .bg(theme.background)
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.choose(use_config, window, cx)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title),
                )
                .when(recommended, |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.accent)
                            .child(tr("Recommended")),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_muted)
                        .child(text),
                )
        };
        div()
            .id("ssh-choice")
            .key_context("TextInput")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .w(px(520.))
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
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(tr("Connect over SSH")),
            )
            .child(div().text_color(theme.text_muted).child(tr(
                "How should NotFinder sign in to SFTP servers? You can change this later in \
                 Settings \u{203a} General \u{203a} Connections.",
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(choice_card(
                        "ssh-choice-config",
                        tr("Use my ~/.ssh configuration"),
                        tr(
                            "Connect with your existing SSH keys, agent, config aliases and \
                         known_hosts. Nothing is stored in NotFinder.",
                        ),
                        true,
                        true,
                        cx,
                    ))
                    .child(choice_card(
                        "ssh-choice-credentials",
                        tr("Enter credentials per server"),
                        tr(
                            "Type a user name and password for each server. Passwords are kept \
                         in the macOS Keychain.",
                        ),
                        false,
                        false,
                        cx,
                    )),
            )
    }
}
