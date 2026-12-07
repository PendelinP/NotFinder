//! Remembered path → object handle lookups for one MTP session.
//!
//! MTP addresses objects by numeric handles, not by path, so resolving
//! `/Internal shared storage/DCIM/Camera` costs one folder listing per level.
//! The cache keeps the answers. It is only a shortcut: every listing refreshes
//! it, every change made through this crate updates it, and a stale handle
//! (the phone re-keyed an object) clears it.

use std::collections::BTreeMap;

use mtp_rs::{ObjectHandle, StorageId};

/// What the cache knows about one object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub storage: StorageId,
    pub handle: ObjectHandle,
    pub is_dir: bool,
}

/// Canonical path (`/<storage>/<name>/...`) → [`Node`].
#[derive(Debug, Default)]
pub(crate) struct HandleCache {
    nodes: BTreeMap<String, Node>,
}

/// The key range of everything strictly below `path`: `path/` up to (not
/// including) `path0`, since `0` is the character after `/`.
fn below(path: &str) -> (String, String) {
    let base = path.trim_end_matches('/');
    (format!("{base}/"), format!("{base}0"))
}

impl HandleCache {
    pub fn get(&self, path: &str) -> Option<Node> {
        self.nodes.get(path).copied()
    }

    /// Remember `node` at `path`. If a different object was cached there, its
    /// cached descendants are dropped too.
    pub fn insert(&mut self, path: String, node: Node) {
        if let Some(old) = self.nodes.get(&path) {
            if old.handle != node.handle || old.storage != node.storage {
                self.remove_below(&path);
            }
        }
        self.nodes.insert(path, node);
    }

    /// Forget `path` and everything below it.
    pub fn remove_subtree(&mut self, path: &str) {
        self.nodes.remove(path);
        self.remove_below(path);
    }

    fn remove_below(&mut self, path: &str) {
        let (from, to) = below(path);
        let doomed: Vec<String> = self.nodes.range(from..to).map(|(k, _)| k.clone()).collect();
        for key in doomed {
            self.nodes.remove(&key);
        }
    }

    /// Record a fresh listing of the folder at `parent`: children that are
    /// gone are forgotten (with their subtrees), the others are updated.
    pub fn replace_children<'a>(
        &mut self,
        parent: &str,
        children: impl IntoIterator<Item = (&'a str, Node)>,
    ) {
        let (from, to) = below(parent);
        let fresh: BTreeMap<String, Node> = children
            .into_iter()
            .map(|(name, node)| (format!("{from}{name}"), node))
            .collect();
        let gone: Vec<String> = self
            .nodes
            .range(from..to)
            .map(|(k, _)| k)
            .filter(|k| !k[parent.trim_end_matches('/').len() + 1..].contains('/'))
            .filter(|k| !fresh.contains_key(*k))
            .cloned()
            .collect();
        for key in gone {
            self.remove_subtree(&key);
        }
        for (path, node) in fresh {
            self.insert(path, node);
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(handle: u64, is_dir: bool) -> Node {
        Node {
            storage: StorageId(0x10001),
            handle: ObjectHandle(handle),
            is_dir,
        }
    }

    fn filled() -> HandleCache {
        let mut c = HandleCache::default();
        c.insert("/S/DCIM".into(), node(1, true));
        c.insert("/S/DCIM/Camera".into(), node(2, true));
        c.insert("/S/DCIM/Camera/a.jpg".into(), node(3, false));
        c.insert("/S/DCIM2".into(), node(4, true));
        c.insert("/S/DCIM-old".into(), node(5, true));
        c
    }

    #[test]
    fn removing_a_subtree_keeps_similar_names() {
        let mut c = filled();
        c.remove_subtree("/S/DCIM");
        assert_eq!(c.get("/S/DCIM"), None);
        assert_eq!(c.get("/S/DCIM/Camera/a.jpg"), None);
        assert_eq!(c.get("/S/DCIM2"), Some(node(4, true)));
        assert_eq!(c.get("/S/DCIM-old"), Some(node(5, true)));
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn a_new_object_under_a_known_path_drops_old_descendants() {
        let mut c = filled();
        c.insert("/S/DCIM".into(), node(1, true));
        assert_eq!(c.len(), 5, "same handle keeps the subtree");
        c.insert("/S/DCIM".into(), node(9, true));
        assert_eq!(c.get("/S/DCIM/Camera"), None);
        assert_eq!(c.get("/S/DCIM"), Some(node(9, true)));
    }

    #[test]
    fn fresh_listings_replace_direct_children_only() {
        let mut c = filled();
        c.replace_children("/S/DCIM", [("Screenshots", node(7, true))]);
        assert_eq!(c.get("/S/DCIM/Camera"), None, "gone from the listing");
        assert_eq!(c.get("/S/DCIM/Camera/a.jpg"), None, "with its subtree");
        assert_eq!(c.get("/S/DCIM/Screenshots"), Some(node(7, true)));
        assert_eq!(c.get("/S/DCIM"), Some(node(1, true)), "parent stays");
        assert_eq!(c.get("/S/DCIM2"), Some(node(4, true)), "siblings stay");

        // Listing the storage root keeps the deeper entries of folders that
        // are still there.
        c.replace_children("/S", [("DCIM", node(1, true)), ("DCIM2", node(4, true))]);
        assert_eq!(c.get("/S/DCIM/Screenshots"), Some(node(7, true)));
        assert_eq!(c.get("/S/DCIM-old"), None);
    }

    #[test]
    fn clearing_forgets_everything() {
        let mut c = filled();
        c.clear();
        assert_eq!(c.len(), 0);
    }
}
