//! The Finder tags of one item, read from the file. The inspector needs
//! them beside a view that doesn't know its items' tags (disk usage,
//! duplicates); a listing keeps those of its items up to date itself.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::channel::mpsc::{unbounded, UnboundedSender};
use futures::StreamExt;
use gpui::{Context, Task};
use nf_core::tags::{self, Tag};
use nf_core::watch::FolderWatch;

use crate::listing::TagEdit;

/// Coalescing window for file-system events, as in a listing.
const EVENT_BATCH: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct FileTags {
    path: Option<PathBuf>,
    /// `None` while they are read for the first time.
    tags: Option<Vec<Tag>>,
    again: Option<UnboundedSender<()>>,
    _task: Option<Task<()>>,
}

impl FileTags {
    /// Read the tags of the item at `path`, and again when something
    /// changes in its folder. `None` stops.
    pub fn follow(&mut self, path: Option<&Path>, cx: &mut Context<Self>) {
        if self.path.as_deref() == path {
            return;
        }
        *self = FileTags::default();
        cx.notify();
        let Some(path) = path.map(Path::to_path_buf) else {
            return;
        };
        self.path = Some(path.clone());
        let (changed, mut changes) = unbounded::<()>();
        self.again = Some(changed.clone());
        let folder = path.parent().unwrap_or(&path).to_path_buf();
        let watch = cx.background_executor().spawn(async move {
            let started = changed.clone();
            let watch = FolderWatch::new(&folder, move || {
                let _ = changed.unbounded_send(());
            });
            // The first reading may have missed a change before this.
            let _ = started.unbounded_send(());
            watch
        });
        self._task = Some(cx.spawn(async move |this, cx| {
            let mut starting = Some(watch);
            let mut _watch = None;
            loop {
                let path = path.clone();
                let read = cx
                    .background_executor()
                    .spawn(async move { tags::read(&path) });
                let tags = Some(read.await);
                let shown = this.update(cx, |this, cx| {
                    if this.tags != tags {
                        this.tags = tags;
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    return;
                }
                if let Some(starting) = starting.take() {
                    _watch = Some(starting.await);
                }
                if changes.next().await.is_none() {
                    return;
                }
                cx.background_executor().timer(EVENT_BATCH).await;
                while changes.try_recv().is_ok() {}
            }
        }));
    }

    pub fn tags(&self) -> Option<&[Tag]> {
        self.tags.as_deref()
    }

    pub fn read_again(&self) {
        if let Some(again) = &self.again {
            let _ = again.unbounded_send(());
        }
    }

    /// Show what the tag picker changed until the file is read again.
    pub fn apply(&mut self, edit: &TagEdit, cx: &mut Context<Self>) {
        let (Some(path), Some(tags)) = (&self.path, &self.tags) else {
            return;
        };
        if let Some(tags) = edit.applied(path, tags) {
            self.tags = Some(tags);
            cx.notify();
        }
    }
}
