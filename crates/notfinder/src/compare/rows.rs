//! What the two lists and the results between them show (spec 44 "Rows"),
//! worked out from what was read of both folders. Pure, so that large
//! folders can be arranged on a background thread.

use std::sync::Arc;

use nf_core::compare::{Comparison, Pair, Side, Status, Summary, ToCopy, Unfinished};
use nf_core::SortSpec;
use nf_i18n::tr;

use crate::listing::{AlignedRows, FilterSpec, Gap};

/// How the user wants to see the comparison.
#[derive(Clone)]
pub struct Arrangement {
    pub sort: SortSpec,
    pub folders_first: bool,
    pub show_hidden: bool,
    /// The lists start with the ".." row.
    pub parent: bool,
    /// Hide what is the same.
    pub only_differences: bool,
    /// The results go by what is in the files.
    pub by_contents: bool,
    /// The filters of both panes. Each concerns both lists.
    pub filters: [Arc<FilterSpec>; 2],
}

/// One of the two lists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    /// The items in the order of the rows.
    pub order: Vec<u32>,
    pub rows: AlignedRows,
    /// Items the folder has, without the hidden ones that aren't shown and
    /// without system files. More than `order` while something is left out.
    pub listed: usize,
    /// Why the folder wasn't read to its end.
    pub unread: Option<Gap>,
}

impl List {
    /// What a list without rows says instead of the usual hint. `all_same`:
    /// see [`Arranged::all_same`].
    pub fn hint(&self, all_same: bool) -> Option<&'static str> {
        // A folder that couldn't be read must not look empty.
        let unread = self.unread.map(super::gap::text);
        unread.or(all_same.then(|| tr("No differences")))
    }
}

/// The result of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub status: Status,
    /// For a folder on both sides: how many items inside are different or
    /// only on one side.
    pub inside: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arranged {
    pub master: List,
    pub copy: List,
    /// The result of each row after "..".
    pub results: Vec<Outcome>,
    /// The totals of what the hidden files and the filters leave in, also
    /// of what "Only Differences" hides.
    pub totals: Summary,
    /// Hidden items that aren't shown, but are different or only on one side.
    pub hidden: usize,
    pub to_copy: ToCopy,
    /// For each item in the master's list, in its order: whether the copy
    /// has the same one already, perhaps under another name.
    pub copied: Vec<bool>,
    /// "Same" means the same contents.
    pub by_contents: bool,
    /// Something is unknown: a folder or an item couldn't be read.
    pub not_compared: usize,
}

impl Arranged {
    /// "Only Differences" hides everything: it is all the same.
    pub fn all_same(&self) -> bool {
        self.results.is_empty() && self.totals.same > 0
    }
}

/// Arrange the rows of `comparison`, whose items are in `sides`.
pub fn arrange(sides: &[Side; 2], mut comparison: Comparison, how: &Arrangement) -> Arranged {
    let [master, copy] = sides;
    comparison.sort(master, copy, &how.sort, how.folders_first);
    let filters: Vec<Matches> = how
        .filters
        .iter()
        .filter(|filter| filter.is_active())
        .map(|filter| Matches::new(filter, master, copy))
        .collect();
    let is_listed = |pair: &Pair| pair.is_listed(master, copy, how.show_hidden);
    let is_in = |pair: &Pair| is_listed(pair) && filters.iter().all(|f| f.has(pair));

    let mut lists = [Rows::new(master), Rows::new(copy)];
    let mut results = Vec::new();
    let mut copied = Vec::new();
    let mut hidden = 0;
    for pair in &comparison.pairs {
        if !is_listed(pair) {
            hidden += usize::from(pair.status.is_difference());
            continue;
        }
        let same = pair.status == Status::Same;
        let shown = is_in(pair) && !(same && how.only_differences);
        for (list, item) in lists.iter_mut().zip([pair.left, pair.right]) {
            list.add(item, shown, pair.status);
        }
        if shown {
            copied.extend(pair.left.map(|_| same || pair.status == Status::Renamed));
            let is_folder =
                |side: &Side, ix: Option<usize>| ix.is_some_and(|ix| side.entries[ix].is_dir);
            let folders = is_folder(master, pair.left) && is_folder(copy, pair.right);
            results.push(Outcome {
                status: pair.status,
                inside: folders.then_some(pair.inside),
            });
        }
    }
    let [master_rows, copy_rows] = lists.map(|rows| rows.finish(how.parent));
    let totals = comparison.summary_of(is_in);
    Arranged {
        master: master_rows,
        copy: copy_rows,
        results,
        copied,
        by_contents: how.by_contents,
        hidden,
        to_copy: comparison.to_copy(master, is_in),
        not_compared: comparison.summary().unknown,
        totals,
    }
}

/// A list being put together.
struct Rows {
    order: Vec<u32>,
    rows: Vec<Option<Gap>>,
    listed: usize,
    unread: Option<Gap>,
}

impl Rows {
    fn new(side: &Side) -> Self {
        Rows {
            order: Vec::new(),
            rows: Vec::new(),
            listed: 0,
            unread: side.unfinished.as_ref().map(|why| match why {
                Unfinished::Stopped => Gap::Stopped,
                Unfinished::Failed(_) => Gap::Unread,
            }),
        }
    }

    fn add(&mut self, item: Option<usize>, shown: bool, status: Status) {
        self.listed += usize::from(item.is_some());
        if !shown {
            return;
        }
        match item {
            Some(ix) => {
                self.order.push(ix as u32);
                self.rows.push(None);
            }
            None if status == Status::Unknown => {
                // Or the folder inside that it would be in wasn't read.
                self.rows.push(Some(self.unread.unwrap_or(Gap::Unread)));
            }
            None => self.rows.push(Some(Gap::Missing)),
        }
    }

    fn finish(self, parent: bool) -> List {
        List {
            order: self.order,
            rows: AlignedRows::new(parent, self.rows),
            listed: self.listed,
            unread: self.unread,
        }
    }
}

/// Which items of both folders a filter matches.
struct Matches {
    master: Vec<bool>,
    copy: Vec<bool>,
}

impl Matches {
    fn new(filter: &FilterSpec, master: &Side, copy: &Side) -> Self {
        let of = |side: &Side| {
            let mut matches = vec![false; side.entries.len()];
            for ix in filter.matching(&side.entries) {
                matches[ix as usize] = true;
            }
            matches
        };
        Matches {
            master: of(master),
            copy: of(copy),
        }
    }

    /// An item that matches on one side only stays on both: a gap would say
    /// that it is missing.
    fn has(&self, pair: &Pair) -> bool {
        pair.left.is_some_and(|ix| self.master[ix]) || pair.right.is_some_and(|ix| self.copy[ix])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    use nf_core::compare::{lay_out, Found, Inside, LeftOut};
    use nf_core::{Entry, ListError};

    fn entry(name: &str, size: u64, day: u64) -> Entry {
        let mut entry = Entry::synthetic(name, false);
        entry.size = Some(size);
        entry.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(day * 86_400));
        entry.is_hidden = name.starts_with('.');
        entry
    }

    fn folder(name: &str) -> Entry {
        let mut entry = Entry::synthetic(name, true);
        entry.modified = Some(SystemTime::UNIX_EPOCH);
        entry
    }

    fn trip() -> (Side, Side) {
        let master = vec![
            folder("Maps"),
            entry("budget.csv", 24, 21),
            entry("hotel.pdf", 348, 5),
            entry("new.jpg", 44, 13),
            entry("notes.txt", 18, 2),
            entry(".secret", 1, 1),
        ];
        let copy = vec![
            entry("boarding.pdf", 212, 1),
            entry("notes.txt", 20, 9),
            entry("hotel.pdf", 348, 5),
            folder("Maps"),
            entry("budget.csv", 21, 14),
        ];
        (Side::complete(master), Side::complete(copy))
    }

    /// Without anything known about the folders inside.
    fn arrange(master: &Side, copy: &Side, how: &Arrangement) -> Arranged {
        let inside = Inside::default();
        let layout = lay_out(master, copy, &inside, false, &Default::default());
        super::arrange(&layout.sides, layout.comparison, how)
    }

    fn statuses(arranged: &Arranged) -> Vec<Status> {
        arranged.results.iter().map(|r| r.status).collect()
    }

    fn how() -> Arrangement {
        Arrangement {
            sort: SortSpec::default(),
            folders_first: true,
            show_hidden: false,
            parent: true,
            only_differences: false,
            by_contents: false,
            filters: Default::default(),
        }
    }

    fn filter(query: &str) -> Arc<FilterSpec> {
        Arc::new(FilterSpec::by_name(query))
    }

    /// The names in a list, "-" for a gap.
    fn names(side: &Side, list: &List) -> Vec<String> {
        let mut items = list.order.iter();
        list.rows
            .gaps()
            .map(|gap| match gap {
                Some(_) => "-".to_string(),
                None => side.entries[*items.next().unwrap() as usize].name.clone(),
            })
            .collect()
    }

    #[test]
    fn the_same_item_is_in_the_same_row() {
        let (master, copy) = trip();
        let arranged = arrange(&master, &copy, &how());
        assert_eq!(
            names(&master, &arranged.master),
            [
                "Maps",
                "-",
                "budget.csv",
                "hotel.pdf",
                "new.jpg",
                "notes.txt"
            ]
        );
        assert_eq!(
            names(&copy, &arranged.copy),
            [
                "Maps",
                "boarding.pdf",
                "budget.csv",
                "hotel.pdf",
                "-",
                "notes.txt"
            ]
        );
        assert_eq!(
            statuses(&arranged),
            [
                Status::NotChecked,
                Status::OnlyRight,
                Status::LeftNewer,
                Status::Same,
                Status::OnlyLeft,
                Status::RightNewer
            ]
        );
        assert_eq!((arranged.master.listed, arranged.copy.listed), (5, 5));
        // One for each item in the master's list: only hotel.pdf is there.
        assert_eq!(arranged.copied, [false, false, true, false, false]);
        // The hidden file is only in the master.
        assert_eq!(arranged.hidden, 1);
        let picked: Vec<&str> = arranged
            .to_copy
            .items
            .iter()
            .map(|&ix| master.entries[ix].name.as_str())
            .collect();
        assert_eq!(picked, ["budget.csv", "new.jpg"]);
        assert_eq!(
            arranged.to_copy.left_out,
            [
                (LeftOut::NewerInCopy, 1),
                (LeftOut::FolderOnBothSides, 1),
                (LeftOut::NotShown, 1)
            ]
        );
    }

    #[test]
    fn only_differences_hides_what_is_the_same_and_still_counts_it() {
        let (master, copy) = trip();
        let all = arrange(&master, &copy, &how());
        let arranged = arrange(
            &master,
            &copy,
            &Arrangement {
                only_differences: true,
                ..how()
            },
        );
        assert!(!statuses(&arranged).contains(&Status::Same));
        assert!(statuses(&arranged).contains(&Status::NotChecked));
        assert_eq!(arranged.results.len(), all.results.len() - 1);
        assert_eq!(arranged.totals, all.totals);
        assert_eq!(arranged.to_copy, all.to_copy);
        assert_eq!(arranged.master.listed, all.master.listed);
    }

    #[test]
    fn lists_without_rows_say_why() {
        let side = || Side::complete(vec![entry("hotel.pdf", 348, 5)]);
        let mut how = how();
        how.only_differences = true;
        let hints = |copy: &Side, how: &Arrangement| {
            let arranged = arrange(&side(), copy, how);
            assert!(arranged.master.rows.is_empty());
            let all_same = arranged.all_same();
            [&arranged.master, &arranged.copy].map(|list| list.hint(all_same))
        };
        assert_eq!(hints(&side(), &how), [Some("No differences"); 2]);
        // Nothing matches the filter: that isn't "no differences".
        how.filters[0] = filter("budget");
        assert_eq!(hints(&side(), &how), [None; 2]);
        // Nor is a folder that couldn't be read.
        let gone = Side::failed(ListError::NotFound);
        assert_eq!(hints(&gone, &how), [None, Some("Couldn't be read")]);
    }

    #[test]
    fn hidden_items_are_in_both_lists_or_in_none() {
        let (master, copy) = trip();
        let arranged = arrange(
            &master,
            &copy,
            &Arrangement {
                show_hidden: true,
                ..how()
            },
        );
        assert_eq!(arranged.hidden, 0);
        assert_eq!(arranged.master.listed, 6);
        assert!(names(&master, &arranged.master).contains(&".secret".to_string()));
        assert_eq!(arranged.master.rows.len(), arranged.copy.rows.len());
    }

    /// A filter typed into either pane leaves the rows aligned, and what it
    /// hides isn't selected.
    #[test]
    fn a_filter_in_one_pane_concerns_both_lists() {
        let (master, copy) = trip();
        for side in 0..2 {
            let mut how = how();
            how.filters[side] = filter("pdf");
            let arranged = arrange(&master, &copy, &how);
            assert_eq!(names(&master, &arranged.master), ["-", "hotel.pdf"]);
            assert_eq!(names(&copy, &arranged.copy), ["boarding.pdf", "hotel.pdf"]);
            assert_eq!((arranged.totals.same, arranged.totals.only_right), (1, 1));
            assert_eq!(arranged.totals.only_left, 0);
            assert!(arranged.to_copy.items.is_empty());
        }
        // Two filters: what both leave in.
        let mut how = how();
        how.filters = [filter("pdf"), filter("hotel")];
        let arranged = arrange(&master, &copy, &how);
        assert_eq!(names(&master, &arranged.master), ["hotel.pdf"]);
    }

    /// The connection drops: nothing may look missing.
    #[test]
    fn what_was_not_read_is_not_a_missing_file() {
        let (master, _) = trip();
        for (why, gap) in [
            (Unfinished::Failed(ListError::NotFound), Gap::Unread),
            (Unfinished::Stopped, Gap::Stopped),
        ] {
            let arranged = arrange(&master, &Side::unread(why), &how());
            assert!(statuses(&arranged).iter().all(|s| *s == Status::Unknown));
            assert_eq!(arranged.results.len(), 5);
            assert!(arranged.copy.rows.gaps().all(|g| g == Some(gap)));
            assert_eq!(arranged.copy.unread, Some(gap));
            assert_eq!(arranged.totals.only_left, 0);
            assert_eq!(arranged.not_compared, 6, "the hidden one, too");
            assert!(arranged.to_copy.items.is_empty());
        }
    }

    fn read(inside: &mut Inside, folder: &str, sides: [Side; 2]) {
        let paths = ["/Mac", "/Backup"].map(|root| std::path::Path::new(root).join(folder));
        for (ix, side) in sides.into_iter().enumerate() {
            let [path, other] = [&paths[ix], &paths[1 - ix]];
            inside.put_all([Found {
                side: ix,
                folder: path.as_path().into(),
                other: other.as_path().into(),
                read: Arc::new(side),
            }]);
        }
    }

    /// `entries` as they are in the folder "`root`/`folder`".
    fn at(root: &str, folder: &str, entries: Vec<Entry>) -> Side {
        let folder = std::path::Path::new(root).join(folder);
        let placed = entries.into_iter().map(|mut entry| {
            entry.path = folder.join(&entry.name);
            entry
        });
        Side::complete(placed.collect())
    }

    /// Videos has a new file on the left, Private can't be opened on the
    /// right.
    fn with_subfolders() -> ([Side; 2], Inside) {
        let top = || vec![folder("Private"), folder("Videos"), entry("a", 1, 1)];
        let tops = ["/Mac", "/Backup"].map(|root| at(root, "", top()));
        let mut inside = Inside::default();
        let videos = [
            at("/Mac", "Videos", vec![entry("b", 1, 1), entry("c", 1, 1)]),
            at("/Backup", "Videos", vec![entry("c", 1, 1)]),
        ];
        read(&mut inside, "Videos", videos);
        let private = [
            at("/Mac", "Private", vec![entry("d", 1, 1)]),
            Side::failed(ListError::PermissionDenied),
        ];
        read(&mut inside, "Private", private);
        (tops, inside)
    }

    #[test]
    fn folders_have_results_and_only_differences_hides_the_same_ones() {
        let ([master, copy], inside) = with_subfolders();
        let layout = lay_out(&master, &copy, &inside, false, &Default::default());
        let arranged = super::arrange(&layout.sides, layout.comparison, &how());
        let result = |status, inside| Outcome { status, inside };
        assert_eq!(
            arranged.results,
            [
                result(Status::Unknown, Some(0)),
                result(Status::ContentsDiffer, Some(1)),
                result(Status::Same, None),
            ]
        );
        assert_eq!(arranged.not_compared, 1);
    }

    /// The gap next to a file in a folder that broke off isn't "missing".
    #[test]
    fn the_items_inside_line_up() {
        let ([master, copy], mut inside) = with_subfolders();
        let layout = lay_out(&master, &copy, &inside, true, &Default::default());
        let arranged = super::arrange(&layout.sides, layout.comparison, &how());
        let [left, right] = &layout.sides;
        assert_eq!(
            names(left, &arranged.master),
            ["Private", "a", "Videos/b", "Videos/c"]
        );
        assert_eq!(
            names(right, &arranged.copy),
            ["Private", "a", "-", "Videos/c"]
        );
        let gaps = |arranged: &Arranged| arranged.copy.rows.gaps().flatten().collect::<Vec<_>>();
        assert_eq!(gaps(&arranged), [Gap::Missing]);
        assert_eq!(arranged.to_copy.items.len(), 1);

        let mut broke_off = at("/Backup", "Videos", vec![entry("c", 1, 1)]);
        broke_off.unfinished = Some(Unfinished::Failed(ListError::NotFound));
        let videos = [
            at("/Mac", "Videos", vec![entry("b", 1, 1), entry("c", 1, 1)]),
            broke_off,
        ];
        read(&mut inside, "Videos", videos);
        let layout = lay_out(&master, &copy, &inside, true, &Default::default());
        let arranged = super::arrange(&layout.sides, layout.comparison, &how());
        assert_eq!(gaps(&arranged), [Gap::Unread]);
        assert!(arranged.to_copy.items.is_empty());
    }
}
