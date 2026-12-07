//! Saved Searches (spec 40 F14): shown once a search is saved, after
//! Recents and before Cloud. Each row reopens its folder in the active
//! pane with the query in the filter. Rows are never highlighted as the
//! current location and have no context menu.

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, App, Context, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};

use super::{SectionContext, SidebarEvent, SidebarSection};
use crate::search::saved::{self, SavedSearch, SavedSearches};
use crate::theme::ActiveTheme;
use crate::workspace::Workspace;

pub struct SavedSearchesSection {
    context: SectionContext,
    _observe: gpui::Subscription,
}

impl EventEmitter<SidebarEvent> for SavedSearchesSection {}

impl SavedSearchesSection {
    pub fn new(cx: &mut Context<Self>) -> Self {
        saved::init(cx);
        SavedSearchesSection {
            context: SectionContext::default(),
            _observe: cx.observe_global::<SavedSearches>(|_, cx| cx.notify()),
        }
    }
}

/// Open the folder of `search` in the active pane with its filter query
/// (nothing happens if the folder is gone).
fn open(search: SavedSearch, window: &mut Window, cx: &mut App) {
    let Some(Some(workspace)) = window.root::<Workspace>() else {
        return;
    };
    let folder = search.folder.clone();
    let exists = cx
        .background_executor()
        .spawn(async move { folder.is_dir() });
    let window_handle = window.window_handle();
    cx.spawn(async move |cx| {
        if !exists.await {
            return;
        }
        window_handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| open_in(ws, search, window, cx));
            })
            .ok();
    })
    .detach();
}

fn open_in(
    ws: &mut Workspace,
    search: SavedSearch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let location = crate::pane::TabLocation::Local(search.folder);
    crate::palette::activate::go_to(ws, location, None, window, cx);
    if let Some(listing) = ws.active_listing(cx) {
        listing.update(cx, |l, cx| l.set_filter_query(&search.query, window, cx));
    }
}

impl SidebarSection for SavedSearchesSection {
    fn id(&self) -> &'static str {
        "saved_searches"
    }

    fn title(&self) -> SharedString {
        "Saved Searches".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        !saved::all(cx).is_empty()
    }
}

impl Render for SavedSearchesSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rail = self.context.rail;
        let home = nf_core::places::home_dir();
        let rows: Vec<_> = saved::all(cx)
            .into_iter()
            .enumerate()
            .map(|(i, search)| {
                let label = search.label();
                let folder: PathBuf = search.folder.clone();
                let tooltip = format!(
                    "{label}\n{}",
                    nf_core::places::abbreviate_home(&folder, &home)
                );
                let icon = crate::icons::folder_icon(cx);
                let (hover, pressed) = (theme.sidebar_hover, theme.pressed);
                div()
                    .id(("saved-search", i))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(6.))
                    .py(px(4.))
                    .text_size(px(13.))
                    .text_color(theme.sidebar_text)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
                    .when(rail, |d| d.mx(px(4.)).justify_center())
                    .when(!rail, |d| d.mx(px(8.)).px(px(8.)))
                    .child(match icon {
                        Some(image) => img(image).size(px(16.)).flex_none().into_any_element(),
                        None => div().size(px(16.)).flex_none().into_any_element(),
                    })
                    .when(!rail, |d| {
                        d.child(div().flex_1().min_w_0().truncate().child(label))
                    })
                    .tooltip(crate::ui::tooltip(tooltip))
                    .on_click(move |_, window, cx| open(search.clone(), window, cx))
            })
            .collect();
        div().flex().flex_col().gap_px().children(rows)
    }
}
