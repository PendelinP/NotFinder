use super::*;

fn files(paths: &[&str]) -> Vec<StackItem> {
    paths
        .iter()
        .map(|path| StackItem {
            path: path.into(),
            folder: false,
        })
        .collect()
}

fn shown(stack: &DropStack) -> Vec<Vec<String>> {
    stack
        .groups()
        .iter()
        .map(|g| g.paths().map(|p| p.display().to_string()).collect())
        .collect()
}

#[test]
fn every_selection_is_a_group() {
    let mut stack = DropStack::default();
    stack.add(files(&["/d/b10.pdf", "/d/b2.pdf"]));
    stack.add(files(&["/e/a.jpg"]));
    // In the order of their names, whatever order they were added in.
    assert_eq!(
        shown(&stack),
        [vec!["/d/b2.pdf", "/d/b10.pdf"], vec!["/e/a.jpg"]]
    );
    assert_eq!(stack.count(), 3);
    assert_eq!(stack.groups()[0].folder(), Some(Path::new("/d")));
    let ids: Vec<u64> = stack.groups().iter().map(|g| g.id).collect();
    assert_eq!(ids, [0, 1]);
}

#[test]
fn a_file_is_on_the_stack_once() {
    let mut stack = DropStack::default();
    let first = stack.add(files(&["/d/a", "/d/b"]));
    assert_eq!((first.added, first.already), (2, 0));
    let before = stack.clone();
    let again = stack.add(files(&["/d/b", "/d/a"]));
    assert_eq!((again.added, again.already), (0, 2));
    assert_eq!(stack, before);
    // An overlapping selection only adds what is new.
    let more = stack.add(files(&["/d/b", "/d/c", "/d/c"]));
    assert_eq!((more.added, more.already), (1, 2));
    assert_eq!(shown(&stack), [vec!["/d/a", "/d/b"], vec!["/d/c"]]);
}

#[test]
fn removes_groups_files_and_everything() {
    let mut stack = DropStack::default();
    stack.add(files(&["/d/a", "/d/b"]));
    stack.add(files(&["/e/a"]));
    stack.add(files(&["/f/a"]));
    assert!(stack.remove_group(1));
    assert!(!stack.remove_group(1));
    stack.take([&PathBuf::from("/d/a")]);
    assert_eq!(shown(&stack), [["/d/b"], ["/f/a"]]);
    // The last file of a group takes the group with it.
    stack.take([&PathBuf::from("/d/b")]);
    assert_eq!(shown(&stack), [["/f/a"]]);
    assert!(stack.clear());
    assert!(!stack.clear());
    assert!(stack.is_empty());
}

#[test]
fn which_files() {
    let mut stack = DropStack::default();
    stack.add(files(&["/d/a", "/d/b"]));
    stack.add(files(&["/e/a"]));
    assert_eq!(stack.paths(&Which::All).len(), 3);
    assert_eq!(stack.paths(&Which::Group(1)), [PathBuf::from("/e/a")]);
    assert!(stack.paths(&Which::Group(7)).is_empty());
    let one = Which::Item("/d/b".into());
    assert_eq!(stack.paths(&one), [PathBuf::from("/d/b")]);
    assert!(stack.paths(&Which::Item("/d/gone".into())).is_empty());
}

#[test]
fn what_was_taken_goes_back_to_its_place() {
    let mut stack = DropStack::default();
    stack.add(files(&["/d/a", "/d/b", "/d/c"]));
    stack.add(files(&["/e/a"]));
    stack.add(files(&["/f/a"]));
    let before = stack.clone();
    let paths = ["/d/a", "/d/c", "/e/a"].map(PathBuf::from);
    let taken = stack.take(&paths);
    assert_eq!(shown(&stack), [["/d/b"], ["/f/a"]]);
    assert!(stack.put_back(&taken));
    assert_eq!(stack, before);
    // Again: they are all there.
    assert!(!stack.put_back(&taken));
    assert_eq!(stack, before);
}

#[test]
fn an_old_group_never_mixes_with_a_new_one() {
    let mut stack = DropStack::default();
    stack.add(files(&["/d/a"]));
    let taken = stack.take(&["/d/a".into()]);
    stack.add(files(&["/e/a"]));
    stack.put_back(&taken);
    assert_eq!(shown(&stack), [["/d/a"], ["/e/a"]]);
    // Added again meanwhile: it stays in its new group.
    let mut stack = DropStack::default();
    stack.add(files(&["/d/a", "/d/b"]));
    let taken = stack.take(&["/d/a".into(), "/d/b".into()]);
    stack.add(files(&["/d/a"]));
    stack.put_back(&taken);
    assert_eq!(shown(&stack), [["/d/b"], ["/d/a"]]);
}

#[test]
fn tidies_what_a_file_held() {
    let mut stack = DropStack {
        groups: vec![
            Group {
                id: 5,
                items: files(&["/d/b", "/d/a", "relative", "/"]),
            },
            Group {
                id: 5,
                items: files(&["/d/a", "/e/a"]),
            },
            Group::default(),
        ],
        next_id: 0,
    };
    stack.tidy();
    assert_eq!(shown(&stack), [vec!["/d/a", "/d/b"], vec!["/e/a"]]);
    stack.add(files(&["/f/a"]));
    let ids: Vec<u64> = stack.groups().iter().map(|g| g.id).collect();
    assert_eq!(ids, [0, 1, 2]);
}

#[test]
fn undo_and_redo_look_where_the_files_are() {
    let dir = tempfile::tempdir().unwrap();
    let (here, gone) = (dir.path().join("here"), dir.path().join("gone"));
    std::fs::write(&here, "").unwrap();
    let mut stack = DropStack::default();
    stack.add(files(&[here.to_str().unwrap(), gone.to_str().unwrap()]));
    let taken = stack.take(&[here.clone(), gone.clone()]);
    let paths = |groups: Vec<Group>| -> Vec<PathBuf> {
        groups.iter().flat_map(Group::paths).cloned().collect()
    };
    assert_eq!(paths(undone(&taken)), std::slice::from_ref(&here));
    assert_eq!(paths(redone(&taken, false)), std::slice::from_ref(&gone));
    assert_eq!(paths(redone(&taken, true)).len(), 2);
}

#[test]
fn what_can_go_on_the_stack() {
    let dir = tempfile::tempdir().unwrap();
    let (file, folder) = (dir.path().join("a.txt"), dir.path().join("folder"));
    let app = dir.path().join("Tool.app");
    std::fs::write(&file, "").unwrap();
    std::fs::create_dir(&folder).unwrap();
    std::fs::create_dir(&app).unwrap();
    assert!(!StackItem::at(&file).unwrap().folder);
    assert!(StackItem::at(&folder).unwrap().folder);
    // An app is a file to the user.
    assert!(!StackItem::at(&app).unwrap().folder);
    assert_eq!(StackItem::at(&dir.path().join("gone")), None);
    assert_eq!(StackItem::at(Path::new("/")), None);
    // A drive.
    assert_eq!(StackItem::at(Path::new("/dev")), None);
}

#[test]
fn groups_take_turns_from_the_top() {
    let mut stack = DropStack::default();
    assert_eq!(stack.next_group(|_| true), None);
    for path in ["/d/a", "/e/a", "/f/a"] {
        stack.add(files(&[path]));
    }
    assert_eq!(stack.next_group(|_| true), Some(0));
    // Delivered: the next one from the top.
    stack.remove_group(0);
    assert_eq!(stack.next_group(|_| true), Some(1));
    // One whose files are gone, or on their way, doesn't hold up the rest.
    let not_in_e = |path: &Path| !path.starts_with("/e");
    assert_eq!(stack.next_group(not_in_e), Some(2));
    assert_eq!(stack.next_group(|_| false), Some(1));
}
