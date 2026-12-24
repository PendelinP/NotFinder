//! The order of Favorites (spec 40 F37), remembered as
//! `sidebar.favorite_order`. Dragging the rows: `reorder.rs`. Pure.

use super::favorites::{DEFAULT_FAVORITES, DISK_USAGE_ID, RECENTS_ID, TRASH_ID};

/// Every Favorite's id, top to bottom: the `saved` order, then those it
/// doesn't name, in the default order.
pub fn ordered(saved: &[String]) -> Vec<&'static str> {
    let folders = DEFAULT_FAVORITES.iter().map(|(id, _)| *id);
    let mut ids: Vec<&'static str> = [DISK_USAGE_ID, RECENTS_ID, TRASH_ID]
        .into_iter()
        .chain(folders)
        .collect();
    ids.sort_by_key(|id| saved.iter().position(|s| s == id).unwrap_or(saved.len()));
    ids
}

/// The order to save after `id` was dropped on edge `edge` of the `shown`
/// Favorites. It names every one, so a removed Favorite comes back where it
/// was. Empty when that is the default order again.
pub fn moved(
    saved: &[String],
    shown: &[&'static str],
    id: &'static str,
    edge: usize,
) -> Vec<String> {
    let mut ids = ordered(saved);
    ids.retain(|i| *i != id);
    // Right below the one above the edge, or first of all.
    let at = edge
        .checked_sub(1)
        .and_then(|above| shown.get(above))
        .and_then(|above| ids.iter().position(|i| i == above))
        .map_or(0, |above| above + 1);
    ids.insert(at, id);
    if ids == ordered(&[]) {
        return Vec::new();
    }
    ids.into_iter().map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: [&str; 11] = [
        "disk-usage",
        "recents",
        "trash",
        "home",
        "applications",
        "desktop",
        "documents",
        "downloads",
        "pictures",
        "music",
        "movies",
    ];

    fn strings(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn no_saved_order_is_the_default() {
        assert_eq!(ordered(&[]), DEFAULT);
    }

    #[test]
    fn unknown_missing_and_repeated_ids_do_no_harm() {
        let order = ordered(&strings(&["bogus", "music", "home", "music"]));
        assert_eq!(order[..4], ["music", "home", "disk-usage", "recents"]);
        assert_eq!(order.len(), DEFAULT.len());
    }

    #[test]
    fn a_favorite_moves_to_the_edge_it_is_dropped_on() {
        let after = |id, edge| ordered(&moved(&[], &DEFAULT, id, edge));
        assert_eq!(after("downloads", 0)[..2], ["downloads", "disk-usage"]);
        assert_eq!(after("downloads", 3)[2..5], ["trash", "downloads", "home"]);
        assert_eq!(after("disk-usage", 11)[9..], ["movies", "disk-usage"]);
        assert_eq!(
            after("recents", 5)[2..5],
            ["home", "applications", "recents"]
        );
    }

    #[test]
    fn moving_it_back_forgets_the_order() {
        let order = moved(&[], &DEFAULT, "trash", 11);
        assert_eq!(order.len(), DEFAULT.len());
        assert!(moved(&order, &ordered(&order), "trash", 2).is_empty());
    }

    #[test]
    fn a_removed_favorite_comes_back_where_it_was() {
        // Recents is hidden while Downloads goes to the top and Trash
        // below Home.
        let shown = ["disk-usage", "trash", "home", "downloads"];
        let order = moved(&[], &shown, "downloads", 0);
        let shown = ["downloads", "disk-usage", "trash", "home"];
        let order = moved(&order, &shown, "trash", 4);
        assert_eq!(
            ordered(&order)[..5],
            ["downloads", "disk-usage", "recents", "home", "trash"]
        );
    }
}
