//! Pasted files whose contents arrive only on request (spec 20 "Files that
//! arrive on request"): an app such as a remote desktop puts empty files on
//! the pasteboard and fills them once they are read in coordination with it.
//! Blocks; runs in the job of the paste.

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use nf_core::ops::transfer::{self, Request};
use nf_core::ops::{CancelToken, Outcome, Progress, Trash};
use nf_i18n::tr;
use nf_macos::coordinate::{with_contents, Refused};

/// An upload has no ✕, so it waits at most this long for the contents.
pub const UPLOAD_WAIT: Duration = Duration::from_secs(5 * 60);

/// Whether files have their contents already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contents {
    OnDisk,
    /// The app they come from may still have to provide them.
    OnRequest,
}

impl Contents {
    /// For the files on the pasteboard, from its change count now and after
    /// NotFinder's own last Copy or Cut.
    pub fn of_pasteboard(now: isize, own: Option<isize>) -> Contents {
        if own == Some(now) {
            Contents::OnDisk
        } else {
            Contents::OnRequest
        }
    }
}

/// Run the requests (of one mode) as one transfer.
pub fn transfer(
    requests: &[Request],
    contents: Contents,
    trash: &dyn Trash,
    progress: &Progress,
    cancel: &CancelToken,
) -> Outcome {
    let run = || {
        merge(requests, |request| {
            transfer::run(request, trash, progress, cancel)
        })
    };
    if contents == Contents::OnDisk {
        return run();
    }
    let sources: Vec<PathBuf> = requests
        .iter()
        .flat_map(|r| r.items.iter().map(|i| i.source.clone()))
        .collect();
    match (
        with_contents(&sources, &|| cancel.is_cancelled(), run),
        requests,
    ) {
        (Ok(outcome), _) => outcome,
        (Err(Refused::Stopped), _) => Outcome {
            cancelled: true,
            ..Outcome::default()
        },
        (Err(Refused::Failed(reason)), [request]) if request.items.len() == 1 => {
            Outcome::failure(request.mode, &request.items[0].source, reason)
        }
        // One of them can't be provided: each by itself, so that the others
        // arrive.
        (Err(Refused::Failed(_)), _) => {
            let single: Vec<Request> = requests
                .iter()
                .flat_map(|request| {
                    request.items.iter().map(|item| Request {
                        items: vec![item.clone()],
                        ..request.clone()
                    })
                })
                .collect();
            merge(&single, |request| {
                let request = std::slice::from_ref(request);
                transfer(request, contents, trash, progress, cancel)
            })
        }
    }
}

/// Run one request after the other, until one is cancelled.
fn merge(requests: &[Request], run: impl Fn(&Request) -> Outcome) -> Outcome {
    let mut merged = Outcome::default();
    for request in requests {
        merged.append(run(request));
        if merged.cancelled {
            break;
        }
    }
    merged
}

/// Run `upload` once `files` have their contents, or fail after `limit`.
pub fn upload<T>(
    files: &[PathBuf],
    contents: Contents,
    limit: Duration,
    upload: impl FnOnce() -> T,
) -> io::Result<T> {
    if contents == Contents::OnDisk {
        return Ok(upload());
    }
    let started = Instant::now();
    with_contents(files, &|| started.elapsed() >= limit, upload).map_err(|refused| match refused {
        Refused::Stopped => io::Error::new(
            io::ErrorKind::TimedOut,
            tr("The other app took too long to provide the files."),
        ),
        Refused::Failed(reason) => io::Error::other(reason),
    })
}

#[cfg(test)]
#[path = "on_request_tests.rs"]
mod tests;
