//! Saved Searches (spec 40 F14): shown once a search is saved, after
//! Recent Folders and before Cloud. Each row reopens its folder in the active
//! pane with the query in the filter. Rows are never highlighted as the
//! current location and have no context menu.

use gpui::{
    div, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};
use nf_i18n::tr;

use super::item::{render_row, Disclosure, RowStyle};
use super::{SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;
use crate::search::saved::{self, SavedSearch, SavedSearches};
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
    let location = TabLocation::Local(search.folder);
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
        tr("Saved Searches").into()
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
        let home = nf_core::places::home_dir();
        let rows: Vec<_> = saved::all(cx)
            .into_iter()
            .enumerate()
            .map(|(i, search)| {
                let label = search.label();
                let tooltip = format!(
                    "{label}\n{}",
                    nf_core::places::abbreviate_home(&search.folder, &home)
                );
                let item = SidebarItem {
                    id: ("saved-search", i).into(),
                    label: label.into(),
                    path: Some(search.folder.clone()),
                    glyph: None,
                    location: TabLocation::Local(search.folder.clone()),
                };
                let style = RowStyle {
                    disclosure: if self.context.explorer_tree {
                        Disclosure::Spacer
                    } else {
                        Disclosure::None
                    },
                    generic_folder_icon: true,
                    tooltip: Some(tooltip.into()),
                    never_current: true,
                    ..RowStyle::default()
                };
                let row = render_row(&item, &self.context, style, cx, move |_, window, cx| {
                    open(search.clone(), window, cx)
                });
                div().flex().flex_col().child(row)
            })
            .collect();
        self.context.column(self.id(), rows)
    }
}
