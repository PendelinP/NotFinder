//! The pane toolbar at the right end of the path bar (spec 10 "Pane
//! toolbar"): New Folder, Share, Move to Trash, Search, the four views,
//! Sort, and Compare Folders while the canvas is split. Buttons dispatch
//! actions, so the same handlers serve the keyboard, the menu bar and the
//! toolbar.
//!
//! New Folder, Share, Move to Trash and Search dispatch whatever action
//! their area registered under the keymap ids of spec 35 (`file.new_folder`,
//! `file.share`, `file.trash`, `palette.search` / `palette.toggle`), so they
//! work as soon as that area lands. Narrow panes fold the view buttons into
//! one menu button (< 640 px) and drop New Folder and Search (< 470 px). In
//! a split, very narrow ones (< 260 px) drop Share and Move to Trash, too.

use gpui::{
    div, prelude::*, px, Action, App, ClickEvent, Context, ElementId, IntoElement, ParentElement,
    Stateful, Styled, Window,
};
use nf_i18n::{tf, tr};

use super::location::TabLocation;
use super::tab::Tab;
use crate::actions::compare::CompareFolders;
use crate::actions::listing::{ShowSortMenu, ShowViewMenu};
use crate::actions::view::{ViewAsColumns, ViewAsGallery, ViewAsIcons, ViewAsList};
use crate::listing::ViewMode;
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::tooltip;

const BUTTON_WIDTH: f32 = 24.0;
const BUTTON_HEIGHT: f32 = 22.0;
const ICON_SIZE: f32 = 15.0;
/// Below this pane width the view buttons fold into one menu button.
const FOLD_VIEWS_BELOW: f32 = 640.0;
/// Below this pane width New Folder and Search are hidden too.
const HIDE_EXTRAS_BELOW: f32 = 470.0;
/// Below this pane width a split has room for Compare Folders only without
/// Share and Move to Trash, which are in the context menu as well.
const HIDE_FILE_BUTTONS_BELOW: f32 = 260.0;

/// Which buttons a pane of `width` px shows (0 = not measured yet: all).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub fold_views: bool,
    pub hide_extras: bool,
    pub hide_file_buttons: bool,
}

pub fn layout_for(width: f32, split: bool) -> Layout {
    let measured = width > 0.0;
    Layout {
        fold_views: measured && width < FOLD_VIEWS_BELOW,
        hide_extras: measured && width < HIDE_EXTRAS_BELOW,
        hide_file_buttons: measured && split && width < HIDE_FILE_BUTTONS_BELOW,
    }
}

/// The Compare Folders button, last in the toolbar (spec 44).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareButton {
    /// There is only one pane.
    Hidden,
    /// Dimmed; the tooltip says why.
    Unavailable(&'static str),
    Off,
    /// A click stops comparing.
    On,
}

/// What the toolbar needs to know about the tab's listing.
struct State {
    mode: Option<ViewMode>,
    width: f32,
    has_target: bool,
    remote: bool,
    /// Items here are in the Trash already: its button deletes them.
    in_trash: bool,
    /// The folder has its own view, and it is shown (spec 40 F41).
    own_view: bool,
}

pub(super) fn render(tab: &Tab, _window: &mut Window, cx: &mut Context<Tab>) -> impl IntoElement {
    let state = match tab.listing().map(|l| l.read(cx)) {
        Some(l) => State {
            mode: Some(l.view_mode()),
            width: f32::from(l.measured_width()),
            has_target: !l.selection().is_empty() || l.focused_entry().is_some(),
            remote: matches!(tab.location(), TabLocation::Remote(_)),
            in_trash: tab.location().is_in_trash(),
            own_view: l.has_folder_view() && !l.is_flat(),
        },
        None => State {
            mode: None,
            width: 0.0,
            has_target: false,
            remote: false,
            in_trash: false,
            own_view: false,
        },
    };
    let theme = cx.theme().clone();
    let split = tab.compare_button != CompareButton::Hidden;
    let layout = layout_for(state.width, split);
    let local = !state.remote;
    let file_buttons = local && !layout.hide_file_buttons;

    let new_folder = (local && !layout.hide_extras).then(|| {
        command_button(
            "toolbar-new-folder",
            Glyph::NewFolder,
            tr("New Folder"),
            "file.new_folder",
            true,
            None,
            &theme,
            cx,
        )
    });
    let share = file_buttons.then(|| {
        command_button(
            "toolbar-share",
            Glyph::Share,
            tr("Share…"),
            "file.share",
            state.has_target,
            Some(tr("Select an item to share it")),
            &theme,
            cx,
        )
    });
    let (trash_label, trash_hint) = if state.in_trash {
        (tr("Delete Immediately…"), tr("Select items to delete them"))
    } else {
        (
            tr("Move to Trash"),
            tr("Select items to move them to the Trash"),
        )
    };
    let trash = file_buttons.then(|| {
        command_button(
            "toolbar-trash",
            Glyph::Trash,
            trash_label,
            "file.trash",
            state.has_target,
            Some(trash_hint),
            &theme,
            cx,
        )
    });
    let search = (!layout.hide_extras).then(|| {
        let tip = with_shortcut(tr("Search"), "palette.toggle", cx);
        button("toolbar-search", Glyph::Search, true, false, &theme)
            .tooltip(tooltip(tip))
            .on_click(|_, window, cx| {
                // "Search…" opens the palette and never closes it.
                let action =
                    registered("palette.search", cx).or_else(|| registered("palette.toggle", cx));
                dispatch_or_explain(action, tr("Search"), window, cx);
            })
    });

    let views = if layout.fold_views {
        let mode = state.mode.unwrap_or_default();
        let tip = match state.own_view {
            true => own_view_tip(mode),
            false => tr("View").to_string(),
        };
        vec![
            button("toolbar-view-menu", mode.icon(), true, false, &theme)
                .w_auto()
                .px(px(4.))
                .gap(px(1.))
                .child(glyph(Glyph::ChevronDown, 10., theme.text_dim))
                .when(state.own_view, |d| d.relative().child(own_view_dot(&theme)))
                .tooltip(tooltip(tip))
                .on_click(|event: &ClickEvent, window, cx| {
                    window.dispatch_action(
                        Box::new(ShowViewMenu {
                            position: event.position(),
                        }),
                        cx,
                    )
                })
                .into_any_element(),
        ]
    } else {
        let view_button = |mode: ViewMode, action: Box<dyn Action>| {
            let selected = state.mode == Some(mode);
            let own = selected && state.own_view;
            let tip = match own {
                true => own_view_tip(mode),
                false => tf!("{} view", mode.label()),
            };
            button(
                ("view-mode", mode as usize),
                mode.icon(),
                true,
                selected,
                &theme,
            )
            .when(own, |d| d.relative().child(own_view_dot(&theme)))
            .tooltip(tooltip(tip))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
            .into_any_element()
        };
        vec![
            view_button(ViewMode::Icons, Box::new(ViewAsIcons)),
            view_button(ViewMode::List, Box::new(ViewAsList)),
            view_button(ViewMode::Columns, Box::new(ViewAsColumns)),
            view_button(ViewMode::Gallery, Box::new(ViewAsGallery)),
        ]
    };

    // Column view is always folders first by name.
    let sort_enabled = state.mode != Some(ViewMode::Columns);
    let sort = button("toolbar-sort", Glyph::Sort, sort_enabled, false, &theme)
        .tooltip(tooltip(if sort_enabled {
            tr("Sort By")
        } else {
            tr("Sorting isn't available in Column view")
        }))
        .when(sort_enabled, |d| {
            d.on_click(|event: &ClickEvent, window, cx| {
                window.dispatch_action(
                    Box::new(ShowSortMenu {
                        position: event.position(),
                    }),
                    cx,
                )
            })
        });

    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .children(new_folder)
        .children(share)
        .children(trash)
        .children(search)
        .children(views)
        .child(sort)
        .children(compare_button(tab.compare_button, &theme, cx))
}

fn compare_button(state: CompareButton, theme: &Colors, cx: &App) -> Option<Stateful<gpui::Div>> {
    let (enabled, tip) = match state {
        CompareButton::Hidden => return None,
        CompareButton::Unavailable(why) => (false, why.to_string()),
        CompareButton::Off => {
            let tip = with_shortcut(tr("Compare Folders"), "compare.folders", cx);
            (true, tip)
        }
        CompareButton::On => (true, tr("Stop comparing").to_string()),
    };
    let on = state == CompareButton::On;
    Some(
        button("toolbar-compare", Glyph::Compare, enabled, on, theme)
            .tooltip(tooltip(tip))
            .when(enabled, |d| {
                d.on_click(|_, window, cx| window.dispatch_action(Box::new(CompareFolders), cx))
            }),
    )
}

/// A 24 × 22 rounded icon button: a monochrome icon (`ui::glyphs`) in the
/// dim text colour, hover background; the selected one on the surface
/// colour in the normal text colour; disabled ones at 40 % and inert.
fn button(
    id: impl Into<ElementId>,
    icon: Glyph,
    enabled: bool,
    selected: bool,
    theme: &Colors,
) -> Stateful<gpui::Div> {
    let hover = theme.tab_hover;
    let pressed = theme.pressed;
    let color = if selected {
        theme.text
    } else {
        theme.text_muted
    };
    div()
        .id(id)
        .flex_none()
        .w(px(BUTTON_WIDTH))
        .h(px(BUTTON_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .when(selected, |d| d.bg(theme.tab_active))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .when(!enabled, |d| d.opacity(0.4))
        .child(glyph(icon, ICON_SIZE, color))
}

/// The tooltip of a view button marked with [`own_view_dot`].
fn own_view_tip(mode: ViewMode) -> String {
    tf!("{} view, remembered for this folder", mode.label())
}

/// The mark on the current view's button in a folder with its own view.
fn own_view_dot(theme: &Colors) -> impl IntoElement {
    div()
        .absolute()
        // At the corner of the icon, also while the button holds a ▾.
        .left(px(16.))
        .bottom(px(1.))
        .size(px(6.))
        .rounded_full()
        .bg(theme.accent)
}

/// A button running the action registered under keymap id `id`.
#[allow(clippy::too_many_arguments)]
fn command_button(
    element_id: &'static str,
    glyph: Glyph,
    label: &'static str,
    id: &'static str,
    enabled: bool,
    disabled_tip: Option<&'static str>,
    theme: &Colors,
    cx: &App,
) -> Stateful<gpui::Div> {
    let tip = match (enabled, disabled_tip) {
        (false, Some(tip)) => tip.to_string(),
        _ => with_shortcut(label, id, cx),
    };
    button(element_id, glyph, enabled, false, theme)
        .tooltip(tooltip(tip))
        .when(enabled, |d| {
            d.on_click(move |_, window, cx| {
                let action = registered(id, cx);
                dispatch_or_explain(action, label, window, cx);
            })
        })
}

/// "New Folder (⇧⌘N)", or just the label when the action is unbound.
fn with_shortcut(label: &str, id: &str, cx: &App) -> String {
    match crate::keymap::display_binding(id, cx) {
        Some(keys) => format!("{label} ({keys})"),
        None => label.to_string(),
    }
}

/// The action registered under a keymap id (spec 35), if its area has one.
fn registered(id: &str, cx: &App) -> Option<Box<dyn Action>> {
    let global = cx.try_global::<crate::keymap::KeymapGlobal>()?;
    global
        .registry
        .iter()
        .find(|a| a.id == id)
        .map(|a| (a.build)())
}

fn dispatch_or_explain(
    action: Option<Box<dyn Action>>,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) {
    match action {
        Some(action) => window.dispatch_action(action, cx),
        None => crate::notices::show(cx, tf!("{label} isn't available yet")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_by_width() {
        let shown = |width, split| {
            let layout = layout_for(width, split);
            [
                !layout.fold_views,
                !layout.hide_extras,
                !layout.hide_file_buttons,
            ]
        };
        assert_eq!(shown(0.0, true), [true, true, true], "not measured yet");
        assert_eq!(shown(800.0, false), [true, true, true]);
        assert_eq!(shown(600.0, false), [false, true, true]);
        assert_eq!(shown(400.0, true), [false, false, true]);
        // Compare Folders needs the room there.
        assert_eq!(shown(240.0, true), [false, false, false]);
        assert_eq!(shown(240.0, false), [false, false, true]);
    }
}
