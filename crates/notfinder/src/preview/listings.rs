//! Folder and archive listings (spec 32 §4.6, §4.7): up to 300 rows of a
//! 16 px icon and a name, with a muted header line.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, App, SharedString, UniformListScrollHandle,
};
use nf_core::archive::{list_archive, ArchiveKind};
use nf_core::format::format_count;
use nf_core::Entry;
use nf_i18n::{tf, tr};

use super::content::PreviewContent;
use crate::theme::Colors;

pub const MAX_ROWS: usize = 300;
const ROW_HEIGHT: f32 = 22.0;

#[derive(Clone, Debug)]
pub struct ListRow {
    pub name: SharedString,
    pub is_dir: bool,
    /// Real items (folders) have a path for their icon; archive entries
    /// don't.
    pub path: Option<PathBuf>,
}

/// A folder's or archive's first rows and the total count.
#[derive(Clone, Debug)]
pub struct ItemList {
    pub header: SharedString,
    pub rows: Vec<ListRow>,
    pub total: usize,
}

impl ItemList {
    pub fn byte_size(&self) -> usize {
        self.rows.iter().map(|r| r.name.len() + 64).sum()
    }
}

/// Header line of a folder listing.
pub fn folder_header(count: usize) -> String {
    if count == 0 {
        tr("Empty folder").to_string()
    } else {
        format_count(count, tr("item"), tr("items"))
    }
}

/// Sort folders first, then by case-insensitive name.
fn sort_rows(rows: &mut [(String, bool)]) {
    rows.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
}

/// List a folder: hidden (dot) entries skipped, folders first.
pub fn folder(path: &Path) -> std::io::Result<ItemList> {
    let mut items: Vec<(String, bool)> = std::fs::read_dir(path)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let is_dir = match entry.file_type() {
                Ok(t) if t.is_symlink() => entry.path().is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            Some((name, is_dir))
        })
        .collect();
    let total = items.len();
    sort_rows(&mut items);
    let rows = items
        .into_iter()
        .take(MAX_ROWS)
        .map(|(name, is_dir)| ListRow {
            path: Some(path.join(&name)),
            name: name.into(),
            is_dir,
        })
        .collect();
    Ok(ItemList {
        header: folder_header(total).into(),
        rows,
        total,
    })
}

/// List an archive in archive order.
pub fn archive(path: &Path, kind: ArchiveKind) -> ItemList {
    let listing = list_archive(path, kind, MAX_ROWS);
    ItemList {
        header: tf!(
            "Archive · {}",
            format_count(listing.total, tr("item"), tr("items"))
        )
        .into(),
        rows: listing
            .items
            .into_iter()
            .map(|item| ListRow {
                name: item.name.into(),
                is_dir: item.is_dir,
                path: None,
            })
            .collect(),
        total: listing.total,
    }
}

fn row_icon(row: &ListRow, cx: &mut App) -> Option<Arc<gpui::RenderImage>> {
    match &row.path {
        Some(path) => {
            let mut entry = Entry::synthetic(&row.name, row.is_dir);
            entry.path = path.clone();
            crate::icons::entry_icon(&entry, true, cx)
        }
        None if row.is_dir => crate::icons::folder_icon(cx),
        None => crate::icons::name_icon(&row.name, cx),
    }
}

/// The listing: header line, rows, "…and N more".
pub fn render(
    content: &Arc<PreviewContent>,
    list: &ItemList,
    scroll: &UniformListScrollHandle,
    theme: &Colors,
) -> AnyElement {
    let content = content.clone();
    let more = list.total.saturating_sub(list.rows.len());
    let row_count = list.rows.len() + usize::from(more > 0);
    let (text, muted, folder) = (theme.text, theme.text_muted, theme.folder_name);
    let rows = uniform_list("preview-list-rows", row_count, move |range, _, cx| {
        let (PreviewContent::Folder(list) | PreviewContent::Archive(list)) = &*content else {
            return Vec::new();
        };
        range
            .map(|ix| {
                let row_base = div()
                    .h(px(ROW_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.));
                let Some(row) = list.rows.get(ix) else {
                    let more = list.total - list.rows.len();
                    return row_base
                        .text_color(muted)
                        .child(tf!(
                            "…and {} more",
                            nf_core::format::group_thousands(more as u64)
                        ))
                        .into_any_element();
                };
                let icon = row_icon(row, cx);
                row_base
                    .child(
                        div()
                            .flex_none()
                            .size(px(16.))
                            .children(icon.map(|i| img(i).size(px(16.)))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if row.is_dir { folder } else { text })
                            .child(row.name.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    })
    .track_scroll(scroll.clone())
    .size_full();
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .text_size(px(12.))
        .child(
            div()
                .flex_none()
                .text_color(theme.text_muted)
                .child(list.header.clone()),
        )
        .child(div().flex_1().min_h_0().w_full().child(rows))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        assert_eq!(folder_header(0), "Empty folder");
        assert_eq!(folder_header(1), "1 item");
        assert_eq!(folder_header(1200), "1,200 items");
    }

    #[test]
    fn lists_a_folder() {
        let dir = std::env::temp_dir().join(format!("nf-preview-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("zeta")).unwrap();
        std::fs::write(dir.join("Alpha.txt"), b"").unwrap();
        std::fs::write(dir.join("beta.txt"), b"").unwrap();
        std::fs::write(dir.join(".hidden"), b"").unwrap();
        let list = folder(&dir).unwrap();
        let names: Vec<_> = list.rows.iter().map(|r| r.name.as_ref()).collect();
        assert_eq!(names, vec!["zeta", "Alpha.txt", "beta.txt"]);
        assert_eq!(list.total, 3);
        assert_eq!(list.header.as_ref(), "3 items");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
