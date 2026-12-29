//! Files dragged over the sidebar's folders (spec 15 "The sidebar"): the
//! folder under the pointer lights up and takes them, with the same rules
//! as a folder in the file list. In a tree, resting on a closed folder
//! opens it, so that a drop can go deeper.
//!
//! What a move of the pointer hits comes from GPUI's hit test, like the
//! highlight and the drop itself, so the three always agree: rows that are
//! scrolled away or still folding are not hit. The sidebar announces every
//! move ([`Tree::files_moved`]) before the row under the pointer hears of it.

use std::path::{Path, PathBuf};

use gpui::{prelude::*, App, Context, Div, Entity, ExternalPaths, SharedString, Stateful, Task};
use nf_core::volumes::same_volume;
use nf_macos::drag::{held_modifiers, set_drop_badge, DropBadge};

use super::Tree;
use crate::listing::drop_into;
use crate::theme::{ActiveTheme, Colors};

/// A folder row the files are over.
struct Over {
    section: SharedString,
    folder: PathBuf,
    /// Whether the files are on the folder's volume, once looked up.
    same_volume: Option<bool>,
    _lookup: Option<Task<()>>,
    /// Opens the folder when the files have rested on it long enough.
    spring: Option<Task<()>>,
}

impl Over {
    fn is(&self, section: &str, folder: &Path) -> bool {
        self.section == section && self.folder == folder
    }
}

/// The files dragged over the sidebar, and where they are.
#[derive(Default)]
pub struct FileDrag {
    paths: Vec<PathBuf>,
    over: Option<Over>,
    /// The row of the move before, while no row was hit by this one.
    before: Option<Over>,
    /// A move was announced and hit no row yet.
    moving: bool,
}

impl FileDrag {
    fn moved(&mut self) {
        self.before = self.over.take();
        self.moving = true;
    }

    /// The announced move hit the row of `folder`. Returns the row, and
    /// whether the files have just come to it; `None` for a move that has
    /// nothing to do with files.
    fn hit(&mut self, section: &SharedString, folder: &Path) -> Option<(&mut Over, bool)> {
        if !std::mem::take(&mut self.moving) {
            return None;
        }
        let before = self.before.take().filter(|o| o.is(section, folder));
        let new = before.is_none();
        let over = self.over.insert(before.unwrap_or_else(|| Over {
            section: section.clone(),
            folder: folder.to_path_buf(),
            same_volume: None,
            _lookup: None,
            spring: None,
        }));
        Some((over, new))
    }

    fn is_over(&self, section: &str, folder: &Path) -> bool {
        self.over.as_ref().is_some_and(|o| o.is(section, folder))
    }
}

/// Whether a drop of `paths` on `folder` would leave all of them out: a
/// folder doesn't go into itself or a folder of its own.
fn goes_into_itself(paths: &[PathBuf], folder: &Path) -> bool {
    !paths.is_empty() && paths.iter().all(|p| folder.starts_with(p))
}

impl Tree {
    /// `paths` were dragged on, over the sidebar. Call it for every move,
    /// before the rows get it.
    pub fn files_moved(&mut self, paths: Vec<PathBuf>) {
        self.files.paths = paths;
        self.files.moved();
    }

    /// The files are not over the sidebar any more, or were dropped.
    pub fn files_left(&mut self) {
        self.files = FileDrag::default();
    }

    /// The files are over the row of `folder`. `closed`: it is a folder of
    /// a tree that could open.
    fn files_over(
        &mut self,
        section: &SharedString,
        folder: &Path,
        closed: bool,
        cx: &mut Context<Self>,
    ) {
        let first = self.files.paths.first().cloned();
        let nothing_to_do = goes_into_itself(&self.files.paths, folder);
        let Some((over, new)) = self.files.hit(section, folder) else {
            return;
        };
        if let Some(first) = first.filter(|_| new) {
            // Not on the main thread: a server may take its time.
            let dest = folder.to_path_buf();
            let lookup = cx
                .background_executor()
                .spawn(async move { same_volume(&first, &dest) });
            over._lookup = Some(cx.spawn(async move |this, cx| {
                let same = lookup.await;
                this.update(cx, |this, _| {
                    if let Some(over) = &mut this.files.over {
                        over.same_volume = Some(same);
                    }
                })
                .ok();
            }));
        }
        if closed && over.spring.is_none() {
            over.spring = nf_macos::finder::spring_loading().map(|delay| {
                let (section, folder) = (section.clone(), folder.to_path_buf());
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    this.update(cx, |this, cx| this.spring_open(&section, &folder, cx))
                        .ok();
                })
            });
        }
        // macOS asks again and again while the pointer rests, so the badge
        // is right as soon as the volumes are known.
        set_drop_badge(if nothing_to_do {
            DropBadge::None
        } else {
            DropBadge::for_drop(held_modifiers(), over.same_volume)
        });
    }

    /// The files have rested on `folder`. It stays open afterwards, as in
    /// Windows Explorer.
    fn spring_open(&mut self, section: &str, folder: &Path, cx: &mut Context<Self>) {
        let still_there = cx.has_active_drag() && self.files.is_over(section, folder);
        if still_there && !self.is_expanded(section, folder) {
            self.toggle(section, folder, cx);
        }
    }

    /// Developer tool (`app/smoke.rs`): the folder that is lit up.
    pub fn file_target(&self) -> Option<&Path> {
        self.files.over.as_ref().map(|o| o.folder.as_path())
    }
}

/// How a sidebar row looks while files are over it.
pub fn lit_up(theme: &Colors) -> impl Fn(gpui::StyleRefinement) -> gpui::StyleRefinement {
    let (tint, text) = (theme.accent.opacity(0.2), theme.sidebar_text);
    // The open folder's row may have a text colour made for its own background.
    move |style| style.bg(tint).text_color(text)
}

/// Lets `row` take files into `folder`. `closed`: see [`Tree::files_over`].
pub fn takes_files(
    row: Stateful<Div>,
    tree: &Entity<Tree>,
    section: SharedString,
    folder: PathBuf,
    closed: bool,
    cx: &App,
) -> Stateful<Div> {
    let lit_up = lit_up(cx.theme());
    let (over, dropped) = (tree.clone(), tree.clone());
    let dest = folder.clone();
    row.drag_over::<ExternalPaths>(move |style, _, _, _| lit_up(style))
        .on_mouse_move(move |_, _, cx| {
            if cx.has_active_drag() {
                over.update(cx, |t, cx| t.files_over(&section, &folder, closed, cx));
            }
        })
        .on_drop::<ExternalPaths>(move |paths, window, cx| {
            dropped.update(cx, |t, _| t.files_left());
            drop_into(paths, dest.clone(), window, cx);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(drag: &mut FileDrag, section: &'static str, folder: &str) -> Option<bool> {
        let hit = drag.hit(&section.into(), Path::new(folder));
        hit.map(|(_, new)| new)
    }

    #[test]
    fn resting_on_a_row_is_not_coming_to_it_again() {
        let mut drag = FileDrag::default();
        drag.moved();
        assert_eq!(hit(&mut drag, "favorites", "/me/Documents"), Some(true));
        drag.moved();
        assert_eq!(hit(&mut drag, "favorites", "/me/Documents"), Some(false));
        // The same folder in another section is another row.
        drag.moved();
        assert_eq!(hit(&mut drag, "this-mac", "/me/Documents"), Some(true));
        assert!(drag.is_over("this-mac", Path::new("/me/Documents")));
        assert!(!drag.is_over("favorites", Path::new("/me/Documents")));
    }

    #[test]
    fn leaving_a_row_and_coming_back_starts_over() {
        let mut drag = FileDrag::default();
        drag.moved();
        hit(&mut drag, "favorites", "/me/Documents");
        // Between two rows: this one hits nothing.
        drag.moved();
        assert!(!drag.is_over("favorites", Path::new("/me/Documents")));
        drag.moved();
        assert_eq!(hit(&mut drag, "favorites", "/me/Documents"), Some(true));
    }

    #[test]
    fn moves_without_files_do_not_count() {
        // A tab dragged across the sidebar is not announced.
        let mut drag = FileDrag::default();
        assert_eq!(hit(&mut drag, "favorites", "/me/Documents"), None);
        assert!(!drag.is_over("favorites", Path::new("/me/Documents")));
    }

    #[test]
    fn a_folder_does_not_go_into_itself() {
        let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect::<Vec<_>>();
        let folder = Path::new("/me/Projects/Site");
        assert!(goes_into_itself(&paths(&["/me/Projects/Site"]), folder));
        assert!(goes_into_itself(&paths(&["/me/Projects"]), folder));
        assert!(!goes_into_itself(&paths(&["/me/Projects/Site 2"]), folder));
        // The rest of the selection still goes there.
        let both = paths(&["/me/Projects", "/me/a.txt"]);
        assert!(!goes_into_itself(&both, folder));
        assert!(!goes_into_itself(&[], folder));
    }
}
