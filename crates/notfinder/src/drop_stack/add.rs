//! Putting files on the Drop Stack. The files stay where they are; only
//! their paths are remembered.

use std::path::PathBuf;

use gpui::App;
use nf_core::drop_stack::{Added, StackItem};
use nf_core::ops::journal::items;
use nf_i18n::{tf, tr};

use super::store;
use crate::remote::guard;

/// Add `paths` as a new group and say so in the status bar.
pub fn add(paths: Vec<PathBuf>, cx: &mut App) {
    if paths.iter().any(|path| guard::is_remote_entry(path)) {
        crate::notices::show(cx, tr(REMOTE));
        return;
    }
    let given = paths.len();
    let look = cx.background_executor().spawn(async move {
        paths
            .iter()
            .filter_map(|path| StackItem::at(path))
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let found = look.await;
        cx.update(|cx| {
            if found.is_empty() {
                if given > 0 {
                    crate::notices::show(cx, tr("This can't go on the Drop Stack"));
                }
                return;
            }
            let added = store::update(cx, |stack| stack.add(found));
            crate::status_bar::flash(cx, label(added), crate::status_bar::FLASH_DURATION);
        })
        .ok();
    })
    .detach();
}

/// Files on a server or phone are no files of this Mac: collecting them
/// would mean to download them on delivery, which undo can't take back.
pub const REMOTE: &str = "The Drop Stack only takes files that are on this Mac";
/// Nor does it upload: undo couldn't bring those files back, and a move
/// isn't possible there (spec 41 §5).
pub const NOT_TO_REMOTE: &str = "The Drop Stack only delivers to folders on this Mac";

fn label(added: Added) -> String {
    match (added.added, added.already) {
        (0, 1) => tr("Already on the Drop Stack").to_string(),
        (0, n) => tf!("{} are already on the Drop Stack", items(n)),
        (n, 0) => tf!("Added {} to the Drop Stack", items(n)),
        (n, 1) => tf!("Added {} to the Drop Stack, 1 was already on it", items(n)),
        (n, more) => tf!(
            "Added {} to the Drop Stack, {more} were already on it",
            items(n)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        let label = |added, already| super::label(Added { added, already });
        assert_eq!(label(4, 0), "Added 4 items to the Drop Stack");
        assert_eq!(label(1, 0), "Added 1 item to the Drop Stack");
        assert_eq!(label(0, 1), "Already on the Drop Stack");
        assert_eq!(label(0, 4), "4 items are already on the Drop Stack");
        assert_eq!(
            label(2, 1),
            "Added 2 items to the Drop Stack, 1 was already on it"
        );
    }
}
