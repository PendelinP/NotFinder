//! File index and search: the home-folder index, fuzzy matching and
//! ranking, query operators (`kind:`, `ext:`, `size:`, `date:`, `tag:`,
//! `content:`), frecency, path browsing, Spotlight and query history.
//! No UI code; see docs/ARCHITECTURE.md and specs 30 and 31.
//!
//! * [`index`] — the in-memory index and the walk that builds it
//! * [`fuzzy`] — fzf-style search over the index, typo tolerance, highlights
//! * [`query`] — the operator language shared by the filter and the palette
//! * [`operators`] — the palette's operator search
//! * [`text_score`] — small name-scoring rules (filter, browsing, Spotlight)
//! * [`frecency`] — folder visit history and its bias
//! * [`browse`] — the palette's path browsing (`/…`, `~/…`)
//! * [`find`] — Find Files: one folder searched by name, text, date, size
//! * [`spotlight`] — `mdfind` name and content searches
//! * [`recents`] — the files Finder calls Recents, through Spotlight
//! * [`smart_folders`] — Finder's Smart Folders, through Spotlight
//! * [`tags`] — the Finder tags in use and tagged items, through Spotlight
//! * [`history`] — palette query history
//! * [`hits`] — turning search hits into listing entries (results tab)

pub mod browse;
pub mod find;
pub mod fold;
pub mod frecency;
pub mod fuzzy;
pub mod history;
pub mod hits;
pub mod index;
pub mod operators;
pub mod query;
pub mod recents;
pub mod smart_folders;
pub mod spotlight;
pub mod tags;
pub mod text_score;

pub use fold::fold;
pub use frecency::{FrecencySnapshot, VisitLog};
pub use fuzzy::{highlight, search, FuzzyHit, Highlights, PALETTE_LIMIT, RESULTS_TAB_LIMIT};
pub use index::Index;
pub use query::{Facts, ParsedQuery, QueryMatcher};
