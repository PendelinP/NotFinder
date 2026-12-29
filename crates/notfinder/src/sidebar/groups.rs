//! Groups (spec 13 "Groups"): with "Sidebar groups" on, every group is a
//! section of its own: a header with the group's name (right-click: New
//! Group / Delete Group) and its members (right-click: Remove from Group).
//! Groups are created from the right-click menu of empty sidebar space
//! (`group_dialog.rs`); items are added from the listing's context menu
//! (`menus::item_entries`). Dragging a group's header moves all groups, as
//! one section (spec 40 F40). In the rail each group is a divider followed by
//! its members' icons.

use gpui::{
    div, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};
use nf_i18n::tr;

use super::header::{empty_hint, rail_divider, render_header, Header};
use super::motion::{unfold, Fold};
use super::reorder::movable_in;
use super::store;
use super::tree::{rows, RowAction, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection, SidebarTarget};
use crate::pane::TabLocation;

/// The key a group's folded state and tree expansion are stored under.
pub fn group_key(name: &str) -> String {
    format!("group:{name}")
}

pub struct Groups {
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Groups {}

impl Groups {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Groups {
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for Groups {
    fn id(&self) -> &'static str {
        "groups"
    }

    fn title(&self) -> SharedString {
        tr("Groups").into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        crate::prefs::prefs(cx).sidebar.groups_enabled && !store::store(cx).groups.groups.is_empty()
    }

    fn draws_own_headers(&self) -> bool {
        true
    }
}

impl Render for Groups {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let groups = store::store(cx).groups.groups.clone();
        let rail = self.context.rail;
        let mut column = div().flex().flex_col();
        let mut first = true;
        for group in &groups {
            let key = group_key(&group.name);
            let motion = self.context.motions.get(&Fold::section(&key));
            if rail {
                // Empty groups have nothing to show in the rail.
                if group.members.is_empty() {
                    continue;
                }
                if !first {
                    column = column.child(rail_divider(cx));
                }
                first = false;
            } else {
                let header = render_header(
                    Header {
                        key: key.clone().into(),
                        title: group.name.clone().into(),
                        accessory: None,
                        menu: Some((SidebarTarget::GroupHeader(group.name.clone()), emit.clone())),
                        motions: self.context.motions.clone(),
                    },
                    cx,
                );
                // Any of them moves the whole section (F40).
                column = column.child(match self.context.sidebar.clone() {
                    Some(sidebar) => movable_in(sidebar, self.id(), self.title())(header),
                    None => header,
                });
                // A group that is closing still shows its members.
                if motion.is_none() && crate::prefs::prefs(cx).sidebar.is_collapsed(&key) {
                    continue;
                }
            }
            let mut children = Vec::new();
            for path in &group.members {
                let item = SidebarItem {
                    id: SharedString::from(format!("{key}-member-{}", path.display())).into(),
                    label: super::places::path_label(path, cx).into(),
                    path: Some(path.clone()),
                    glyph: None,
                    location: TabLocation::Local(path.clone()),
                };
                let mut spec = RowSpec::new(key.clone(), item, RowAction::Open(path.clone()))
                    .with_menu(SidebarTarget::GroupMember {
                        group: group.name.clone(),
                        path: path.clone(),
                    });
                spec.package = store::is_package(cx, path);
                if store::is_folder(cx, path) == Some(true) {
                    spec.folder = Some(path.clone());
                }
                children.push(rows(spec, &self.context, &emit, cx, |row| row));
            }
            if group.members.is_empty() && !rail {
                children.push(empty_hint(tr("Right-click a file to add it"), cx));
            }
            column = column.child(unfold(motion, self.context.column(&key, children)));
        }
        column
    }
}
