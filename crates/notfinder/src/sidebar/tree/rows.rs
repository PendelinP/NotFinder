//! Drawing a sidebar row together with its expanded subfolders.
//!
//! Every section describes its rows as [`RowSpec`]s and calls [`rows`].
//! With a tree on (F01's Explorer tree, or the waterfall), folder rows get
//! a disclosure triangle (or a spacer while the list loads or when there
//! are no visible subfolders) and expanded folders list their subfolders
//! below them, recursively. They open and close as a cascade
//! (`motion.rs`). Clicks follow F01: a click opens, a click on the triangle
//! only toggles, a double-click toggles the row the first click hit.
//! Folder rows take dragged files (`files.rs`), with a tree or without.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, px, AnyElement, App, ClickEvent, Div, MouseButton, SharedString,
    Stateful, Styled, Window,
};
use nf_core::subfolders::Subfolder;
use nf_i18n::tf;

use super::files::takes_files;
use super::THIS_MAC;
use crate::pane::TabLocation;
use crate::sidebar::item::{is_current, render_row, Disclosure, Handler, RowStyle, ToggleHandler};
use crate::sidebar::motion::{unfold, Fold};
use crate::sidebar::{Emit, SectionContext, SidebarEvent, SidebarItem, SidebarTarget};

/// Indentation per tree level (F01: about 16 px).
pub const TREE_INDENT: f32 = 16.0;

/// What a click on a row does.
#[derive(Clone)]
pub enum RowAction {
    /// Show this location in the active pane.
    Navigate(TabLocation),
    /// A bookmark or group member: navigate if it is a folder, open it
    /// with its default app otherwise. For a missing item a notice says so.
    Open(PathBuf),
    /// Anything else (Connect to Server…, phones, saved servers).
    Run(Handler),
}

/// One row as a section describes it.
pub struct RowSpec {
    /// Expansion key of the section ("favorites", "group:Work", ...).
    pub section: SharedString,
    pub item: SidebarItem,
    /// The folder the row stands for, if it is one (gets a triangle in a
    /// tree). Files, servers and actions leave it `None` (spacer).
    pub folder: Option<PathBuf>,
    /// The folder is a package (an app, a Pages document), which takes no
    /// files: macOS shows it as one item.
    pub package: bool,
    pub action: RowAction,
    /// Right-click menu target; rows without one have no menu.
    pub menu: Option<SidebarTarget>,
    pub trailing: Option<AnyElement>,
    pub generic_folder_icon: bool,
    pub never_current: bool,
    pub tooltip: Option<SharedString>,
    /// Draw as a tree row even when F01 is off (the waterfall).
    pub always_tree: bool,
    pub indent: f32,
    /// A monochrome icon in the accent colour (Find Computers…).
    pub glyph_icon: Option<crate::ui::glyphs::Glyph>,
    /// A ready-made icon (computers in Network).
    pub image: Option<std::sync::Arc<gpui::RenderImage>>,
    /// Pale: there is nothing at its path (bookmarks).
    pub dimmed: bool,
}

impl RowSpec {
    pub fn new(section: impl Into<SharedString>, item: SidebarItem, action: RowAction) -> Self {
        RowSpec {
            section: section.into(),
            item,
            folder: None,
            package: false,
            action,
            menu: None,
            trailing: None,
            generic_folder_icon: false,
            never_current: false,
            tooltip: None,
            always_tree: false,
            indent: TREE_INDENT,
            glyph_icon: None,
            image: None,
            dimmed: false,
        }
    }

    /// A folder row that navigates to `path`.
    pub fn folder(section: impl Into<SharedString>, item: SidebarItem, path: PathBuf) -> Self {
        let action = RowAction::Navigate(TabLocation::Local(path.clone()));
        let mut spec = RowSpec::new(section, item, action);
        spec.folder = Some(path);
        spec
    }

    pub fn with_menu(mut self, target: SidebarTarget) -> Self {
        self.menu = Some(target);
        self
    }

    pub fn with_trailing(mut self, trailing: Option<AnyElement>) -> Self {
        self.trailing = trailing;
        self
    }

    pub fn generic_icon(mut self) -> Self {
        self.generic_folder_icon = true;
        self
    }

    pub fn never_current(mut self) -> Self {
        self.never_current = true;
        self
    }

    pub fn with_tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn with_glyph_icon(mut self, glyph: crate::ui::glyphs::Glyph) -> Self {
        self.glyph_icon = Some(glyph);
        self
    }

    pub fn with_image(mut self, image: Option<std::sync::Arc<gpui::RenderImage>>) -> Self {
        self.image = image;
        self
    }

    fn child(&self, sub: &Subfolder, depth: usize) -> RowSpec {
        let item = SidebarItem {
            // The depth keeps ids unique when a folder shows up twice in a section.
            id: SharedString::from(format!("{}:{depth}:{}", self.section, sub.path.display()))
                .into(),
            label: sub.name.clone().into(),
            path: Some(sub.path.clone()),
            glyph: None,
            location: TabLocation::Local(sub.path.clone()),
        };
        let mut spec = RowSpec::folder(self.section.clone(), item, sub.path.clone()).generic_icon();
        spec.always_tree = self.always_tree;
        spec.indent = self.indent;
        spec
    }
}

type Decorate = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// The row for `spec` with its expanded subfolders below it. `decorate`
/// adds section-specific handlers to the top row (bookmark drag and drop).
pub fn rows(
    spec: RowSpec,
    context: &SectionContext,
    emit: &Emit,
    cx: &mut App,
    decorate: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static,
) -> Div {
    block(spec, 0, context, emit, cx, Some(Box::new(decorate)))
}

fn block(
    mut spec: RowSpec,
    depth: usize,
    context: &SectionContext,
    emit: &Emit,
    cx: &mut App,
    decorate: Option<Decorate>,
) -> Div {
    let tree = context.tree.clone();
    let tree_on = !context.rail && tree.is_some() && (spec.always_tree || context.explorer_tree);
    let mut disclosure = if tree_on {
        Disclosure::Spacer
    } else {
        Disclosure::None
    };
    let mut children: Vec<Subfolder> = Vec::new();
    // It has subfolders to show, but doesn't.
    let mut closed = false;
    let fold = match &spec.folder {
        Some(folder) if tree_on => Some(Fold::Folder(spec.section.clone(), folder.clone())),
        _ => None,
    };
    let motion = fold.as_ref().and_then(|fold| context.motions.get(fold));
    if let (true, Some(folder), Some(tree)) = (tree_on, &spec.folder, &tree) {
        if let Some(list) = tree.update(cx, |t, cx| t.children(folder, cx)) {
            let visible: Vec<Subfolder> = list
                .iter()
                .filter(|s| context.show_hidden || !s.hidden)
                .cloned()
                .collect();
            if !visible.is_empty() {
                let expanded = tree.read(cx).is_expanded(&spec.section, folder);
                closed = !expanded;
                disclosure = Disclosure::Triangle(match &motion {
                    Some(motion) => motion.triangle(),
                    None if expanded => 1.0,
                    None => 0.0,
                });
                // A folder that is closing still shows them.
                if expanded || motion.is_some() {
                    children = visible;
                }
            }
        }
    }

    let tree_folder = spec.folder.clone().filter(|_| tree_on);
    let on_toggle: Option<ToggleHandler> = match (&tree, &tree_folder) {
        (Some(tree), Some(folder)) => {
            let (tree, folder, section) = (tree.clone(), folder.clone(), spec.section.clone());
            Some(Rc::new(move |_: &mut Window, cx: &mut App| {
                tree.update(cx, |t, cx| t.toggle(&section, &folder, cx));
            }))
        }
        _ => None,
    };
    let on_click = {
        let (tree, folder, section) = (tree.clone(), tree_folder, spec.section.clone());
        let (action, emit) = (spec.action.clone(), emit.clone());
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            if event.click_count() >= 2 {
                if let (Some(tree), Some(_)) = (&tree, &folder) {
                    tree.update(cx, |t, cx| t.toggle_last_clicked(cx));
                }
                return;
            }
            if let (Some(tree), Some(folder)) = (&tree, &folder) {
                tree.update(cx, |t, _| t.record_click(&section, folder));
            }
            run_action(&action, &emit, window, cx);
        }
    };

    let track_bounds = spec.section == THIS_MAC
        && !spec.never_current
        && is_current(&spec.item, context)
        && !context.rail;
    let style = RowStyle {
        depth,
        indent: spec.indent,
        disclosure,
        on_toggle,
        generic_folder_icon: spec.generic_folder_icon,
        trailing: spec.trailing.take(),
        tooltip: spec.tooltip.clone(),
        never_current: spec.never_current,
        icon: spec.glyph_icon,
        image: spec.image.clone(),
        dimmed: spec.dimmed,
    };
    let mut row = render_row(&spec.item, context, style, cx, on_click);
    if let Some(target) = spec.menu.clone() {
        let emit = emit.clone();
        row = row.on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            emit(
                SidebarEvent::ContextMenu {
                    position: event.position,
                    target: target.clone(),
                },
                cx,
            );
        });
    }
    if let (Some(folder), Some(tree), false) = (&spec.folder, &tree, spec.package) {
        row = takes_files(row, tree, spec.section.clone(), folder.clone(), closed, cx);
    }
    if let (true, Some(tree)) = (track_bounds, &tree) {
        let cell = tree.read(cx).current_row_bounds.clone();
        row = row.relative().child(
            canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        );
    }
    if let Some(decorate) = decorate {
        row = decorate(row);
    }
    let block = div().flex().flex_col().child(row);
    let Some(fold) = fold.filter(|_| !children.is_empty()) else {
        return block;
    };
    let children: Vec<Div> = children
        .iter()
        .map(|sub| {
            let child = spec.child(sub, depth + 1);
            self::block(child, depth + 1, context, emit, cx, None)
        })
        .collect();
    let children = context.motions.cascade(&fold, children);
    // The gap below the row belongs to them, so it opens and closes too.
    let list = div().flex().flex_col().pt(px(1.)).gap_px();
    block.child(unfold(motion, list.children(children)))
}

/// The notice for a click on an item that can't be looked at.
fn cant_open(path: &Path, error: &std::io::Error) -> String {
    let name = nf_core::places::abbreviate_home(path, &nf_core::places::home_dir());
    match error.kind() {
        std::io::ErrorKind::NotFound => tf!("“{name}” doesn't exist at the moment"),
        _ => {
            let e = nf_core::ops::sys::reason(error);
            tf!("Couldn't open “{name}”: {e}")
        }
    }
}

/// Run a row's click action.
pub fn run_action(action: &RowAction, emit: &Emit, window: &mut Window, cx: &mut App) {
    match action {
        RowAction::Navigate(location) => emit(SidebarEvent::Navigate(location.clone()), cx),
        RowAction::Open(path) => match crate::sidebar::store::is_folder(cx, path) {
            Some(true) => emit(SidebarEvent::Navigate(TabLocation::Local(path.clone())), cx),
            Some(false) => emit(SidebarEvent::OpenFile(path.clone()), cx),
            None => {
                // Not checked yet: look in the background, then act.
                let check = path.clone();
                let kind = cx
                    .background_executor()
                    .spawn(async move { std::fs::metadata(&check).map(|m| m.is_dir()) });
                let (path, emit) = (path.clone(), emit.clone());
                cx.spawn(async move |cx| {
                    let kind = kind.await;
                    cx.update(|cx| match kind {
                        Ok(true) => emit(SidebarEvent::Navigate(TabLocation::Local(path)), cx),
                        Ok(false) => emit(SidebarEvent::OpenFile(path), cx),
                        Err(e) => crate::notices::show(cx, cant_open(&path, &e)),
                    })
                    .ok();
                })
                .detach();
            }
        },
        RowAction::Run(run) => run(window, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_click_on_a_missing_item_says_so() {
        let path = nf_core::places::home_dir().join("Dropbox/Taxes");
        assert_eq!(
            cant_open(&path, &Error::from(ErrorKind::NotFound)),
            "“~/Dropbox/Taxes” doesn't exist at the moment"
        );
        let denied = cant_open(Path::new("/a"), &Error::from(ErrorKind::PermissionDenied));
        assert!(denied.starts_with("Couldn't open “/a”: "), "{denied}");
    }
}
