//! The rows of the List view: the optional ".." row, then the items, split
//! into sections when grouping is on (spec 12 "Group by Kind", or by date
//! in Recents, spec 40 F27). Each section after the first is preceded by an empty spacer row,
//! then a header row. While two folders are compared (spec 44), gaps stand
//! where the other folder has an item. Pure: maps between display rows and
//! item indices.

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
    /// Only the other folder has an item here.
    Gap(Gap),
}

/// Why a compared folder has nothing in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Missing,
    /// It may be there: the folder couldn't be read to its end.
    Unread,
    /// It may be there: the user stopped the comparison.
    Stopped,
}

/// The rows of a folder that is compared with another one: each row holds
/// the same item on both sides, or a gap (spec 44).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlignedRows {
    /// The lists start with the ".." row.
    pub parent: bool,
    rows: Vec<Row>,
    /// The row of each item.
    of_item: Vec<usize>,
}

impl AlignedRows {
    /// The rows after ".." from the top: `None` is an item, the next one of
    /// the display order.
    pub fn new(parent: bool, rows: impl IntoIterator<Item = Option<Gap>>) -> Self {
        let mut aligned = AlignedRows {
            parent,
            ..Default::default()
        };
        for gap in rows {
            let row = match gap {
                Some(gap) => Row::Gap(gap),
                None => {
                    aligned.of_item.push(aligned.rows.len());
                    Row::Item(aligned.of_item.len() - 1)
                }
            };
            aligned.rows.push(row);
        }
        aligned
    }

    /// The rows after ".." again, as given to [`AlignedRows::new`].
    #[cfg(test)]
    pub fn gaps(&self) -> impl Iterator<Item = Option<Gap>> + '_ {
        self.rows.iter().map(|row| match row {
            Row::Gap(gap) => Some(*gap),
            _ => None,
        })
    }

    /// How many rows there are without "..".
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RowMap<'a> {
    parent: bool,
    len: usize,
    /// Section runs (contiguous, in display order) when grouped.
    runs: Option<&'a [SectionRun]>,
    /// The rows while the folder is compared.
    aligned: Option<&'a AlignedRows>,
}

impl<'a> RowMap<'a> {
    pub fn new(parent: bool, len: usize, runs: Option<&'a [SectionRun]>) -> Self {
        RowMap {
            parent,
            len,
            runs: runs.filter(|r| !r.is_empty()),
            aligned: None,
        }
    }

    pub fn aligned(rows: &'a AlignedRows) -> Self {
        RowMap {
            aligned: Some(rows),
            ..RowMap::new(rows.parent, rows.of_item.len(), None)
        }
    }

    fn offset(&self) -> usize {
        usize::from(self.parent)
    }

    fn header_row(&self, k: usize, run: &SectionRun) -> usize {
        self.offset() + run.start + 2 * k
    }

    pub fn row_count(&self) -> usize {
        if let Some(aligned) = self.aligned {
            return self.offset() + aligned.len();
        }
        match self.runs {
            Some(runs) => self.offset() + self.len + 2 * runs.len() - 1,
            None => self.offset() + self.len,
        }
    }

    pub fn row(&self, row: usize) -> Row {
        if row < self.offset() {
            return Row::Parent;
        }
        if let Some(aligned) = self.aligned {
            let row = aligned.rows.get(row - self.offset());
            return row.copied().unwrap_or(Row::Spacer);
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
        if let Some(aligned) = self.aligned {
            let row = aligned.of_item.get(ix).copied();
            return self.offset() + row.unwrap_or(aligned.len());
        }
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

    /// Two compared folders: the second row is only on the other side.
    #[test]
    fn aligned_rows_have_gaps() {
        let rows = [None, Some(Gap::Missing), None, Some(Gap::Unread)];
        let aligned = AlignedRows::new(true, rows);
        let map = RowMap::aligned(&aligned);
        assert_eq!((map.row_count(), aligned.len()), (5, 4));
        let rows: Vec<Row> = (0..6).map(|r| map.row(r)).collect();
        assert_eq!(
            rows,
            [
                Row::Parent,
                Row::Item(0),
                Row::Gap(Gap::Missing),
                Row::Item(1),
                Row::Gap(Gap::Unread),
                Row::Spacer,
            ]
        );
        for ix in 0..2 {
            assert_eq!(map.row(map.row_of_item(ix)), Row::Item(ix));
        }
        // A rubber band over a gap takes the items around it.
        assert_eq!(map.items_in_rows(2, 2), None);
        assert_eq!(map.items_in_rows(1, 4), Some((0, 1)));
        // Both sides shade the same rows, whatever is a gap on them.
        assert_eq!(alternate_rows(map), [1, 3]);
        let without_parent = AlignedRows::new(false, [Some(Gap::Missing), None]);
        assert_eq!(RowMap::aligned(&without_parent).row(1), Row::Item(0));
    }

    #[test]
    fn empty_listing() {
        let map = RowMap::new(false, 0, None);
        assert_eq!(map.row_count(), 0);
        assert_eq!(map.items_in_rows(0, 3), None);
    }
}
