//! From what was read of the two folders to the rows on screen (spec 44
//! "Rows"): lay out the items, filter and sort them, hand them to both
//! lists. Large folders take their time on a background thread.

use std::sync::Arc;
use std::time::Instant;

use gpui::Context;
use nf_core::compare::{lay_out, CompareBy, Layout, Options, Side, Unfinished};
use nf_core::ListError;
use nf_i18n::tf;

use super::rows::{self, Arranged, Arrangement, List};
use super::{labels, Comparison};
use crate::listing::ComparedRows;
use crate::notices;

/// More items than this are arranged on a background thread.
const SYNC_LIMIT: usize = 5_000;

impl Comparison {
    fn arrangement(&self, cx: &Context<Self>) -> Arrangement {
        let prefs = &crate::prefs::prefs(cx).listing;
        let listings = [&self.sides[0].listing, &self.sides[1].listing].map(|l| l.read(cx));
        Arrangement {
            sort: self.sort,
            folders_first: prefs.folders_first,
            show_hidden: prefs.show_hidden_files,
            parent: listings.iter().all(|l| l.has_parent_row(cx)),
            only_differences: self.only_differences,
            by_contents: self.contents.rows_by_contents(),
            filters: listings.map(|l| l.filter_spec()),
        }
    }

    /// Something new was read, or other items are wanted.
    pub(super) fn lay_out_again(&mut self, cx: &mut Context<Self>) {
        self.layout = None;
        self.arrange(cx);
    }

    /// Put the two folders next to each other, once both were read.
    pub(super) fn arrange(&mut self, cx: &mut Context<Self>) {
        let [Some(master), Some(copy)] = [0, 1].map(|ix| self.sides[ix].read.clone()) else {
            return;
        };
        self.arrange_generation += 1;
        self.arranging.get_or_insert_with(Instant::now);
        if let Some(layout) = self.layout.clone() {
            self.arrange_rows(&layout, cx);
            return;
        }
        self.subfolders.news = false;
        let inside = self.subfolders.found.clone();
        let with_subfolders = self.with_subfolders;
        let contents = self.contents.for_rows();
        let items = master.entries.len() + copy.entries.len() + inside.len();
        let lay_out = move || {
            let files = contents.as_ref().map(|contents| contents.files());
            let options = Options {
                by: match &files {
                    Some(files) => CompareBy::Contents(files),
                    None => CompareBy::DateAndSize,
                },
                ..Default::default()
            };
            Arc::new(lay_out(&master, &copy, &inside, with_subfolders, &options))
        };
        if items <= SYNC_LIMIT {
            let layout = lay_out();
            self.layout = Some(layout.clone());
            self.arrange_rows(&layout, cx);
            return;
        }
        let generation = self.arrange_generation;
        let task = cx.background_executor().spawn(async move { lay_out() });
        self.arrange_task = Some(cx.spawn(async move |this, cx| {
            let layout = task.await;
            this.update(cx, |this, cx| {
                if this.arrange_generation == generation && !this.paused {
                    this.layout = Some(layout.clone());
                    this.arrange_rows(&layout, cx);
                }
            })
            .ok();
        }));
    }

    /// Filter and sort the items of `layout`, and show them.
    fn arrange_rows(&mut self, layout: &Layout, cx: &mut Context<Self>) {
        self.unread = layout.unread;
        // Everything else that is known about the items.
        let known = [0, 1].map(|ix| {
            let (side, listing) = (layout.sides[ix].clone(), self.sides[ix].listing.clone());
            Side {
                entries: listing.update(cx, |l, cx| l.with_known_facts(side.entries, cx)),
                ..side
            }
        });
        let how = self.arrangement(cx);
        let comparison = layout.comparison.clone();
        if comparison.pairs.len() <= SYNC_LIMIT {
            let arranged = rows::arrange(&known, comparison, &how);
            self.show(arranged, known, &how, cx);
            return;
        }
        let generation = self.arrange_generation;
        let task = cx.background_executor().spawn(async move {
            let arranged = rows::arrange(&known, comparison, &how);
            (arranged, known, how)
        });
        self.arrange_task = Some(cx.spawn(async move |this, cx| {
            let (arranged, known, how) = task.await;
            this.update(cx, |this, cx| {
                if this.arrange_generation == generation && !this.paused {
                    this.show(arranged, known, &how, cx);
                }
            })
            .ok();
        }));
    }

    /// Show `known`, arranged as `how` says.
    fn show(
        &mut self,
        arranged: Arranged,
        known: [Side; 2],
        how: &Arrangement,
        cx: &mut Context<Self>,
    ) {
        let all_same = arranged.all_same();
        let filters_need_media = how.filters.iter().any(|filter| filter.needs_media());
        let lists = [&arranged.master, &arranged.copy];
        for ((side, list), known) in self.sides.iter().zip(lists).zip(known) {
            let List {
                order,
                rows,
                listed,
                ..
            } = list.clone();
            let rows = ComparedRows {
                entries: known.entries,
                order,
                rows,
                listed,
                hint: list.hint(all_same),
                filters_need_media,
                subfolders: self.with_subfolders,
                settled: side.job.is_none(),
                settled_inside: self.subfolders.is_settled() && !self.subfolders.news,
            };
            let sort = self.sort;
            side.listing
                .update(cx, |l, cx| l.show_compared(rows, sort, cx));
        }
        self.shown = Some(arranged);
        self.arrange_cost = self
            .arranging
            .take()
            .map_or(self.arrange_cost, |s| s.elapsed());
        if self.subfolders.job.is_none() {
            // Something was found meanwhile. A job shows it itself.
            self.show_news(cx);
        }
        self.tell_error(cx);
        cx.notify();
    }

    /// The error toast while a folder couldn't be read. It says that this
    /// doesn't mean "missing".
    pub(super) fn tell_error(&mut self, cx: &mut Context<Self>) {
        let failed =
            self.sides
                .iter()
                .find_map(|side| match side.read.as_ref()?.unfinished.as_ref()? {
                    Unfinished::Failed(error) => Some((side, error)),
                    Unfinished::Stopped => None,
                });
        let Some((side, error)) = failed else {
            self.dismiss_error(cx);
            return;
        };
        if self.error.is_some() {
            return; // Said already.
        }
        let name = nf_core::entry::display_name(&side.folder);
        let reason = match (error, &side.drive) {
            // It probably isn't connected any more.
            (ListError::NotFound, Some(Some(drive))) => {
                tf!("“{name}” on “{drive}” can't be reached. Is the drive still connected?")
            }
            _ => error.message(&name),
        };
        let n = self.shown.as_ref().map_or(0, |s| s.not_compared);
        let text = match n {
            0 => reason,
            1 => tf!("{reason} 1 item couldn't be compared. That doesn't mean that it is missing."),
            _ => {
                let n = labels::number(n);
                tf!("{reason} {n} items couldn't be compared. That doesn't mean that they are missing.")
            }
        };
        self.error = Some(notices::show_owned_error(cx, text));
    }

    pub(super) fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.error.take() {
            notices::dismiss_error(cx, id);
        }
    }
}
