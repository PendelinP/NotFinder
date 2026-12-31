//! The sidebar (docs/specs/13-sidebar.md, 25, 23, 40 F01/F02/F11/F25): a
//! resizable column of sections, one file per section. Each section is its
//! own entity implementing [`SidebarSection`]; the sidebar draws the frame,
//! the headers, folding, the icon rail and the resize grip.
//!
//! To add a section: create `sidebar/<name>.rs` with a type implementing
//! [`SidebarSection`] (copy `favorites.rs`; draw rows with `render_item`,
//! or with `tree::rows` to get F01 trees and right-click menus), declare
//! the module below, add one `self.add(...)` line in [`Sidebar::new`] and
//! its id to `sections::SECTIONS`.
//! Sections emit [`SidebarEvent`]s; the workspace acts on them.
//!
//! Other files: `item.rs` (a row), `header.rs` (headers, rail dividers),
//! `motion.rs` (how folders and sections open and close),
//! `tree/` (folder trees, shared subfolder cache), `places.rs` (volumes and
//! cloud locations, polled), `store/` (bookmarks, groups, recents),
//! `menus.rs` (right-click menus as data), `actions.rs` (their handlers),
//! `file_drag.rs` (files dragged over the sidebar), `eject.rs`,
//! `extra.rs` (rows added by other areas: phones, SFTP servers),
//! `width.rs` (F02 width rules), `group_dialog.rs`,
//! `bookmark_dialog.rs` (Rename Bookmark), `network.rs`
//! (F34, computers on the local network), `reorder.rs`
//! (dragging Favorites, F37, and Bookmarks into another order),
//! `sections.rs` (dragging whole sections, F40), `order.rs` (the saved
//! orders of F37 and F40).

pub mod actions;
mod bookmark_dialog;
mod bookmarks;
mod cloud;
mod devices;
pub mod eject;
pub mod extra;
mod favorites;
mod file_drag;
mod group_dialog;
mod groups;
mod header;
mod item;
pub mod menus;
mod motion;
mod network;
mod order;
mod places;
mod recents;
mod reorder;
mod saved_searches;
mod sections;
mod servers;
mod smart_folders;
pub mod store;
mod this_mac;
mod tree;
mod waterfall;
mod width;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    deferred, div, point, prelude::*, px, AnyView, App, ClickEvent, Context, CursorStyle, Div,
    DragMoveEvent, Entity, EventEmitter, IntoElement, MouseButton, Pixels, Point, Render,
    ScrollHandle, SharedString, Subscription, Task, WeakEntity, Window,
};
use nf_i18n::tr;

pub use bookmarks::bookmark_label;
pub use devices::boot_volume_name;
#[allow(unused_imports)] // Settings › General › Sidebar lists them
pub use favorites::{
    default_favorites, favorite_folders, DEFAULT_FAVORITES, DISK_USAGE_ID, RECENTS_ID, TRASH_ID,
};
pub use header::{empty_hint, HeaderAccessory};
#[allow(unused_imports)] // the simple row for new sections (saved searches)
pub use item::render_item;
pub use item::{triangle, SidebarItem};
pub use places::direct_path;
pub use sections::section_order;

use crate::pane::TabLocation;
use crate::theme::ActiveTheme;
use header::{rail_divider, render_header, Header};
use motion::{unfold, Fold, Motions};
use places::Places;
use reorder::{movable, Reorder};
use tree::{Tree, THIS_MAC};

/// Default expanded width and the rail width (spec 13 "Sidebar frame";
/// the expanded width is resizable, spec 40 F02).
#[allow(dead_code)] // the default of `SidebarPrefs::width`
pub const WIDTH: f32 = 220.0;
pub const RAIL_WIDTH: f32 = 52.0;

/// Width of the resize grip straddling the right border.
const GRIP_WIDTH: f32 = 6.0;
/// A dragged width is saved this long after the last move.
const SAVE_WIDTH_DELAY: Duration = Duration::from_millis(400);
/// Redraws to wait for This Mac's revealed row to be drawn.
const REVEAL_FRAMES: u32 = 90;
/// A location change this soon after a sidebar click came from that click.
const SIDEBAR_CLICK: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub enum SidebarEvent {
    /// Navigate the active pane's tab.
    Navigate(TabLocation),
    /// Open a file with its default app (file bookmarks).
    OpenFile(PathBuf),
    /// A right-click on a row, a group header or empty sidebar space.
    /// Show `sidebar::menus::entries(&target, cx)` at `position` (window
    /// coordinates) with the shared menu widget. Only emitted when that
    /// menu isn't empty.
    ContextMenu {
        position: Point<Pixels>,
        target: SidebarTarget,
    },
    /// Eject a volume (⏏ button or Eject menu item). The workspace moves
    /// its panes off the volume and calls `sidebar::eject::eject`.
    Eject { name: String, path: PathBuf },
}

/// What a sidebar right-click hit.
#[derive(Clone, Debug, PartialEq)]
pub enum SidebarTarget {
    EmptySpace,
    /// A default Favorite (F25), by its `DEFAULT_FAVORITES` id.
    Favorite {
        id: &'static str,
        path: PathBuf,
    },
    /// The Recents row in Favorites (F27).
    Recents,
    /// The Trash row in Favorites (F33).
    Trash,
    /// The Disk Usage row in Favorites (F28).
    DiskUsage,
    Bookmark(PathBuf),
    GroupHeader(String),
    GroupMember {
        group: String,
        path: PathBuf,
    },
    /// A mounted volume or network share.
    Volume {
        name: String,
        path: PathBuf,
    },
    /// A row another area added (`extra.rs`), by its id.
    Extra(SharedString),
    /// A saved search (spec 40 F14).
    SavedSearch(crate::search::saved::SavedSearch),
    /// One of Finder's Smart Folders (spec 40 F43), by its file.
    SmartFolder(PathBuf),
    /// A computer in Network (spec 40 F34), by its `nf_discovery::Host` id.
    Computer(String),
}

/// Emits a [`SidebarEvent`] from a section (rows hold one).
pub type Emit = Rc<dyn Fn(SidebarEvent, &mut App)>;

/// An [`Emit`] for the section `cx` belongs to.
pub fn emitter<T: EventEmitter<SidebarEvent>>(cx: &Context<T>) -> Emit {
    let section = cx.weak_entity();
    Rc::new(move |event, cx| {
        section.update(cx, |_, cx| cx.emit(event)).ok();
    })
}

/// What every section needs to draw itself.
#[derive(Clone, Default)]
pub struct SectionContext {
    /// The active pane's active tab location, for the current-folder
    /// highlight.
    pub current: Option<TabLocation>,
    /// Collapsed to the icon rail.
    pub rail: bool,
    /// The Explorer folder tree (F01) is on and the sidebar is expanded.
    pub explorer_tree: bool,
    /// "Show hidden files": trees list dot folders too (decision 11).
    pub show_hidden: bool,
    /// Subfolder cache and expansion state shared by the trees.
    pub tree: Option<Entity<Tree>>,
    /// The folders and sections that are opening or closing.
    pub motions: Motions,
    /// The sidebar, which moves a section dragged by its header (F40), for
    /// sections that draw their own headers.
    pub sidebar: Option<WeakEntity<Sidebar>>,
}

impl SectionContext {
    /// The rows of the section (or group) `key`, top to bottom. They come
    /// in one after the other while it opens.
    pub fn column(&self, key: &str, rows: Vec<Div>) -> Div {
        let rows = self.motions.cascade(&Fold::section(key), rows);
        div().flex().flex_col().gap_px().children(rows)
    }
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
    /// A control at the right end of the header (Bookmarks' **+**).
    fn header_accessory(&self) -> Option<HeaderAccessory> {
        None
    }
    fn on_header_accessory(&mut self, _cx: &mut Context<Self>) {}
    /// The section draws its own headers (Groups: one per group), so the
    /// sidebar draws neither a header nor folds it.
    fn draws_own_headers(&self) -> bool {
        false
    }
}

/// Type-erased handle so sections of different types sit in one list.
trait AnySection {
    fn id(&self, cx: &App) -> &'static str;
    fn title(&self, cx: &App) -> SharedString;
    fn is_visible(&self, cx: &App) -> bool;
    fn view(&self) -> AnyView;
    fn set_context(&self, context: &SectionContext, cx: &mut App);
    fn header_accessory(&self, cx: &App) -> Option<HeaderAccessory>;
    fn accessory_handler(&self) -> item::Handler;
    fn draws_own_headers(&self, cx: &App) -> bool;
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
    fn header_accessory(&self, cx: &App) -> Option<HeaderAccessory> {
        self.read(cx).header_accessory()
    }
    fn accessory_handler(&self) -> item::Handler {
        let section = self.clone();
        Rc::new(move |_, cx| section.update(cx, |s, cx| s.on_header_accessory(cx)))
    }
    fn draws_own_headers(&self, cx: &App) -> bool {
        self.read(cx).draws_own_headers()
    }
}

/// What a resize drag carries.
struct ResizeSidebar;

/// The (invisible) view under the pointer while resizing.
struct ResizeGhost;

impl Render for ResizeGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

pub struct Sidebar {
    sections: Vec<Box<dyn AnySection>>,
    context: SectionContext,
    places: Entity<Places>,
    tree: Entity<Tree>,
    scroll: ScrollHandle,
    /// Below the sections, always in view (spec 43).
    drop_stack: Entity<crate::drop_stack::panel::Panel>,
    /// The section being dragged to another place (F40).
    reorder: Reorder<&'static str>,
    /// Where files dragged over the sidebar are.
    files_at: Option<Point<Pixels>>,
    /// Scrolls while a section or files are dragged near an edge.
    drag_scroll: Option<Task<()>>,
    /// Width while dragging, until it is saved to the prefs.
    live_width: Option<f32>,
    save_width: Option<Task<()>>,
    resizing: bool,
    /// Frames left to scroll This Mac's revealed row into view.
    reveal_frames: u32,
    /// When a sidebar row last asked to navigate (the tree then reveals
    /// without scrolling, so the clicked row stays under the pointer).
    sidebar_click_at: Option<Instant>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SidebarEvent> for Sidebar {}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        store::ensure_init(cx);
        let places = cx.new(Places::new);
        let motions = Motions::default();
        let tree = cx.new(|cx| Tree::new(motions.clone(), cx));
        let observe_prefs =
            cx.observe_global::<crate::prefs::PrefsGlobal>(|this, cx| this.refresh_context(cx));
        let mut sidebar = Sidebar {
            sections: Vec::new(),
            context: SectionContext {
                tree: Some(tree.clone()),
                motions,
                sidebar: Some(cx.weak_entity()),
                ..SectionContext::default()
            },
            places: places.clone(),
            tree,
            scroll: ScrollHandle::new(),
            drop_stack: cx.new(|_| crate::drop_stack::panel::Panel::default()),
            reorder: Reorder::default(),
            files_at: None,
            drag_scroll: None,
            live_width: None,
            save_width: None,
            resizing: false,
            reveal_frames: 0,
            sidebar_click_at: None,
            _subscriptions: vec![observe_prefs],
        };
        sidebar.apply_prefs(cx);
        // The default order (`sections::SECTIONS`), then the Waterfall tree.
        sidebar.add(cx.new(favorites::Favorites::new), cx);
        sidebar.add(cx.new(|cx| devices::Devices::new(places.clone(), cx)), cx);
        sidebar.add(cx.new(bookmarks::Bookmarks::new), cx);
        sidebar.add(cx.new(groups::Groups::new), cx);
        sidebar.add(cx.new(recents::Recents::new), cx);
        sidebar.add(cx.new(saved_searches::SavedSearchesSection::new), cx);
        sidebar.add(cx.new(smart_folders::SmartFoldersSection::new), cx);
        sidebar.add(cx.new(|cx| cloud::Cloud::new(places.clone(), cx)), cx);
        sidebar.add(cx.new(this_mac::ThisMac::new), cx);
        sidebar.add(cx.new(|cx| servers::Servers::new(places.clone(), cx)), cx);
        sidebar.add(cx.new(network::NetworkSection::new), cx);
        debug_assert!(
            sidebar
                .sections
                .iter()
                .map(|s| s.id(cx))
                .eq(sections::SECTIONS),
            "every section needs its place in SECTIONS"
        );
        sidebar.add(cx.new(waterfall::Waterfall::new), cx);
        sidebar
    }

    fn add<T: SidebarSection>(&mut self, section: Entity<T>, cx: &mut Context<Self>) {
        section.set_context(&self.context, cx);
        self._subscriptions
            .push(cx.subscribe(&section, |this, _, event: &SidebarEvent, cx| {
                this.forward(event.clone(), cx)
            }));
        self.sections.push(Box::new(section));
    }

    /// Pass a section's event on to the workspace.
    fn forward(&mut self, event: SidebarEvent, cx: &mut Context<Self>) {
        match &event {
            SidebarEvent::Navigate(_) => self.sidebar_click_at = Some(Instant::now()),
            SidebarEvent::ContextMenu { target, .. } if menus::entries(target, cx).is_empty() => {
                return;
            }
            _ => {}
        }
        cx.emit(event);
    }

    /// Copy the sidebar prefs into the section context.
    fn apply_prefs(&mut self, cx: &App) -> bool {
        let prefs = crate::prefs::prefs(cx);
        let rail = prefs.sidebar.rail;
        let explorer_tree = prefs.sidebar.explorer_tree && !rail;
        let show_hidden = prefs.listing.show_hidden_files;
        let changed = self.context.rail != rail
            || self.context.explorer_tree != explorer_tree
            || self.context.show_hidden != show_hidden;
        self.context.rail = rail;
        self.context.explorer_tree = explorer_tree;
        self.context.show_hidden = show_hidden;
        changed
    }

    fn refresh_context(&mut self, cx: &mut Context<Self>) {
        let tree_was_on = self.context.explorer_tree;
        if self.apply_prefs(cx) {
            if self.context.explorer_tree && !tree_was_on {
                if let Some(TabLocation::Local(path)) = self.context.current.clone() {
                    self.reveal(&path, cx);
                }
            }
            if !self.context.explorer_tree && tree_was_on {
                // The row it scrolled to is gone, back to the Favorites.
                self.reveal_frames = 0;
                self.scroll.set_offset(point(px(0.), px(0.)));
            }
            self.push_context(cx);
        }
    }

    /// The active location changed (highlight follows it, Recents records
    /// it, This Mac reveals it).
    pub fn set_current(&mut self, current: Option<TabLocation>, cx: &mut Context<Self>) {
        if self.context.current != current {
            if let Some(TabLocation::Local(path)) = &current {
                // A folder in the Trash isn't one to come back to.
                if !nf_core::trash::is_in_trash(path, &nf_core::places::home_dir()) {
                    store::update_recents(cx, |r| r.visit(path));
                }
                if self.context.explorer_tree {
                    self.reveal(path, cx);
                }
            }
            self.context.current = current;
            self.push_context(cx);
            self.sidebar_click_at = None;
        }
    }

    /// Expand the open folder's ancestors under This Mac (once per
    /// navigation) and scroll its row into view, unless the navigation
    /// came from a sidebar click.
    fn reveal(&mut self, path: &Path, cx: &mut Context<Self>) {
        let chain = nf_core::subfolders::reveal_chain(path, &nf_core::places::home_dir());
        self.tree.update(cx, |t, cx| t.expand(THIS_MAC, chain, cx));
        let from_sidebar = self
            .sidebar_click_at
            .is_some_and(|at| at.elapsed() < SIDEBAR_CLICK);
        if !from_sidebar {
            self.tree.read(cx).current_row_bounds.set(None);
            self.reveal_frames = REVEAL_FRAMES;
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
        self.refresh_context(cx);
    }

    /// Close the panel beside the folded Drop Stack, if it is open.
    pub fn close_drop_stack(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_stack
            .update(cx, |stack, cx| stack.close_beside(window, cx));
    }

    /// Whether that panel is open.
    pub fn shows_drop_stack(&self, cx: &App) -> bool {
        self.drop_stack.read(cx).is_open_beside()
    }

    /// Rescan volumes and cloud locations now (after an eject).
    pub fn rescan_places(&mut self, cx: &mut Context<Self>) {
        self.places.update(cx, |p, cx| p.rescan(cx));
    }

    /// Forget cached folders under a volume that is going away.
    pub fn forget_under(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.tree.update(cx, |t, cx| t.forget_under(root, cx));
    }

    /// After a frame: scroll This Mac's revealed row into view (the
    /// minimum needed). Until its ancestors' subfolders are loaded the row
    /// isn't drawn; every redraw (a list arriving) tries again, a limited
    /// number of times.
    fn finish_reveal(&mut self, cx: &mut Context<Self>) {
        // While something above it still moves, the row isn't in its place.
        if self.reveal_frames == 0 || self.context.motions.any() {
            return;
        }
        let Some(row) = self.tree.read(cx).current_row_bounds.get() else {
            self.reveal_frames -= 1;
            return;
        };
        self.reveal_frames = 0;
        let view = self.scroll.bounds();
        let offset = self.scroll.offset();
        let mut y = offset.y;
        if row.top() < view.top() {
            y += view.top() - row.top();
        } else if row.bottom() > view.bottom() {
            y -= row.bottom() - view.bottom();
        }
        let max = self.scroll.max_offset().height;
        y = y.min(px(0.)).max(-max);
        if y != offset.y {
            self.scroll.set_offset(point(offset.x, y));
            cx.notify();
        }
    }

    fn width(&self, window: &Window, cx: &App) -> f32 {
        if self.context.rail {
            return RAIL_WIDTH;
        }
        let stored = self
            .live_width
            .unwrap_or(crate::prefs::prefs(cx).sidebar.width);
        width::displayed(stored, f32::from(window.viewport_size().width))
    }

    fn drag_to(
        &mut self,
        event: &DragMoveEvent<ResizeSidebar>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let x = f32::from(event.event.position.x - event.bounds.left());
        let width = width::from_drag(x, f32::from(window.viewport_size().width));
        self.resizing = true;
        if self.live_width == Some(width) {
            return;
        }
        self.live_width = Some(width);
        self.save_width = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_WIDTH_DELAY).await;
            this.update(cx, |this, cx| {
                if let Some(width) = this.live_width.take() {
                    crate::prefs::update(cx, |p| p.sidebar.width = width);
                }
            })
            .ok();
        }));
        cx.notify();
    }

    fn reset_width(&mut self, cx: &mut Context<Self>) {
        self.live_width = None;
        self.save_width = None;
        crate::prefs::update(cx, |p| {
            p.sidebar.width = crate::prefs::SidebarPrefs::DEFAULT_WIDTH
        });
        cx.notify();
    }

    /// The sections shown, top to bottom, in the user's order (F40).
    fn render_sections(&mut self, cx: &mut Context<Self>) -> Div {
        let mut blocks = Vec::new();
        for id in section_order(&crate::prefs::prefs(cx).sidebar) {
            let section = self.sections.iter().find(|s| s.id(cx) == id);
            if let Some(section) = section.filter(|s| s.is_visible(cx)) {
                let block = self.render_section(section.as_ref(), blocks.is_empty(), true, cx);
                blocks.push((id, block));
            }
        }
        // The rest, which is the Waterfall tree, stays at the bottom.
        let fixed: Vec<_> = self
            .sections
            .iter()
            .filter(|s| !sections::SECTIONS.contains(&s.id(cx)) && s.is_visible(cx))
            .map(|s| self.render_section(s.as_ref(), blocks.is_empty(), false, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .w_full()
            .pb(px(12.))
            .child(reorder::rows(self, blocks, cx))
            .children(fixed)
    }

    /// One section with its header, or in the rail with the divider above
    /// it (unless it is the `first`).
    fn render_section(
        &self,
        section: &dyn AnySection,
        first: bool,
        can_move: bool,
        cx: &Context<Self>,
    ) -> Div {
        let block = div().flex().flex_col();
        if self.context.rail {
            return block
                .when(!first, |d| d.child(rail_divider(cx)))
                .child(section.view());
        }
        if section.draws_own_headers(cx) {
            return block.child(section.view());
        }
        let (id, title) = (section.id(cx), section.title(cx));
        let accessory = section
            .header_accessory(cx)
            .map(|a| (a, section.accessory_handler()));
        let header = render_header(
            Header {
                key: id.into(),
                title: title.clone(),
                accessory,
                menu: None,
                motions: self.context.motions.clone(),
            },
            cx,
        );
        let motion = self.context.motions.get(&Fold::section(id));
        // A section that is closing still shows its rows.
        let shown = motion.is_some() || !crate::prefs::prefs(cx).sidebar.is_collapsed(id);
        block
            .child(if can_move {
                movable(id, title, cx)(header)
            } else {
                header
            })
            .when(shown, |d| {
                d.child(unfold(
                    motion,
                    div().flex().flex_col().child(section.view()),
                ))
            })
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rail = self.context.rail;
        if self.resizing && !cx.has_active_drag() {
            self.resizing = false;
        }
        if self.reveal_frames > 0 {
            cx.on_next_frame(window, |this, _, cx| this.finish_reveal(cx));
        }
        self.follow_drag(cx);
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
                tr("Expand sidebar")
            } else {
                tr("Collapse sidebar")
            }))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx)));

        let width = self.width(window, cx);
        self.drop_stack
            .update(cx, |stack, _| stack.set_shape(rail, width));
        let drop_stack = div()
            .flex_none()
            .border_t_1()
            .border_color(theme.border)
            .child(self.drop_stack.clone());

        let scroll = div()
            .id("sidebar-scroll")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    let event = SidebarEvent::ContextMenu {
                        position: event.position,
                        target: SidebarTarget::EmptySpace,
                    };
                    this.forward(event, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(chevron)
                    .child(self.render_sections(cx)),
            );

        let grip = (!rail).then(|| {
            let (faint, strong) = (theme.accent_tint, theme.accent.opacity(0.6));
            deferred(
                div()
                    .id("sidebar-grip")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(-GRIP_WIDTH / 2.))
                    .w(px(GRIP_WIDTH))
                    .occlude()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .when(self.resizing, |d| d.bg(strong))
                    .when(!self.resizing, |d| d.hover(move |s| s.bg(faint)))
                    .on_drag(ResizeSidebar, |_, _, _, cx| cx.new(|_| ResizeGhost))
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        if event.click_count() >= 2 {
                            this.reset_width(cx);
                        }
                    })),
            )
        });

        let this = cx.weak_entity();
        let files_left = crate::ui::on_files_left(move |cx| {
            this.update(cx, |this, cx| this.files_left(cx)).ok();
        });

        div()
            .id("sidebar")
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .h_full()
            .w(px(width))
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<ResizeSidebar>, window, cx| {
                    this.drag_to(event, window, cx)
                }),
            )
            .on_drag_move(cx.listener(|this, event, _, cx| this.files_moved(event, cx)))
            .child(files_left)
            .child(scroll)
            .child(drop_stack)
            .children(grip)
    }
}
