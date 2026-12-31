//! Folders with a view of their own (spec 40 F41): the user asked NotFinder
//! to remember how this folder is shown. One global, loaded at startup and
//! kept in `folder_views.json`; `listing/folder_view.rs` applies it.
//!
//! Folders are told apart by the path a tab shows. The disk is never asked,
//! so an ejected drive's folders keep their views until it is back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gpui::{App, Global};
use nf_core::SortSpec;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::listing::ViewMode;

/// How a listing is shown. More settings can join as optional fields, where
/// `None` follows the setting for all folders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderView {
    pub view: ViewMode,
    pub sort: SortSpec,
}

/// The remembered views, by folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderViews(BTreeMap<PathBuf, FolderView>);

impl Global for FolderViews {}

impl FolderViews {
    /// The views in `folder_views.json`. An entry that can't be read
    /// (broken, or from a newer version) is skipped.
    fn from_json(file: &Value) -> Self {
        let folders = file.get("folders").and_then(Value::as_object);
        let views = folders.into_iter().flatten().filter_map(|(path, view)| {
            let view = serde_json::from_value(view.clone()).ok()?;
            Path::new(path)
                .is_absolute()
                .then(|| (PathBuf::from(path), view))
        });
        FolderViews(views.collect())
    }

    fn to_json(&self) -> Value {
        let folders: serde_json::Map<String, Value> = self
            .0
            .iter()
            .filter_map(|(path, view)| Some((path.to_str()?.to_string(), json!(view))))
            .collect();
        json!({ "folders": folders })
    }
}

fn file() -> PathBuf {
    crate::paths::support_dir().join("folder_views.json")
}

pub fn init(cx: &mut App) {
    let json: Value = crate::paths::read_json(&file()).unwrap_or_default();
    cx.set_global(FolderViews::from_json(&json));
}

/// The view remembered for `folder`, if it has one.
pub fn get(folder: &Path, cx: &App) -> Option<FolderView> {
    cx.global::<FolderViews>().0.get(folder).cloned()
}

/// How many folders have a remembered view.
pub fn count(cx: &App) -> usize {
    cx.global::<FolderViews>().0.len()
}

/// Forget the views of all folders.
pub fn forget_all(cx: &mut App) {
    replace(FolderViews::default(), cx);
}

/// Remember `view` for `folder`; `None` forgets the one it has. Every
/// listing that shows the folder follows (`cx.observe_global`).
pub fn set(folder: &Path, view: Option<FolderView>, cx: &mut App) {
    let mut views = cx.global::<FolderViews>().clone();
    match view {
        Some(view) => views.0.insert(folder.to_path_buf(), view),
        None => views.0.remove(folder),
    };
    replace(views, cx);
}

fn replace(views: FolderViews, cx: &mut App) {
    if views == *cx.global::<FolderViews>() {
        return;
    }
    cx.set_global(views.clone());
    save_in_background(views, cx);
    cx.refresh_windows();
}

/// Saves run one at a time and in order: a later change is never
/// overwritten by an earlier one.
fn save_in_background(views: FolderViews, cx: &App) {
    static PENDING: Mutex<Option<FolderViews>> = Mutex::new(None);
    static WRITING: Mutex<()> = Mutex::new(());
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(views);
    cx.background_executor()
        .spawn(async move {
            let _one_at_a_time = WRITING.lock().unwrap_or_else(|e| e.into_inner());
            let latest = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take();
            let Some(views) = latest else {
                return; // Another save already wrote it.
            };
            let result = serde_json::to_vec_pretty(&views.to_json())
                .map_err(std::io::Error::other)
                .and_then(|json| crate::paths::write_atomic(&file(), &json));
            if let Err(e) = result {
                log::error!("can't save {}: {e}", file().display());
            }
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::{SortDirection, SortKey};

    fn by_date() -> FolderView {
        FolderView {
            view: ViewMode::List,
            sort: SortSpec {
                key: SortKey::DateModified,
                direction: SortDirection::Descending,
            },
        }
    }

    #[test]
    fn views_survive_a_round_trip() {
        let mut views = FolderViews::default();
        views.0.insert("/Users/me/Downloads".into(), by_date());
        views.0.insert(
            "/Users/me/Pictures".into(),
            FolderView {
                view: ViewMode::Gallery,
                ..Default::default()
            },
        );
        assert_eq!(FolderViews::from_json(&views.to_json()), views);
    }

    #[test]
    fn unreadable_entries_leave_the_others_alone() {
        let json = json!({
            "future": 1,
            "folders": {
                "/a": { "view": "gallery", "icon_size": 96 },
                "/b": { "sort": { "key": "date_modified", "direction": "descending" } },
                "/from-a-newer-version": { "view": "timeline" },
                "/broken": 7,
                "relative": { "view": "icons" }
            }
        });
        let views = FolderViews::from_json(&json).0;
        assert_eq!(views.len(), 2);
        assert_eq!(views[Path::new("/a")].view, ViewMode::Gallery);
        assert_eq!(views[Path::new("/a")].sort, SortSpec::default());
        assert_eq!(views[Path::new("/b")], by_date());
    }

    #[test]
    fn a_broken_file_holds_nothing() {
        for json in [json!(null), json!([]), json!({}), json!({ "folders": [] })] {
            assert_eq!(FolderViews::from_json(&json), FolderViews::default());
        }
    }
}
