//! Finder tags (spec 21 group 5, spec 40 F38): the Tags submenu, and
//! adding and removing tags as an undoable job.

use std::path::PathBuf;

use gpui::{AppContext, Context, Window};
use nf_core::ops::journal::items;
use nf_core::ops::tagging;
use nf_core::tags::{on_all, Tag, TagChange};

use super::file_ops_menu::{command, item, MenuFacts};
use super::overlays::Placement;
use super::Workspace;
use crate::actions::file_ops::Command;
use crate::dialogs::new_tag::NewTagDialog;
use crate::ops::{history, messages, run_job};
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
    entries.push(item("New Tag…", facts, Command::NewTag));
    // Unknown tags may be there to remove.
    let any = on_targets.is_none_or(|files| files.iter().any(|tags| !tags.is_empty()));
    entries.push(MenuEntry::Item(
        MenuItem::new(
            "Remove All Tags",
            command(facts, Command::Tag(TagChange::RemoveAll)),
        )
        .enabled(any),
    ));
    MenuEntry::submenu("Tags", entries)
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
            format!("Changing the tags of {}", items(targets.len())),
            move |_, cancel| {
                tagging::change_tags(&targets, &job, &crate::tags::color_names(), cancel)
            },
            move |done, cx| {
                let changed = done.record.steps.len();
                history::record(cx, done.record);
                if let TagChange::Add(tag) = &change {
                    if changed > 0 {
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
            .spawn(async move { crate::tags::gather(&[], &in_use).choices });
        cx.spawn_in(window, async move |this, cx| {
            let choices = gather.await;
            this.update_in(cx, |ws, window, cx| {
                let this = cx.entity().downgrade();
                let label = match targets.as_slice() {
                    [one] => messages::quoted(&nf_core::entry::display_name(one)),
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::file_ops::FileCommand;
    use crate::tags::TagFacts;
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
