//! Folder visit history and its bias on search results (spec 30 §7).
//!
//! [`VisitLog`] records visits (rank +1, last visit = now), ages ranks once
//! their sum passes 2,000, and keeps at most 500 folders. It persists as
//! text lines `rank<TAB>last_visit<TAB>path`. [`FrecencySnapshot`] is the
//! read-only view handed to search workers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

const AGING_THRESHOLD: f64 = 2_000.0;
const MAX_FOLDERS: usize = 500;
const FORGET_BELOW: f64 = 0.5;
/// The most a visit history can add to a result's score.
pub const MAX_BIAS: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub rank: f64,
    /// Unix seconds.
    pub last: u64,
}

impl Visit {
    /// rank × recency multiplier (4 within an hour, 2 within a day, 0.5
    /// within a week, 0.25 older).
    pub fn frecency(&self, now: u64) -> f64 {
        let age = now.saturating_sub(self.last);
        let multiplier = if age < 3_600 {
            4.0
        } else if age < 86_400 {
            2.0
        } else if age < 7 * 86_400 {
            0.5
        } else {
            0.25
        };
        self.rank * multiplier
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisitLog {
    visits: HashMap<PathBuf, Visit>,
}

impl VisitLog {
    pub fn len(&self) -> usize {
        self.visits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty()
    }

    pub fn get(&self, path: &Path) -> Option<Visit> {
        self.visits.get(path).copied()
    }

    /// Record a visit to `folder` at `now` (unix seconds).
    pub fn record(&mut self, folder: &Path, now: u64) {
        let visit = self.visits.entry(folder.to_path_buf()).or_insert(Visit {
            rank: 0.0,
            last: now,
        });
        visit.rank += 1.0;
        visit.last = now;
        self.age();
        self.cap(now);
    }

    fn age(&mut self) {
        let sum: f64 = self.visits.values().map(|v| v.rank).sum();
        if sum <= AGING_THRESHOLD {
            return;
        }
        let factor = 0.9 * AGING_THRESHOLD / sum;
        for visit in self.visits.values_mut() {
            visit.rank *= factor;
        }
        self.visits.retain(|_, v| v.rank >= FORGET_BELOW);
    }

    fn cap(&mut self, now: u64) {
        if self.visits.len() <= MAX_FOLDERS {
            return;
        }
        let mut by_frecency: Vec<(PathBuf, f64)> = self
            .visits
            .iter()
            .map(|(p, v)| (p.clone(), v.frecency(now)))
            .collect();
        by_frecency.sort_by(|a, b| a.1.total_cmp(&b.1));
        let excess = self.visits.len() - MAX_FOLDERS;
        for (path, _) in by_frecency.into_iter().take(excess) {
            self.visits.remove(&path);
        }
    }

    /// Frecencies of folders strictly inside `home`, keyed home-relative.
    pub fn snapshot(&self, home: &Path, now: u64) -> FrecencySnapshot {
        let map = self
            .visits
            .iter()
            .filter_map(|(path, visit)| {
                let rel = path.strip_prefix(home).ok()?.to_str()?;
                (!rel.is_empty()).then(|| (rel.to_string(), visit.frecency(now)))
            })
            .collect();
        FrecencySnapshot { map }
    }

    /// The persisted form: one `rank<TAB>last<TAB>path` line per folder.
    pub fn to_text(&self) -> String {
        let mut lines: Vec<String> = self
            .visits
            .iter()
            .map(|(path, v)| format!("{}\t{}\t{}", v.rank, v.last, path.display()))
            .collect();
        lines.sort();
        lines.join("\n") + "\n"
    }

    /// Parse [`VisitLog::to_text`]; unreadable lines are skipped.
    pub fn parse(text: &str) -> VisitLog {
        let mut visits = HashMap::new();
        for line in text.lines() {
            let mut parts = line.splitn(3, '\t');
            let (Some(rank), Some(last), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let (Ok(rank), Ok(last)) = (rank.parse::<f64>(), last.parse::<u64>()) else {
                continue;
            };
            if !rank.is_finite() || rank <= 0.0 || path.is_empty() {
                continue;
            }
            visits.insert(PathBuf::from(path), Visit { rank, last });
        }
        VisitLog { visits }
    }
}

/// Read-only frecencies for one search, keyed by home-relative path.
#[derive(Clone, Debug, Default)]
pub struct FrecencySnapshot {
    map: HashMap<String, f64>,
}

impl FrecencySnapshot {
    pub fn from_map(map: HashMap<String, f64>) -> Self {
        FrecencySnapshot { map }
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Bias for a hit at home-relative `rel`: start at the hit (a folder)
    /// or its parent (a file), walk up to the first visited folder below
    /// home, halving its frecency per level climbed. min(48, 12·ln(1 + f)).
    pub fn bias(&self, rel: &str, is_dir: bool) -> f64 {
        if self.map.is_empty() {
            return 0.0;
        }
        let mut current = if is_dir {
            rel
        } else {
            crate::index::rel_parent(rel)
        };
        let mut levels = 0;
        while !current.is_empty() {
            if let Some(&f) = self.map.get(current) {
                let f = f / 2f64.powi(levels);
                return (12.0 * (1.0 + f).ln()).min(MAX_BIAS);
            }
            current = crate::index::rel_parent(current);
            levels += 1;
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_700_000_000;

    #[test]
    fn records_and_ranks() {
        let mut log = VisitLog::default();
        log.record(Path::new("/Users/me/a"), NOW);
        log.record(Path::new("/Users/me/a"), NOW + 10);
        let visit = log.get(Path::new("/Users/me/a")).unwrap();
        assert_eq!(visit.rank, 2.0);
        assert_eq!(visit.last, NOW + 10);
        assert_eq!(visit.frecency(NOW + 20), 8.0);
        assert_eq!(visit.frecency(NOW + 2 * 86_400), 1.0);
        assert_eq!(visit.frecency(NOW + 30 * 86_400), 0.5);
    }

    #[test]
    fn aging_scales_and_forgets() {
        let mut log = VisitLog::default();
        for _ in 0..1_999 {
            log.record(Path::new("/x/busy"), NOW);
        }
        log.record(Path::new("/x/once"), NOW);
        // Sum is 2,000: no aging yet.
        assert_eq!(log.get(Path::new("/x/once")).unwrap().rank, 1.0);
        log.record(Path::new("/x/busy"), NOW);
        // Sum 2,001 > 2,000: ranks × 0.9 × 2000 / 2001; "once" drops to ~0.9.
        let once = log.get(Path::new("/x/once")).unwrap().rank;
        assert!((once - 0.9 * 2000.0 / 2001.0).abs() < 1e-9);
        let total: f64 = [Path::new("/x/busy"), Path::new("/x/once")]
            .iter()
            .map(|p| log.get(p).unwrap().rank)
            .sum();
        assert!((total - 1_800.0).abs() < 1e-6);
    }

    #[test]
    fn cap_drops_the_least_frecent() {
        let mut log = VisitLog::default();
        for i in 0..MAX_FOLDERS {
            log.record(&PathBuf::from(format!("/f/{i}")), NOW - 30 * 86_400);
        }
        log.record(Path::new("/f/new"), NOW);
        assert_eq!(log.len(), MAX_FOLDERS);
        assert!(log.get(Path::new("/f/new")).is_some());
    }

    #[test]
    fn persistence_roundtrip_skips_bad_lines() {
        let mut log = VisitLog::default();
        log.record(Path::new("/Users/me/with\ttab"), NOW);
        log.record(Path::new("/Users/me/b"), NOW);
        let text = log.to_text() + "garbage\nx\ty\tz\n";
        let back = VisitLog::parse(&text);
        assert_eq!(back, log);
        assert!(VisitLog::parse("").is_empty());
    }

    #[test]
    fn bias_walks_up_and_halves() {
        let mut log = VisitLog::default();
        log.record(Path::new("/Users/me/b"), NOW);
        log.record(Path::new("/Users/me"), NOW);
        let snap = log.snapshot(Path::new("/Users/me"), NOW);
        // Home itself is never in the snapshot.
        assert_eq!(snap.map.len(), 1);
        let f: f64 = 4.0;
        assert!((snap.bias("b/notes.txt", false) - 12.0 * (1.0 + f).ln()).abs() < 1e-9);
        assert!((snap.bias("b/x/notes.txt", false) - 12.0 * (1.0 + f / 2.0).ln()).abs() < 1e-9);
        assert!((snap.bias("b", true) - 12.0 * (1.0 + f).ln()).abs() < 1e-9);
        assert_eq!(snap.bias("a/notes.txt", false), 0.0);
        let mut big = HashMap::new();
        big.insert("b".to_string(), 1e9);
        assert_eq!(FrecencySnapshot::from_map(big).bias("b", true), MAX_BIAS);
    }
}
