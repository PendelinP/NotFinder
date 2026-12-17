//! Where a tab has been along its current path: the breadcrumb's forward
//! tail (spec 14 "Breadcrumb") and "the folder you came up from" for
//! swipes (spec 40 F21).

use std::path::Path;

use super::location::TabLocation;

/// Whether `ancestor` is `location` itself or one of its enclosing folders
/// (same kind of location, same server).
pub fn is_ancestor_or_self(ancestor: &TabLocation, location: &TabLocation) -> bool {
    match (ancestor, location) {
        (TabLocation::Local(a), TabLocation::Local(b)) => b.starts_with(a),
        (TabLocation::Remote(a), TabLocation::Remote(b)) => {
            std::sync::Arc::ptr_eq(&a.vfs, &b.vfs) && remote_starts_with(&b.path, &a.path)
        }
        (TabLocation::DiskUsage(a), TabLocation::DiskUsage(b)) => {
            a.root == b.root && b.path.starts_with(&a.path)
        }
        (TabLocation::Trash, _) => location.is_in_trash(),
        _ => ancestor == location,
    }
}

fn remote_starts_with(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    prefix.is_empty() || Path::new(path).starts_with(prefix)
}

/// The deepest folder to remember after showing `new`: the previous
/// deepest folder while `new` is on its path, otherwise `new`.
pub fn deepest_after(deepest: Option<&TabLocation>, new: &TabLocation) -> TabLocation {
    match deepest {
        Some(deep) if is_ancestor_or_self(new, deep) => deep.clone(),
        _ => new.clone(),
    }
}

/// The folder a tab came up from: the previous history entry when it lies
/// directly inside the current folder.
pub fn came_up_from(previous: Option<&TabLocation>, current: &TabLocation) -> Option<TabLocation> {
    let previous = previous?;
    (previous.parent().as_ref() == Some(current)).then(|| previous.clone())
}

/// Whether swipes at `location` go Back and Forward instead of up and down:
/// at the top of Disk Usage and in Duplicates, where there is no folder to
/// go up to.
pub fn swipes_through_history(location: &TabLocation) -> bool {
    match location {
        TabLocation::DiskUsage(_) => location.parent().is_none(),
        TabLocation::Duplicates(_) => true,
        _ => false,
    }
}

/// How many steps Back lead out of the Disk Usage scan shown at `top`, to
/// where it was opened from: past every visit inside that scan. `back` is
/// the back history, oldest first. `None` when no visit lies outside.
pub fn steps_back_out_of(top: &TabLocation, back: &[TabLocation]) -> Option<usize> {
    back.iter()
        .rev()
        .position(|location| !is_ancestor_or_self(top, location))
        .map(|index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(p: &str) -> TabLocation {
        TabLocation::local(p)
    }

    #[test]
    fn forward_tail_survives_moving_up() {
        let deep = deepest_after(None, &local("/p/q/r"));
        assert_eq!(deep, local("/p/q/r"));
        let deep = deepest_after(Some(&deep), &local("/p/q"));
        assert_eq!(deep, local("/p/q/r"));
        let deep = deepest_after(Some(&deep), &local("/p"));
        assert_eq!(deep, local("/p/q/r"));
        // Going back down keeps it; elsewhere resets it.
        assert_eq!(deepest_after(Some(&deep), &local("/p/q")), local("/p/q/r"));
        assert_eq!(deepest_after(Some(&deep), &local("/p/x")), local("/p/x"));
        assert_eq!(
            deepest_after(Some(&deep), &local("/p/q/r/s")),
            local("/p/q/r/s")
        );
    }

    #[test]
    fn the_trash_holds_the_folders_in_it() {
        let old = TabLocation::local(nf_core::places::home_dir().join(".Trash/Old"));
        assert!(is_ancestor_or_self(&TabLocation::Trash, &old));
        assert!(!is_ancestor_or_self(&TabLocation::Trash, &local("/p")));
        assert_eq!(
            came_up_from(Some(&old), &TabLocation::Trash),
            Some(old.clone())
        );
        assert_eq!(deepest_after(Some(&old), &TabLocation::Trash), old);
    }

    #[test]
    fn ancestors_respect_component_boundaries() {
        assert!(is_ancestor_or_self(&local("/p"), &local("/p/q")));
        assert!(is_ancestor_or_self(&local("/"), &local("/p")));
        assert!(!is_ancestor_or_self(&local("/p/q"), &local("/p/qr")));
        assert!(!is_ancestor_or_self(&local("/p/q"), &TabLocation::Settings));
    }

    #[test]
    fn only_the_top_of_disk_usage_swipes_through_history() {
        let top = TabLocation::disk_usage("/p");
        let inside = top.child("q").unwrap();
        assert!(swipes_through_history(&top));
        assert!(!swipes_through_history(&inside));
        assert!(!swipes_through_history(&local("/")));
        assert!(!swipes_through_history(&local("/p")));
        assert!(swipes_through_history(&TabLocation::duplicates("/p")));
    }

    #[test]
    fn back_out_of_disk_usage_skips_the_visits_inside_the_scan() {
        let top = TabLocation::disk_usage("/p");
        let inside = top.child("q").unwrap();
        let other_scan = TabLocation::disk_usage("/x");
        // Oldest first, as in the history: opened from /p, zoomed in, came up.
        let back = [local("/p"), top.clone(), inside.clone()];
        assert_eq!(steps_back_out_of(&top, &back), Some(3));
        assert_eq!(
            steps_back_out_of(&top, &[other_scan, inside.clone()]),
            Some(2)
        );
        assert_eq!(steps_back_out_of(&top, &[inside]), None);
        assert_eq!(steps_back_out_of(&top, &[]), None);
    }

    #[test]
    fn came_up_from_the_child() {
        let r = local("/p/q/r");
        assert_eq!(came_up_from(Some(&r), &local("/p/q")), Some(r.clone()));
        assert_eq!(came_up_from(Some(&local("/x/y")), &local("/p/q")), None);
        assert_eq!(came_up_from(Some(&r), &local("/p")), None);
        assert_eq!(came_up_from(None, &local("/p/q")), None);
    }
}
