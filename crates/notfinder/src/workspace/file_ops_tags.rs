//! Finder tags (spec 21 group 5, spec 40 F38): the Tags submenu, the tag
//! picker of the Tags column and the inspector, and changing tags as an
//! undoable job.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AppContext, Bounds, Context, Entity, Point, Window};
use nf_core::entry::display_name;
use nf_core::ops::journal::items;
use nf_core::ops::tagging;
use nf_core::tags::{on_all, Tag, TagChange};
use nf_i18n::{tf, tr};

use super::file_ops::pointer_position;
use super::file_ops_menu::{command, item, MenuFacts};
use super::overlays::Placement;
use super::Workspace;
use crate::actions::file_ops::{Command, TagPlace};
use crate::dialogs::new_tag::NewTagDialog;
use crate::dialogs::tag_picker::TagPicker;
use crate::listing::Listing;
use crate::ops::{history, messages, run_job};
use crate::tags::TagFacts;
use crate::ui::menu_model::Dot;
use crate::ui::{MenuEntry, MenuItem};

/// Tags ›: the colour tags, the user's own, New Tag… and Remove All Tags.
/// A tag all targets have is ticked, and choosing it takes it off them.
pub(super) fn menu(facts: &MenuFacts) -> MenuEntry {
    let tags = &facts.tags;
    let on_targets = tags.on_targets.as_deref();
    let entry = |tag: &Tag| {
        let ticked = on_targets.is_some_and(|files| on_all(files, &tag.name));
        let change = if ticked {
            TagChange::Remove(tag.name.clone())
        } else {
            TagChange::Add(tag.clone())
        };
        MenuEntry::Item(
            MenuItem::new(tag.name.clone(), command(facts, Command::Tag(change)))
                .checked(ticked)
                .dot(crate::tags::rgb(tag.color).map_or(Dot::Hollow, Dot::Color)),
        )
    };
    let mut entries: Vec<MenuEntry> = tags.choices.colors.iter().map(entry).collect();
    entries.push(MenuEntry::Separator);
    entries.extend(tags.choices.own.iter().map(entry));
    entries.push(MenuEntry::Separator);
    entries.push(item(tr("New Tag…"), facts, Command::NewTag));
    // Unknown tags may be there to remove.
    let any = on_targets.is_none_or(|files| files.iter().any(|tags| !tags.is_empty()));
    entries.push(MenuEntry::Item(
        MenuItem::new(
            tr("Remove All Tags"),
            command(facts, Command::Tag(TagChange::RemoveAll)),
        )
        .enabled(any),
    ));
    MenuEntry::submenu(tr("Tags"), entries)
}

impl Workspace {
    /// Add or remove tags on `targets`.
    pub(super) fn change_tags(
        &mut self,
        targets: Vec<PathBuf>,
        change: TagChange,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        let job = change.clone();
        run_job(
            cx,
            tf!("Changing the tags of {}", items(targets.len())),
            move |_, cancel| {
                tagging::change_tags(&targets, &job, &crate::tags::color_names(), cancel)
            },
            move |done, cx| {
                let changed = done.record.steps.len();
                history::record(cx, done.record);
                if changed > 0 {
                    for tag in change.added() {
                        crate::tags::note_added(tag, cx);
                    }
                }
                match messages::problems_text(&done.failures) {
                    Some(text) => crate::notices::show_error(cx, text),
                    None => crate::status_bar::flash(
                        cx,
                        messages::tag_flash(&change, changed),
                        crate::status_bar::FLASH_DURATION,
                    ),
                }
                ws.update(cx, |ws, cx| ws.refresh_panes(cx)).ok();
            },
        );
    }

    /// New Tag…: ask for the name and colour, then add it to `targets`.
    pub(super) fn show_new_tag(
        &mut self,
        targets: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_use = crate::tags::in_use(cx);
        let gather = cx
            .background_executor()
            .spawn(async move { crate::tags::gather(&[], &in_use, usize::MAX).choices });
        cx.spawn_in(window, async move |this, cx| {
            let choices = gather.await;
            this.update_in(cx, |ws, window, cx| {
                let this = cx.entity().downgrade();
                let label = match targets.as_slice() {
                    [one] => nf_i18n::quoted(&display_name(one)),
                    _ => items(targets.len()),
                };
                let add = move |tag, cx: &mut gpui::App| {
                    this.update(cx, |ws, cx| {
                        ws.change_tags(targets, TagChange::Add(tag), cx)
                    })
                    .ok();
                };
                let dialog = cx.new(|cx| NewTagDialog::new(label, choices, add, window, cx));
                ws.show_overlay(dialog, Placement::Modal, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The tag picker for `targets`: at an item's Tags cell (the cell's
    /// button, or ⌃T) or at the inspector's Tags row (its button). The
    /// listing and the inspector show what the ticks change; the files
    /// change when the picker closes.
    pub(super) fn edit_tags(
        &mut self,
        targets: Vec<PathBuf>,
        place: TagPlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if super::trash_menu::is_for(&targets) {
            crate::notices::show(cx, tr("Tags can't be changed in the Trash"));
            return;
        }
        let mut in_use = crate::tags::in_use(cx);
        let listing = self.active_listing(cx);
        if let Some(listing) = &listing {
            listing.update(cx, |l, cx| {
                l.cancel_rename(cx);
                if let TagPlace::Item(at) = &place {
                    l.show_for_tag_edit(at, cx);
                }
                in_use.extend(l.tags_in_listing());
            });
        }
        let gather = cx.background_executor().spawn(async move {
            let facts = crate::tags::gather(&targets, &in_use, usize::MAX);
            (targets, facts)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (targets, facts) = gather.await;
            this.update_in(cx, |ws, window, cx| {
                if ws.active_listing(cx) != listing {
                    return; // Another tab came to the front meanwhile.
                }
                ws.show_tag_picker(targets, place, facts, listing, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn show_tag_picker(
        &mut self,
        targets: Vec<PathBuf>,
        place: TagPlace,
        facts: TagFacts,
        listing: Option<Entity<Listing>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (at, panel) = match place {
            TagPlace::Item(at) => (Some(at), None),
            TagPlace::Information(panel) => (None, panel.upgrade()),
        };
        let mut cell = None;
        if let Some(panel) = &panel {
            let bounds = targets
                .first()
                .and_then(|path| panel.read(cx).tags_bounds(path));
            if bounds.is_none() {
                return; // It shows another item meanwhile.
            }
            cell = bounds;
            panel.update(cx, |p, cx| p.set_editing_tags(true, cx));
        }
        let mut listed = vec![Vec::new(); targets.len()];
        if let Some(listing) = &listing {
            listing.update(cx, |l, cx| {
                let bounds = at.as_ref().and_then(|at| l.tag_edit_bounds(at, cx));
                cell = cell.take().or(bounds.map(|b| Rc::new(Cell::new(b))));
                if facts.on_targets.is_none() {
                    listed = l.listed_tags(&targets);
                }
                l.start_tag_edit(at, &targets, cx);
            });
        }
        self.inspector.update(cx, |i, _| i.start_tag_edit(&targets));
        let cell = cell.unwrap_or_else(|| {
            let pointer = Bounds::new(pointer_position(window), Default::default());
            Rc::new(Cell::new(pointer))
        });
        let files = facts.on_targets.unwrap_or(listed);
        let label = match targets.as_slice() {
            [one] => display_name(one),
            _ => items(targets.len()),
        };
        let listing = listing.map(|l| l.downgrade());
        let inspector = self.inspector.downgrade();
        let panel = panel.map(|p| p.downgrade());
        let preview = {
            let (listing, inspector) = (listing.clone(), inspector.clone());
            move |change: Option<TagChange>, cx: &mut gpui::App| {
                if let Some(listing) = &listing {
                    let change = change.clone();
                    listing.update(cx, |l, cx| l.preview_tags(change, cx)).ok();
                }
                inspector
                    .update(cx, |i, cx| i.preview_tags(change, cx))
                    .ok();
            }
        };
        let ws = cx.entity().downgrade();
        let save = move |change: Option<TagChange>, cx: &mut gpui::App| {
            if let Some(listing) = &listing {
                listing
                    .update(cx, |l, cx| l.end_tag_edit(change.as_ref(), cx))
                    .ok();
            }
            inspector
                .update(cx, |i, cx| i.end_tag_edit(change.as_ref(), cx))
                .ok();
            if let Some(panel) = &panel {
                panel.update(cx, |p, cx| p.set_editing_tags(false, cx)).ok();
            }
            if let Some(change) = change {
                ws.update(cx, |ws, cx| ws.change_tags(targets, change, cx))
                    .ok();
            }
        };
        let choices = facts.choices;
        let picker =
            cx.new(|cx| TagPicker::new(label, &files, choices, cell, preview, save, window, cx));
        self.show_overlay(picker, Placement::At(Point::default()), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::file_ops::FileCommand;
    use crate::workspace::file_ops_menu::tests::facts;
    use nf_core::tags::{Choices, ColorNames};

    fn entries(on_targets: Option<Vec<Vec<Tag>>>) -> Vec<MenuEntry> {
        let mut facts = facts(&["/d/a", "/d/b"]);
        let in_use = [Tag::new("Client A", 4), Tag::new("Later", 0)];
        facts.tags = TagFacts {
            choices: Choices::new(
                &ColorNames::default(),
                &[],
                &in_use,
                on_targets.as_deref().unwrap_or_default(),
                nf_core::tags::MAX_OWN_TAGS,
            ),
            on_targets,
        };
        match menu(&facts) {
            MenuEntry::Submenu { entries, .. } => entries,
            _ => panic!("not a submenu"),
        }
    }

    fn find<'a>(entries: &'a [MenuEntry], label: &str) -> (&'a MenuItem, Command) {
        entries
            .iter()
            .find_map(|e| match e {
                MenuEntry::Item(i) if i.label == label => {
                    let action = i.action.as_any().downcast_ref::<FileCommand>()?;
                    Some((i, action.command.clone()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label}"))
    }

    #[test]
    fn a_tag_on_all_targets_is_ticked_and_comes_off() {
        let red = Tag::new("Red", 6);
        let client = Tag::new("Client A", 4);
        let menu = entries(Some(vec![vec![red.clone(), client.clone()], vec![red]]));
        let (item, action) = find(&menu, "Red");
        assert!(item.checked);
        assert_eq!(item.dot, Some(Dot::Color(0xFF3B30)));
        assert_eq!(action, Command::Tag(TagChange::Remove("Red".into())));
        // On one of two: no tick, and choosing it adds it to the other.
        let (item, action) = find(&menu, "Client A");
        assert!(!item.checked);
        assert_eq!(action, Command::Tag(TagChange::Add(client)));
        assert_eq!(find(&menu, "Later").0.dot, Some(Dot::Hollow));
        assert_eq!(find(&menu, "New Tag…").1, Command::NewTag);
        assert!(find(&menu, "Remove All Tags").0.enabled);
    }

    #[test]
    fn remove_all_needs_tags_unless_they_are_unknown() {
        let untagged = entries(Some(vec![Vec::new(), Vec::new()]));
        assert!(!find(&untagged, "Remove All Tags").0.enabled);
        let unknown = entries(None);
        assert!(find(&unknown, "Remove All Tags").0.enabled);
        assert!(!find(&unknown, "Red").0.checked);
    }
}
