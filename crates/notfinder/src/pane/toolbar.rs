//! The pane toolbar at the right end of the path bar (spec 10 "Pane
//! toolbar"). Buttons dispatch actions, so the same handlers serve the
//! keyboard, the menu bar and the toolbar. Add a button with one `.child`.

use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, Styled, Window};

use super::tab::Tab;
use crate::actions::view::{ViewAsColumns, ViewAsGallery, ViewAsIcons, ViewAsList};
use crate::listing::ViewMode;
use crate::theme::ActiveTheme;
use crate::ui::{icon_button, tooltip};

pub(super) fn render(tab: &Tab, _window: &mut Window, cx: &mut Context<Tab>) -> impl IntoElement {
    let current = tab.listing().map(|l| l.read(cx).view_mode());
    let theme = cx.theme().clone();
    let view_button = |mode: ViewMode, action: Box<dyn gpui::Action>, cx: &mut Context<Tab>| {
        let selected = current == Some(mode);
        icon_button(("view-mode", mode as usize), mode.glyph(), true, cx)
            .when(selected, |d| d.bg(theme.surface).text_color(theme.text))
            .when(!selected, |d| d.text_color(theme.text_dim))
            .tooltip(tooltip(format!("{} view", mode.label())))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .child(view_button(ViewMode::List, Box::new(ViewAsList), cx))
        .child(view_button(ViewMode::Icons, Box::new(ViewAsIcons), cx))
        .child(view_button(ViewMode::Columns, Box::new(ViewAsColumns), cx))
        .child(view_button(ViewMode::Gallery, Box::new(ViewAsGallery), cx))
}
