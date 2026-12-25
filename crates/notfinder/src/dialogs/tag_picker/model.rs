//! What the tag picker lists, and what its ticks change. Pure.

use std::collections::HashMap;

use nf_core::tags::{has, match_rank, name_key, same_name, Choices, Tag, TagChange};

/// Which of the items have a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    None,
    /// This many, but not all.
    Some(usize),
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Tag(Tag, Mark),
    Separator,
    /// "New Tag “name”".
    New(String),
}

impl Row {
    pub fn is_separator(&self) -> bool {
        matches!(self, Row::Separator)
    }
}

pub struct Model {
    /// How many items the picker is for.
    items: usize,
    /// The tags on the items, the user's others, the other colour tags.
    sections: [Vec<Tag>; 3],
    /// How many items had each tag when the picker opened, by name key.
    counts: HashMap<String, usize>,
    /// The tags all items get (`true`) or lose, in the order chosen.
    edits: Vec<(Tag, bool)>,
}

impl Model {
    /// `files`: the tags of each item.
    pub fn new(files: &[Vec<Tag>], choices: Choices) -> Model {
        let mut on_files: Vec<Tag> = Vec::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for tag in files.iter().flatten() {
            let count = counts.entry(name_key(&tag.name)).or_insert_with(|| {
                on_files.push(tag.clone());
                0
            });
            *count += 1;
        }
        let others = |tags: Vec<Tag>| -> Vec<Tag> {
            tags.into_iter()
                .filter(|t| !counts.contains_key(&name_key(&t.name)))
                .collect()
        };
        Model {
            items: files.len(),
            sections: [
                on_files.clone(),
                others(choices.own),
                others(choices.colors),
            ],
            counts,
            edits: Vec::new(),
        }
    }

    pub fn items(&self) -> usize {
        self.items
    }

    /// Which items had the tag when the picker opened.
    fn before(&self, name: &str) -> Mark {
        match self.counts.get(&name_key(name)) {
            None | Some(0) => Mark::None,
            Some(&n) if n < self.items => Mark::Some(n),
            Some(_) => Mark::All,
        }
    }

    pub fn mark(&self, name: &str) -> Mark {
        match self.edits.iter().find(|(t, _)| same_name(&t.name, name)) {
            Some((_, true)) => Mark::All,
            Some((_, false)) => Mark::None,
            None => self.before(name),
        }
    }

    /// Give the tag to all items, or take it off them if all have it.
    pub fn toggle(&mut self, tag: &Tag) {
        let on = self.mark(&tag.name) != Mark::All;
        self.edits.retain(|(t, _)| !same_name(&t.name, &tag.name));
        let nothing_new = if on { Mark::All } else { Mark::None };
        if self.before(&tag.name) != nothing_new {
            self.edits.push((tag.clone(), on));
        }
    }

    /// Give all items a tag that isn't in the list yet.
    pub fn create(&mut self, tag: Tag) {
        if !self.sections.iter().any(|tags| has(tags, &tag.name)) {
            self.sections[0].push(tag.clone());
            self.edits.push((tag, true));
        }
    }

    /// The rows for what was typed: everything in sections without a text,
    /// else the tags it is in, the closest first, and then a new tag of
    /// that name unless there is one.
    pub fn rows(&self, typed: &str) -> Vec<Row> {
        let row = |tag: &Tag| Row::Tag(tag.clone(), self.mark(&tag.name));
        let Some(new) = Tag::typed(typed, 0) else {
            let filled = self.sections.iter().filter(|tags| !tags.is_empty());
            let sections: Vec<Vec<Row>> = filled.map(|t| t.iter().map(row).collect()).collect();
            return sections.join(&Row::Separator);
        };
        let mut found: Vec<(u8, &Tag)> = self
            .sections
            .iter()
            .flatten()
            .filter_map(|tag| Some((match_rank(&tag.name, &new.name)?, tag)))
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        let known = found.first().is_some_and(|(rank, _)| *rank == 0);
        let mut rows: Vec<Row> = found.into_iter().map(|(_, tag)| row(tag)).collect();
        if !known {
            if !rows.is_empty() {
                rows.push(Row::Separator);
            }
            rows.push(Row::New(new.name));
        }
        rows
    }

    /// What the ticks change, `None` if nothing.
    pub fn change(&self) -> Option<TagChange> {
        let (add, remove): (Vec<_>, Vec<_>) = self.edits.iter().cloned().partition(|(_, on)| *on);
        TagChange::edit(
            add.into_iter().map(|(tag, _)| tag).collect(),
            remove.into_iter().map(|(tag, _)| tag.name).collect(),
        )
    }
}

/// The next row from `from` in direction `delta`, past separators; stays at
/// the ends. From nothing, ↓ starts at the top and ↑ at the bottom.
pub fn step(rows: &[Row], from: Option<usize>, delta: isize) -> Option<usize> {
    let selectable = |ix: &usize| !rows[*ix].is_separator();
    let next = match (from, delta > 0) {
        (None, true) => (0..rows.len()).find(selectable),
        (None, false) => (0..rows.len()).rev().find(selectable),
        (Some(ix), true) => (ix + 1..rows.len()).find(selectable),
        (Some(ix), false) => (0..ix.min(rows.len())).rev().find(selectable),
    };
    next.or(from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::tags::ColorNames;

    fn tag(name: &str, color: u8) -> Tag {
        Tag::new(name, color)
    }

    fn model(files: &[&[Tag]]) -> Model {
        let files: Vec<Vec<Tag>> = files.iter().map(|tags| tags.to_vec()).collect();
        let in_use = [tag("Active", 4), tag("Approved", 2), tag("Unpaid", 5)];
        let choices = Choices::new(&ColorNames::default(), &[], &in_use, &files, usize::MAX);
        Model::new(&files, choices)
    }

    /// "✓Red", "–Urgent", "Blue", "-", "+New".
    fn shown(model: &Model, typed: &str) -> Vec<String> {
        let rows = model.rows(typed).into_iter().map(|row| match row {
            Row::Tag(tag, Mark::None) => tag.name,
            Row::Tag(tag, Mark::Some(_)) => format!("–{}", tag.name),
            Row::Tag(tag, Mark::All) => format!("✓{}", tag.name),
            Row::Separator => "-".into(),
            Row::New(name) => format!("+{name}"),
        });
        rows.collect()
    }

    #[test]
    fn the_items_tags_come_first_then_own_ones_then_colours() {
        let red = tag("Red", 6);
        let urgent = tag("Urgent", 0);
        let model = model(&[&[urgent.clone(), red.clone()], &[red]]);
        assert_eq!(
            shown(&model, " "),
            [
                "–Urgent",
                "✓Red",
                "-",
                "Active",
                "Approved",
                "Unpaid",
                "-",
                "Orange",
                "Yellow",
                "Green",
                "Blue",
                "Purple",
                "Gray"
            ]
        );
        assert_eq!(model.mark("urgent"), Mark::Some(1));
    }

    #[test]
    fn typing_filters_and_offers_a_new_tag() {
        let model = model(&[&[tag("Not approved", 0)]]);
        // Those that start with it first.
        assert_eq!(
            shown(&model, "ap"),
            ["Approved", "✓Not approved", "-", "+ap"]
        );
        assert_eq!(shown(&model, " Work  shop"), ["+Work shop"]);
        // A name that is a tag already isn't offered as a new one.
        assert_eq!(shown(&model, "ACTIVE"), ["Active"]);
    }

    #[test]
    fn a_tag_some_have_goes_to_all_and_then_off_all() {
        let urgent = tag("Urgent", 6);
        let mut model = model(&[std::slice::from_ref(&urgent), &[]]);
        assert_eq!(model.change(), None);
        model.toggle(&urgent);
        assert_eq!(model.mark("Urgent"), Mark::All);
        assert_eq!(model.change(), Some(TagChange::Add(urgent.clone())));
        model.toggle(&urgent);
        assert_eq!(model.mark("Urgent"), Mark::None);
        assert_eq!(model.change(), Some(TagChange::Remove("Urgent".into())));
    }

    #[test]
    fn there_and_back_is_no_change() {
        let mut model = model(&[&[tag("Unpaid", 5)]]);
        for name in ["Unpaid", "Active"] {
            let tag = tag(name, 0);
            model.toggle(&tag);
            assert!(model.change().is_some());
            model.toggle(&tag);
            assert_eq!(model.change(), None);
        }
    }

    #[test]
    fn a_new_tag_is_listed_and_can_come_off_again() {
        let mut model = model(&[&[tag("Unpaid", 5)]]);
        let new = tag("Workshop", 3);
        model.create(new.clone());
        model.toggle(&tag("Unpaid", 5));
        assert_eq!(shown(&model, "")[..2], ["Unpaid", "✓Workshop"]);
        assert_eq!(
            model.change(),
            Some(TagChange::Edit {
                add: vec![new.clone()],
                remove: vec!["Unpaid".into()],
            })
        );
        model.toggle(&new);
        assert_eq!(shown(&model, "")[..2], ["Unpaid", "Workshop"]);
        assert_eq!(model.change(), Some(TagChange::Remove("Unpaid".into())));
    }

    #[test]
    fn stepping_skips_separators_and_stops_at_the_ends() {
        let rows = [
            Row::New("a".into()),
            Row::Separator,
            Row::New("b".into()),
            Row::New("c".into()),
        ];
        assert_eq!(step(&rows, None, 1), Some(0));
        assert_eq!(step(&rows, None, -1), Some(3));
        assert_eq!(step(&rows, Some(0), 1), Some(2));
        assert_eq!(step(&rows, Some(2), -1), Some(0));
        assert_eq!(step(&rows, Some(3), 1), Some(3));
        assert_eq!(step(&rows, Some(0), -1), Some(0));
        assert_eq!(step(&[], None, 1), None);
    }
}
