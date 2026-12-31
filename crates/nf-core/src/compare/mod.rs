//! Compare Folders (issue #52): what two folders have in common, item by
//! item. No UI; nothing here changes a file.
//!
//! * `side.rs`: one of the two folders ([`Side`]), and whether all of it
//!   could be read.
//! * `names.rs`: which items belong together, although drives store names
//!   differently (Unicode forms, upper and lower case).
//! * `status.rs`: how a file differs from its counterpart ([`Status`]).
//! * `pairs.rs`: [`compare`] puts it together: aligned [`Pair`]s in the
//!   order both panes show, and their [`Summary`].
//! * `pick.rs`: what to copy to bring the copy up to date, and what is left
//!   for the user to decide ([`ToCopy`]).
//! * `paths.rs`: where an item belongs in the other folder.
//!
//! Two rules hold everywhere:
//!
//! 1. Nothing is called missing unless the other folder was read
//!    completely. After a read error it is [`Status::Unknown`].
//! 2. Nothing is called the same unless it was compared. Folders, and files
//!    compared by contents, start as [`Status::NotChecked`].

mod names;
mod pairs;
mod paths;
mod pick;
mod side;
mod status;

pub use pairs::{compare, Comparison, Options, Pair, Summary};
pub use paths::{counterparts, IntoFolder};
pub use pick::{LeftOut, ToCopy};
pub use side::{Reading, Side, Unfinished};
pub use status::{CompareBy, Status, DATE_TOLERANCE};
