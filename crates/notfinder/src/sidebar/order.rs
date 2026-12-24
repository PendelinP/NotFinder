//! An order the user made by dragging, remembered as a list of ids: of
//! Favorites (spec 40 F37, `sidebar.favorite_order`) and of the sidebar's
//! sections (F40, `sidebar.section_order`). The dragging: `reorder.rs`. Pure.

/// The ids of `default`, top to bottom: the `saved` order, then those it
/// doesn't name, in the default order.
pub fn ordered(default: &[&'static str], saved: &[String]) -> Vec<&'static str> {
    let mut ids = default.to_vec();
    ids.sort_by_key(|id| saved.iter().position(|s| s == id).unwrap_or(saved.len()));
    ids
}

/// The order to save after `id` was dropped on edge `edge` of the ones
/// `shown`. It names every one, so a hidden one comes back where it was.
/// Empty when that is the default order again.
pub fn moved(
    default: &[&'static str],
    saved: &[String],
    shown: &[&'static str],
    id: &'static str,
    edge: usize,
) -> Vec<String> {
    let mut ids = ordered(default, saved);
    ids.retain(|i| *i != id);
    // Right below the one above the edge, or first of all.
    let at = edge
        .checked_sub(1)
        .and_then(|above| shown.get(above))
        .and_then(|above| ids.iter().position(|i| i == above))
        .map_or(0, |above| above + 1);
    ids.insert(at, id);
    if ids == default {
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
        assert_eq!(ordered(&DEFAULT, &[]), DEFAULT);
    }

    #[test]
    fn unknown_missing_and_repeated_ids_do_no_harm() {
        let order = ordered(&DEFAULT, &strings(&["bogus", "music", "home", "music"]));
        assert_eq!(order[..4], ["music", "home", "disk-usage", "recents"]);
        assert_eq!(order.len(), DEFAULT.len());
    }

    #[test]
    fn a_favorite_moves_to_the_edge_it_is_dropped_on() {
        let after = |id, edge| ordered(&DEFAULT, &moved(&DEFAULT, &[], &DEFAULT, id, edge));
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
        let order = moved(&DEFAULT, &[], &DEFAULT, "trash", 11);
        assert_eq!(order.len(), DEFAULT.len());
        let shown = ordered(&DEFAULT, &order);
        assert!(moved(&DEFAULT, &order, &shown, "trash", 2).is_empty());
    }

    #[test]
    fn a_removed_favorite_comes_back_where_it_was() {
        // Recents is hidden while Downloads goes to the top and Trash
        // below Home.
        let shown = ["disk-usage", "trash", "home", "downloads"];
        let order = moved(&DEFAULT, &[], &shown, "downloads", 0);
        let shown = ["downloads", "disk-usage", "trash", "home"];
        let order = moved(&DEFAULT, &order, &shown, "trash", 4);
        assert_eq!(
            ordered(&DEFAULT, &order)[..5],
            ["downloads", "disk-usage", "recents", "home", "trash"]
        );
    }
}
