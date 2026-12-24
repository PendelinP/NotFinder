//! The rows of the List view: the optional ".." row, then the items, split
//! into sections when grouping is on (spec 12 "Group by Kind", or by date
//! in Recents, spec 40 F27). Each section after the first is preceded by an empty spacer row,
//! then a header row. Pure: maps between display rows and item indices.

use nf_core::group::SectionRun;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The ".." row.
    Parent,
    /// The header of the section run with this index.
    Header(usize),
    /// The empty row before a section header.
    Spacer,
    /// The item at this display index.
    Item(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct RowMap<'a> {
    parent: bool,
    len: usize,
    /// Section runs (contiguous, in display order) when grouped.
    runs: Option<&'a [SectionRun]>,
}

impl<'a> RowMap<'a> {
    pub fn new(parent: bool, len: usize, runs: Option<&'a [SectionRun]>) -> Self {
        RowMap {
            parent,
            len,
            runs: runs.filter(|r| !r.is_empty()),
        }
    }

    fn offset(&self) -> usize {
        usize::from(self.parent)
    }

    fn header_row(&self, k: usize, run: &SectionRun) -> usize {
        self.offset() + run.start + 2 * k
    }

    pub fn row_count(&self) -> usize {
        match self.runs {
            Some(runs) => self.offset() + self.len + 2 * runs.len() - 1,
            None => self.offset() + self.len,
        }
    }

    pub fn row(&self, row: usize) -> Row {
        if row < self.offset() {
            return Row::Parent;
        }
        let Some(runs) = self.runs else {
            return Row::Item(row - self.offset());
        };
        for (k, run) in runs.iter().enumerate() {
            let header = self.header_row(k, run);
            if k > 0 && row + 1 == header {
                return Row::Spacer;
            }
            if row == header {
                return Row::Header(k);
            }
            if row < header + 1 + run.len {
                return Row::Item(run.start + row - header - 1);
            }
        }
        Row::Spacer
    }

    /// Whether "Alternate row colors" shades this row (spec 40 F39): every
    /// second row, counted from the top of the list and anew after each
    /// section header. Only items are shaded.
    pub fn is_alternate(&self, row: usize) -> bool {
        let Row::Item(ix) = self.row(row) else {
            return false;
        };
        let start = self
            .runs
            .and_then(|runs| runs.iter().rfind(|r| r.start <= ix))
            .map(|run| run.start);
        match start {
            Some(start) => (ix - start) % 2 == 1,
            None => row % 2 == 1,
        }
    }

    /// The display row of the item at display index `ix`.
    pub fn row_of_item(&self, ix: usize) -> usize {
        let Some(runs) = self.runs else {
            return self.offset() + ix;
        };
        let k = runs
            .iter()
            .position(|r| ix < r.start + r.len)
            .unwrap_or(runs.len() - 1);
        self.offset() + ix + 2 * k + 1
    }

    /// The items whose rows lie in `first..=last` (rows outside the list
    /// are clamped), as an inclusive range of display indices.
    pub fn items_in_rows(&self, first: usize, last: usize) -> Option<(usize, usize)> {
        if self.len == 0 || first > last {
            return None;
        }
        let rows = self.row_count();
        let last = last.min(rows.saturating_sub(1));
        let lo = (first..=last).find_map(|r| match self.row(r) {
            Row::Item(ix) => Some(ix),
            _ => None,
        })?;
        let hi = (first..=last).rev().find_map(|r| match self.row(r) {
            Row::Item(ix) => Some(ix),
            _ => None,
        })?;
        Some((lo, hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::group::{Group, Section};

    fn runs() -> Vec<SectionRun> {
        vec![
            SectionRun {
                group: Group::Kind(Section::Folders),
                start: 0,
                len: 2,
            },
            SectionRun {
                group: Group::Kind(Section::Images),
                start: 2,
                len: 1,
            },
        ]
    }

    #[test]
    fn plain_rows() {
        let map = RowMap::new(true, 3, None);
        assert_eq!(map.row_count(), 4);
        assert_eq!(map.row(0), Row::Parent);
        assert_eq!(map.row(1), Row::Item(0));
        assert_eq!(map.row_of_item(2), 3);
        assert_eq!(map.items_in_rows(0, 1), Some((0, 0)));
        assert_eq!(map.items_in_rows(0, 99), Some((0, 2)));
    }

    #[test]
    fn grouped_rows() {
        let runs = runs();
        let map = RowMap::new(true, 3, Some(&runs));
        // .., Folders header, a, b, spacer, Images header, c
        assert_eq!(map.row_count(), 7);
        let rows: Vec<Row> = (0..7).map(|r| map.row(r)).collect();
        assert_eq!(
            rows,
            vec![
                Row::Parent,
                Row::Header(0),
                Row::Item(0),
                Row::Item(1),
                Row::Spacer,
                Row::Header(1),
                Row::Item(2),
            ]
        );
        for ix in 0..3 {
            assert_eq!(map.row(map.row_of_item(ix)), Row::Item(ix));
        }
        // Headers and spacers are skipped.
        assert_eq!(map.items_in_rows(4, 5), None);
        assert_eq!(map.items_in_rows(3, 6), Some((1, 2)));
    }

    fn alternate_rows(map: RowMap) -> Vec<usize> {
        (0..map.row_count())
            .filter(|&r| map.is_alternate(r))
            .collect()
    }

    #[test]
    fn every_second_row_alternates() {
        assert_eq!(alternate_rows(RowMap::new(false, 5, None)), vec![1, 3]);
        // The ".." row is the first, plain one.
        assert_eq!(alternate_rows(RowMap::new(true, 4, None)), vec![1, 3]);
    }

    #[test]
    fn alternating_starts_over_in_each_section() {
        let run = |section, start, len| SectionRun {
            group: Group::Kind(section),
            start,
            len,
        };
        let runs = [run(Section::Folders, 0, 3), run(Section::Images, 3, 2)];
        // .., Folders header, a, B, c, spacer, Images header, d, E
        assert_eq!(
            alternate_rows(RowMap::new(true, 5, Some(&runs))),
            vec![3, 8]
        );
        // Folders header, a, B, c, spacer, Images header, d, E
        assert_eq!(
            alternate_rows(RowMap::new(false, 5, Some(&runs))),
            vec![2, 7]
        );
    }

    #[test]
    fn empty_listing() {
        let map = RowMap::new(false, 0, None);
        assert_eq!(map.row_count(), 0);
        assert_eq!(map.items_in_rows(0, 3), None);
    }
}
