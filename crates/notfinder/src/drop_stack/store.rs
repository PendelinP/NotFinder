//! The one Drop Stack of the app: a global, saved as `drop_stack.json` in
//! the support folder. It is changed only through [`update`], which saves
//! it in the background and redraws the windows.
//!
//! Which files are gone is looked up in the background after every change
//! and every 3 s, so drawing never touches the disk.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gpui::{App, AsyncApp, Global, Task};
use nf_core::drop_stack::presence::Presence;
use nf_core::drop_stack::{DropStack, Group, Which};

const PRESENCE_REFRESH: Duration = Duration::from_secs(3);

/// Files of the stack that are being dragged out of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub which: Which,
    pub paths: Vec<PathBuf>,
}

struct Store {
    stack: DropStack,
    /// The files that aren't in their place, and why.
    away: HashMap<PathBuf, Presence>,
    /// Files a running delivery takes along.
    on_the_way: Rc<RefCell<HashSet<PathBuf>>>,
    /// Files that were dragged from the stack to the Trash and leave it
    /// once they are there.
    to_trash: HashSet<PathBuf>,
    /// Groups that show their files, by id. Not saved.
    expanded: HashSet<u64>,
    drag: Option<Drag>,
    check: Option<Task<()>>,
}

impl Global for Store {}

fn file() -> PathBuf {
    crate::paths::support_dir().join("drop_stack.json")
}

pub fn init(cx: &mut App) {
    let mut stack: DropStack = crate::paths::read_json(&file()).unwrap_or_default();
    stack.tidy();
    cx.set_global(Store {
        stack,
        away: HashMap::new(),
        on_the_way: Rc::default(),
        to_trash: HashSet::new(),
        expanded: HashSet::new(),
        drag: None,
        check: None,
    });
    cx.on_app_quit(|cx| {
        if let Some(json) = encode(stack_of(cx)) {
            write(&json, GENERATION.load(Ordering::SeqCst));
        }
        async {}
    })
    .detach();
    check_presence(cx);
}

/// The stack. Empty before [`init`].
pub fn stack_of(cx: &App) -> &DropStack {
    static EMPTY: DropStack = DropStack::EMPTY;
    cx.try_global::<Store>().map_or(&EMPTY, |s| &s.stack)
}

/// Change the stack, save it and redraw.
pub fn update<R>(cx: &mut App, change: impl FnOnce(&mut DropStack) -> R) -> R {
    let store = cx.global_mut::<Store>();
    let before = store.stack.clone();
    let result = change(&mut store.stack);
    if store.stack != before {
        let (stack, expanded) = (&store.stack, &mut store.expanded);
        expanded.retain(|id| stack.group(*id).is_some());
        save(cx);
        check_presence(cx);
        cx.refresh_windows();
    }
    result
}

/// Why `path` isn't in its place, if it isn't.
pub fn away<'a>(cx: &'a App, path: &Path) -> Option<&'a Presence> {
    cx.try_global::<Store>()?.away.get(path)
}

/// Whether any file of the stack isn't in its place (cheap, for drawing).
pub fn any_away(cx: &App) -> bool {
    cx.try_global::<Store>().is_some_and(|s| !s.away.is_empty())
}

pub fn is_expanded(cx: &App, group: u64) -> bool {
    cx.try_global::<Store>()
        .is_some_and(|s| s.expanded.contains(&group))
}

pub fn toggle_expanded(cx: &mut App, group: u64) {
    let expanded = &mut cx.global_mut::<Store>().expanded;
    if !expanded.remove(&group) {
        expanded.insert(group);
    }
    cx.refresh_windows();
}

/// The drag out of the stack that is running, if one is.
pub fn drag(cx: &App) -> Option<&Drag> {
    cx.try_global::<Store>()?.drag.as_ref()
}

pub fn set_drag(cx: &mut App, drag: Option<Drag>) {
    cx.global_mut::<Store>().drag = drag;
    cx.refresh_windows();
}

/// The files of `which` that can be delivered now: in their place and not
/// on the way already.
pub fn ready(cx: &App, which: &Which) -> Vec<PathBuf> {
    let mut paths = stack_of(cx).paths(which);
    paths.retain(|path| away(cx, path).is_none() && !is_on_the_way(cx, path));
    paths
}

/// The group whose turn it is when they are delivered one by one.
pub fn next_group(cx: &App) -> Option<u64> {
    stack_of(cx).next_group(|path| away(cx, path).is_none() && !is_on_the_way(cx, path))
}

/// Whether a running delivery takes `path` along.
pub fn is_on_the_way(cx: &App, path: &Path) -> bool {
    cx.try_global::<Store>()
        .is_some_and(|s| s.on_the_way.borrow().contains(path))
}

/// Files that are being delivered, until it is dropped: when they arrived
/// or stayed, but also when the user stops at a question.
pub struct Flight {
    pub paths: Vec<PathBuf>,
    on_the_way: Rc<RefCell<HashSet<PathBuf>>>,
    cx: AsyncApp,
}

impl Drop for Flight {
    fn drop(&mut self) {
        let mut on_the_way = self.on_the_way.borrow_mut();
        for path in &self.paths {
            on_the_way.remove(path);
        }
        // Every window shows the files as waiting again. Later, because the
        // app is busy with whatever drops this.
        let cx = self.cx.clone();
        let executor = self.cx.foreground_executor();
        executor
            .spawn(async move { cx.update(|cx| cx.refresh_windows()).ok() })
            .detach();
    }
}

/// Start a delivery of `paths`: those that aren't on the way already, so
/// that a second click doesn't deliver anything twice.
pub fn depart(cx: &mut App, mut paths: Vec<PathBuf>) -> Flight {
    let on_the_way = cx.global::<Store>().on_the_way.clone();
    paths.retain(|path| on_the_way.borrow_mut().insert(path.clone()));
    cx.refresh_windows();
    Flight {
        paths,
        on_the_way,
        cx: cx.to_async(),
    }
}

/// The running drag out of the stack was dropped on the Trash.
pub fn dropped_on_trash(cx: &mut App) {
    let store = cx.global_mut::<Store>();
    if let Some(drag) = &store.drag {
        store.to_trash = drag.paths.iter().cloned().collect();
    }
}

/// `trashed` went to the Trash: take those off that were dragged there from
/// the stack. Any other is missing from now on, like one that was deleted
/// elsewhere.
pub fn take_trashed(cx: &mut App, trashed: &[PathBuf]) -> Vec<Group> {
    let to_trash = std::mem::take(&mut cx.global_mut::<Store>().to_trash);
    let leaving: Vec<PathBuf> = trashed
        .iter()
        .filter(|path| to_trash.contains(*path))
        .cloned()
        .collect();
    if leaving.is_empty() {
        return Vec::new();
    }
    update(cx, |stack| stack.take(&leaving))
}

/// An operation was undone or redone: put `back` on the stack or take
/// `off` what it had delivered.
pub fn follow_undo(cx: &mut App, back: &[Group], off: &[Group]) {
    if back.is_empty() && off.is_empty() {
        return;
    }
    update(cx, |stack| {
        stack.take(off.iter().flat_map(Group::paths));
        stack.put_back(back);
    });
}

/// Look now which files are gone, and again every few seconds while there
/// is anything on the stack.
pub fn check_presence(cx: &mut App) {
    if stack_of(cx).is_empty() {
        let store = cx.global_mut::<Store>();
        store.away.clear();
        store.check = None;
        return;
    }
    let check = cx.spawn(async move |cx| loop {
        let Ok(paths) = cx.update(|cx| {
            let groups = stack_of(cx).groups();
            groups
                .iter()
                .flat_map(Group::paths)
                .cloned()
                .collect::<Vec<_>>()
        }) else {
            break;
        };
        let away = cx
            .background_executor()
            .spawn(async move {
                paths
                    .into_iter()
                    .filter_map(|path| match Presence::of(&path) {
                        Presence::Here => None,
                        away => Some((path, away)),
                    })
                    .collect::<HashMap<_, _>>()
            })
            .await;
        let alive = cx.update(|cx| {
            if cx.global::<Store>().away != away {
                cx.global_mut::<Store>().away = away;
                cx.refresh_windows();
            }
        });
        if alive.is_err() {
            break;
        }
        cx.background_executor().timer(PRESENCE_REFRESH).await;
    });
    cx.global_mut::<Store>().check = Some(check);
}

/// Counts the changes, so that the file always ends up with the latest.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// The generation the file holds.
static WRITTEN: Mutex<u64> = Mutex::new(0);

fn encode(stack: &DropStack) -> Option<Vec<u8>> {
    serde_json::to_vec_pretty(stack)
        .inspect_err(|e| log::error!("can't encode the Drop Stack: {e}"))
        .ok()
}

fn save(cx: &App) {
    let Some(json) = encode(stack_of(cx)) else {
        return;
    };
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    cx.background_executor()
        .spawn(async move { write(&json, generation) })
        .detach();
}

/// Write the file, unless it holds this or a later generation.
fn write(json: &[u8], generation: u64) {
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if *written >= generation {
        return;
    }
    match crate::paths::write_atomic(&file(), json) {
        Ok(()) => *written = generation,
        Err(e) => log::error!("can't save the Drop Stack: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::drop_stack::StackItem;

    #[test]
    fn the_file_keeps_groups_and_their_order() {
        let mut stack = DropStack::default();
        for (path, folder) in [("/d/a", false), ("/e/Ü – photos", true)] {
            stack.add(vec![StackItem {
                path: path.into(),
                folder,
            }]);
        }
        stack.remove_group(0);
        let mut read: DropStack = serde_json::from_slice(&encode(&stack).unwrap()).unwrap();
        read.tidy();
        assert_eq!(read, stack);
    }

    #[test]
    fn an_older_or_partly_known_file_still_loads() {
        let json = r#"{"groups":[{"id":3,"items":[{"path":"/d/a"}],"later":1}],"view":"compact"}"#;
        let mut read: DropStack = serde_json::from_str(json).unwrap();
        read.tidy();
        assert_eq!(read.count(), 1);
        assert!(!read.groups()[0].items[0].folder);
    }
}
