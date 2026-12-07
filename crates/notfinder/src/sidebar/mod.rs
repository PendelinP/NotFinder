//! The sidebar (docs/specs/13-sidebar.md): a column of sections, one file
//! per section. Each section is its own entity implementing
//! [`SidebarSection`]; the sidebar draws the headers, folding and the rail.
//!
//! To add a section: create `sidebar/<name>.rs` with a type implementing
//! [`SidebarSection`] (copy `favorites.rs`), declare the module below and
//! add one `self.add(...)` line in [`Sidebar::new`]. Sections emit
//! [`SidebarEvent`]s; the workspace acts on them.

mod devices;
mod favorites;
mod item;
mod saved_searches;

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, AnyView, App, Context, Entity, EventEmitter, IntoElement, Render,
    SharedString, Subscription, Window,
};

pub use devices::boot_volume_name;
pub use item::{render_item, SidebarItem};

use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

/// Expanded and rail widths (spec 13 "Sidebar frame").
pub const WIDTH: f32 = 220.0;
pub const RAIL_WIDTH: f32 = 52.0;

pub enum SidebarEvent {
    /// Navigate the active pane's tab.
    Navigate(TabLocation),
    /// Open a file with its default app (file bookmarks).
    #[allow(dead_code)] // bookmarks and groups
    OpenFile(PathBuf),
}

/// What every section needs to draw itself.
#[derive(Clone, Default)]
pub struct SectionContext {
    /// The active pane's active tab location, for the current-folder
    /// highlight.
    pub current: Option<TabLocation>,
    /// Collapsed to the icon rail.
    pub rail: bool,
}

pub trait SidebarSection: Render + EventEmitter<SidebarEvent> {
    /// Stable id, used to persist the folded state.
    fn id(&self) -> &'static str;
    fn title(&self) -> SharedString;
    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>);
    /// Hidden sections draw nothing, not even a header.
    fn is_visible(&self, _cx: &App) -> bool {
        true
    }
}

/// Type-erased handle so sections of different types sit in one list.
trait AnySection {
    fn id(&self, cx: &App) -> &'static str;
    fn title(&self, cx: &App) -> SharedString;
    fn is_visible(&self, cx: &App) -> bool;
    fn view(&self) -> AnyView;
    fn set_context(&self, context: &SectionContext, cx: &mut App);
}

impl<T: SidebarSection> AnySection for Entity<T> {
    fn id(&self, cx: &App) -> &'static str {
        self.read(cx).id()
    }
    fn title(&self, cx: &App) -> SharedString {
        self.read(cx).title()
    }
    fn is_visible(&self, cx: &App) -> bool {
        self.read(cx).is_visible(cx)
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn set_context(&self, context: &SectionContext, cx: &mut App) {
        self.update(cx, |section, cx| section.set_context(context, cx));
    }
}

pub struct Sidebar {
    sections: Vec<Box<dyn AnySection>>,
    context: SectionContext,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SidebarEvent> for Sidebar {}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut sidebar = Sidebar {
            sections: Vec::new(),
            context: SectionContext::default(),
            _subscriptions: Vec::new(),
        };
        sidebar.context.rail = crate::prefs::prefs(cx).sidebar.rail;
        sidebar.add(cx.new(favorites::Favorites::new), cx);
        sidebar.add(cx.new(devices::Devices::new), cx);
        sidebar.add(cx.new(saved_searches::SavedSearchesSection::new), cx);
        sidebar
    }

    fn add<T: SidebarSection>(&mut self, section: Entity<T>, cx: &mut Context<Self>) {
        section.set_context(&self.context, cx);
        self._subscriptions.push(cx.subscribe(
            &section,
            |_, _, event: &SidebarEvent, cx| match event {
                SidebarEvent::Navigate(location) => {
                    cx.emit(SidebarEvent::Navigate(location.clone()))
                }
                SidebarEvent::OpenFile(path) => cx.emit(SidebarEvent::OpenFile(path.clone())),
            },
        ));
        self.sections.push(Box::new(section));
    }

    /// The active location changed (highlight follows it).
    pub fn set_current(&mut self, current: Option<TabLocation>, cx: &mut Context<Self>) {
        if self.context.current != current {
            self.context.current = current;
            self.push_context(cx);
        }
    }

    fn push_context(&mut self, cx: &mut Context<Self>) {
        for section in &self.sections {
            section.set_context(&self.context, cx);
        }
        cx.notify();
    }

    pub fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        crate::prefs::update(cx, |p| p.sidebar.rail = !p.sidebar.rail);
        self.context.rail = crate::prefs::prefs(cx).sidebar.rail;
        self.push_context(cx);
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rail = self.context.rail;
        let prefs = crate::prefs::prefs(cx).sidebar.clone();
        let chevron = div()
            .id("sidebar-toggle")
            .flex_none()
            .h(px(24.))
            .mx(px(8.))
            .px(px(6.))
            .flex()
            .items_center()
            .when(rail, |d| d.justify_center())
            .when(!rail, |d| d.justify_end())
            .text_color(theme.text_dim)
            .cursor_pointer()
            .hover(|s| s.text_color(theme.text))
            .child(if rail { "»" } else { "«" })
            .tooltip(crate::ui::tooltip(if rail {
                "Expand sidebar"
            } else {
                "Collapse sidebar"
            }))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx)));

        let mut column = div().flex().flex_col().w_full().pb(px(12.)).child(chevron);
        let mut first = true;
        for section in &self.sections {
            if !section.is_visible(cx) {
                continue;
            }
            let id = section.id(cx);
            let collapsed = prefs.is_collapsed(id);
            if rail {
                if !first {
                    column = column.child(div().h(px(1.)).mx(px(8.)).my(px(4.)).bg(theme.border));
                }
                column = column.child(section.view());
            } else {
                let header = div()
                    .id(SharedString::from(format!("sidebar-header-{id}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.))
                    .px(px(12.))
                    .pt(px(16.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.sidebar_heading)
                    .cursor_pointer()
                    .hover(|s| s.text_color(theme.text))
                    .child(div().w(px(10.)).child(if collapsed { "▸" } else { "▾" }))
                    .child(section.title(cx).to_uppercase())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        crate::prefs::update(cx, |p| p.sidebar.toggle_collapsed(id));
                    }));
                column = column.child(header);
                if !collapsed {
                    column = column.child(section.view());
                }
            }
            first = false;
        }

        div()
            .id("sidebar")
            .flex_none()
            .h_full()
            .w(px(if rail { RAIL_WIDTH } else { WIDTH }))
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .overflow_y_scroll()
            .child(column)
    }
}
