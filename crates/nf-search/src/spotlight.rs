//! Spotlight through `mdfind` (spec 30 §8, spec 31 §3 `content:`).
//!
//! Every function blocks while `mdfind` runs: call them on a background
//! thread. At most `max` result lines are read; the child process is
//! killed afterwards so a huge result set never keeps running.

use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use chrono::DateTime;

use crate::fold::fold;
use crate::text_score::spotlight_score;

/// Result lines read from one `mdfind` run (spec 30 §4.5, §8).
pub const MAX_LINES: usize = 4_000;

/// Run `mdfind` and read at most `max` records ending in `separator`
/// (`\n`, or `\0` with `-0`). Empty records are skipped.
pub(crate) fn run_mdfind_records(
    args: &[&std::ffi::OsStr],
    max: usize,
    separator: u8,
) -> io::Result<Vec<Vec<u8>>> {
    let mut mdfind = Command::new("/usr/bin/mdfind");
    mdfind
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = nf_process::spawn(&mut mdfind)?;
    let stdout = child.stdout.take();
    let records = stdout.map(|out| read_records(out, max, separator));
    let _ = child.kill();
    let _ = child.wait();
    Ok(records.unwrap_or_default())
}

/// At most `max` non-empty records of `output`.
fn read_records(output: impl Read, max: usize, separator: u8) -> Vec<Vec<u8>> {
    BufReader::new(output)
        .split(separator)
        .map_while(Result::ok)
        .filter(|record| !record.is_empty())
        .take(max)
        .collect()
}

/// How a command ended that has only so much time.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Records(Vec<Vec<u8>>),
    /// It ended with an error: `mdfind` can't make a query of its text.
    Refused,
    /// It wasn't done in time.
    TooSlow,
}

/// Run `command` like [`run_mdfind_records`], but wait for `limit` at most.
///
/// Spotlight can stop answering for minutes, and `mdfind` then hangs with
/// it. So a thread of its own waits for it, and the caller goes on when the
/// time is up. The command is left to finish: a killed `mdfind` doesn't end
/// before Spotlight is back either, and Spotlight may well stumble over a
/// client that goes away in the middle of an answer.
pub(crate) fn run_within(
    mut command: Command,
    max: usize,
    separator: u8,
    limit: Duration,
) -> io::Result<Answer> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = nf_process::spawn(&mut command)?;
    let (done, answer) = mpsc::channel();
    std::thread::Builder::new()
        .name("nf-spotlight".into())
        .spawn(move || {
            let mut records = Vec::new();
            if let Some(mut stdout) = child.stdout.take() {
                records = read_records(&mut stdout, max, separator);
                let _ = io::copy(&mut stdout, &mut io::sink());
            }
            let failed = child.wait().is_ok_and(|status| !status.success());
            // Nobody listens when the time is up.
            let _ = done.send(match failed {
                true => Answer::Refused,
                false => Answer::Records(records),
            });
        })?;
    Ok(answer.recv_timeout(limit).unwrap_or(Answer::TooSlow))
}

fn run_mdfind(args: &[&std::ffi::OsStr], max: usize) -> io::Result<Vec<PathBuf>> {
    Ok(run_mdfind_records(args, max, b'\n')?
        .into_iter()
        .map(path_from_bytes)
        .collect())
}

/// A path from `mdfind`'s raw output bytes.
pub(crate) fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(std::ffi::OsString::from_vec(bytes))
}

/// A path and its date from one record of `mdfind -0 -attr <attribute>`:
/// `<path>   <attribute> = 2026-12-08 13:06:03 +0000`. No date if it is
/// `(null)` or can't be read.
pub(crate) fn parse_dated(record: &[u8], attribute: &str) -> Option<(PathBuf, Option<SystemTime>)> {
    let marker = format!("{attribute} = ").into_bytes();
    let at = record
        .windows(marker.len())
        .rposition(|window| window == marker)?;
    let path = &record[..at];
    // mdfind separates the path from the attribute with three spaces.
    let path = path.strip_suffix(b"   ").unwrap_or(path);
    if path.is_empty() {
        return None;
    }
    let date = std::str::from_utf8(&record[at + marker.len()..])
        .ok()
        .and_then(|value| DateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M:%S %z").ok());
    Some((path_from_bytes(path.to_vec()), date.map(Into::into)))
}

/// `mdfind -name <query>` across all indexed volumes.
pub fn name_search(query: &str, max: usize) -> io::Result<Vec<PathBuf>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    run_mdfind(&["-name".as_ref(), query.as_ref()], max)
}

/// The Spotlight query for a `content:` term: case- and diacritic-
/// insensitive substring match on the text content. Quotes and
/// backslashes are removed.
pub fn content_query(term: &str) -> String {
    let clean: String = term.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
    format!("kMDItemTextContent == \"*{clean}*\"cd")
}

/// Items under `folder` whose text content contains `term`.
pub fn content_search(folder: &Path, term: &str, max: usize) -> io::Result<Vec<PathBuf>> {
    let term = term.trim();
    if term.is_empty() {
        return Ok(Vec::new());
    }
    let query = content_query(term);
    run_mdfind(
        &["-onlyin".as_ref(), folder.as_os_str(), query.as_ref()],
        max,
    )
}

/// A hit under `canonical` as a path under `folder`, the way the folder is
/// listed: Spotlight answers with the paths behind symlinks.
pub fn reroot(hit: PathBuf, folder: &Path, canonical: &Path) -> PathBuf {
    match hit.strip_prefix(canonical) {
        Ok(rel) if canonical != folder => folder.join(rel),
        _ => hit,
    }
}

/// Rank `mdfind -name` hits for `query` (spec 30 §8) and keep the best
/// `limit`. Paths whose name doesn't contain the query as a subsequence
/// are dropped.
pub fn rank_name_hits(paths: Vec<PathBuf>, query: &str, limit: usize) -> Vec<PathBuf> {
    let query = fold(query.trim());
    let mut scored: Vec<(i64, usize, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let name = fold(&path.file_name()?.to_string_lossy());
            let components = path.components().count().saturating_sub(1);
            let score = spotlight_score(&name, &query, components)?;
            Some((score, name.len(), path))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.truncate(limit);
    scored.into_iter().map(|(_, _, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_queries_are_sanitised() {
        assert_eq!(
            content_query("invoice"),
            "kMDItemTextContent == \"*invoice*\"cd"
        );
        assert_eq!(
            content_query("a\"b\\c"),
            "kMDItemTextContent == \"*abc*\"cd"
        );
    }

    #[test]
    fn ranks_exact_names_first() {
        let paths = vec![
            PathBuf::from("/Users/me/plan-final.pdf"),
            PathBuf::from("/Users/me/a/b/plan.pdf"),
            PathBuf::from("/Users/me/unrelated.txt"),
        ];
        let ranked = rank_name_hits(paths, "plan", 40);
        assert_eq!(
            ranked,
            vec![
                PathBuf::from("/Users/me/a/b/plan.pdf"),
                PathBuf::from("/Users/me/plan-final.pdf"),
            ]
        );
    }

    fn sh(script: &str, max: usize, limit: Duration) -> Answer {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        run_within(command, max, 0, limit).unwrap()
    }

    fn records(texts: &[&str]) -> Answer {
        Answer::Records(texts.iter().map(|t| t.as_bytes().to_vec()).collect())
    }

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn an_answer_in_time_is_read_up_to_the_maximum() {
        let two = r"printf 'a b\0\0c\0'";
        assert_eq!(sh(two, 10, LONG), records(&["a b", "c"]));
        assert_eq!(sh(two, 1, LONG), records(&["a b"]));
        assert_eq!(sh("true", 10, LONG), records(&[]));
        // The rest of a long one doesn't stop it halfway, which is an error.
        let long = r"i=0; while [ $i -lt 20000 ]; do printf 'x\0' || exit 1; i=$((i+1)); done";
        assert_eq!(sh(long, 3, LONG), records(&["x", "x", "x"]));
    }

    #[test]
    fn a_refused_query_is_not_an_empty_answer() {
        assert_eq!(sh("echo broken >&2; exit 1", 10, LONG), Answer::Refused);
    }

    #[test]
    fn who_does_not_answer_is_not_waited_for() {
        let started = std::time::Instant::now();
        let slow = sh(r"printf 'a\0'; sleep 5", 10, Duration::from_millis(200));
        assert_eq!(slow, Answer::TooSlow);
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn hits_are_rerooted() {
        let reroot = |hit: &str| {
            let (folder, canonical) = (Path::new("/var/x"), Path::new("/private/var/x"));
            reroot(PathBuf::from(hit), folder, canonical)
        };
        assert_eq!(reroot("/private/var/x/a.txt"), Path::new("/var/x/a.txt"));
        assert_eq!(reroot("/elsewhere/b.txt"), Path::new("/elsewhere/b.txt"));
    }

    #[test]
    fn empty_queries_run_nothing() {
        assert!(name_search("  ", 10).unwrap().is_empty());
        assert!(content_search(Path::new("/"), " ", 10).unwrap().is_empty());
    }
}
