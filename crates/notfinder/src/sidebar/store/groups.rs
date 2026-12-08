//! Sidebar groups (spec 13 "Groups"): named, ordered collections of files
//! and folders, persisted as `groups.json`. Pure: no disk access here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub members: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Groups {
    pub groups: Vec<Group>,
}

impl Groups {
    pub fn get(&self, name: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.name == name)
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.name == name)
    }

    /// Whether a group with this name exists (ignoring case and the
    /// surrounding blanks, which the dialog trims).
    pub fn has_name(&self, name: &str) -> bool {
        let name = name.trim();
        self.groups
            .iter()
            .any(|g| g.name.to_lowercase() == name.to_lowercase())
    }

    /// Create a group at the end. Blank names and names that already exist
    /// are ignored (returns `false`).
    pub fn create(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.has_name(name) {
            return false;
        }
        self.groups.push(Group {
            name: name.to_string(),
            members: Vec::new(),
        });
        true
    }

    /// Delete a group (its files are untouched).
    pub fn delete(&mut self, name: &str) -> bool {
        let before = self.groups.len();
        self.groups.retain(|g| g.name != name);
        self.groups.len() != before
    }

    pub fn contains(&self, group: &str, path: &Path) -> bool {
        self.get(group)
            .is_some_and(|g| g.members.iter().any(|m| m == path))
    }

    /// Add a member at the end; adding an existing member does nothing.
    pub fn add_member(&mut self, group: &str, path: PathBuf) -> bool {
        match self.get_mut(group) {
            Some(g) if !g.members.contains(&path) => {
                g.members.push(path);
                true
            }
            _ => false,
        }
    }

    pub fn remove_member(&mut self, group: &str, path: &Path) -> bool {
        match self.get_mut(group) {
            Some(g) => {
                let before = g.members.len();
                g.members.retain(|m| m != path);
                g.members.len() != before
            }
            None => false,
        }
    }

    /// Every member of every group (for the folder/file check).
    pub fn all_members(&self) -> impl Iterator<Item = &PathBuf> {
        self.groups.iter().flat_map(|g| g.members.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_ignores_blank_and_existing_names() {
        let mut g = Groups::default();
        assert!(g.create(" Work "));
        assert!(!g.create("work"));
        assert!(!g.create("   "));
        assert!(g.create("Photos"));
        let names: Vec<_> = g.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Work", "Photos"]);
        assert!(g.delete("Work"));
        assert!(!g.delete("Work"));
        assert_eq!(g.groups.len(), 1);
    }

    #[test]
    fn members() {
        let mut g = Groups::default();
        g.create("Work");
        assert!(g.add_member("Work", "/a".into()));
        assert!(!g.add_member("Work", "/a".into()));
        assert!(g.add_member("Work", "/b".into()));
        assert!(!g.add_member("Nope", "/a".into()));
        assert!(g.contains("Work", Path::new("/a")));
        assert!(g.remove_member("Work", Path::new("/a")));
        assert!(!g.contains("Work", Path::new("/a")));
        assert_eq!(g.all_members().count(), 1);
    }

    #[test]
    fn json_tolerates_unknown_fields() {
        let g: Groups = serde_json::from_str(
            r#"{"groups":[{"name":"W","members":["/a"],"color":"red"}],"v":2}"#,
        )
        .unwrap();
        assert!(g.contains("W", Path::new("/a")));
    }
}
