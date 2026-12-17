use std::io;
use std::sync::Mutex;

use super::{Location, Permissions, Status, Tree, choose_directory, choose_tree, status};
use crate::documents::memory::{MemoryStore, ROOT};
use crate::documents::{DocumentStore, FileStore, locked};

#[derive(Default)]
struct Grants {
    held: Mutex<Vec<String>>,
    refuse_take: bool,
    refuse_release: bool,
    refuse_held: bool,
}

impl Grants {
    fn with(held: &[&str]) -> Self {
        Self {
            held: Mutex::new(held.iter().map(|tree| (*tree).to_owned()).collect()),
            ..Self::default()
        }
    }

    fn list(&self) -> Vec<String> {
        locked(&self.held).clone()
    }
}

impl Permissions for Grants {
    fn take(&self, tree: &str) -> io::Result<()> {
        if self.refuse_take {
            return Err(io::Error::other("no persistable grant"));
        }
        let mut held = locked(&self.held);
        if !held.iter().any(|t| t == tree) {
            held.push(tree.to_owned());
        }
        Ok(())
    }

    fn release(&self, tree: &str) -> io::Result<()> {
        if self.refuse_release {
            return Err(io::Error::other("release refused"));
        }
        locked(&self.held).retain(|t| t != tree);
        Ok(())
    }

    fn held(&self) -> io::Result<Vec<String>> {
        if self.refuse_held {
            return Err(io::Error::other("grants unreadable"));
        }
        Ok(self.list())
    }

    fn root(&self, tree: &str) -> io::Result<String> {
        if tree == "not-a-tree" {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a tree"));
        }
        Ok(if tree == "file-tree" { "file" } else { ROOT }.to_owned())
    }
}

#[test]
fn a_chosen_tree_keeps_the_only_grant() {
    let grants = Grants::with(&["old", "older"]);
    let store = MemoryStore::default();
    let location = choose_tree(&grants, &store, "new").unwrap();
    assert_eq!(
        location,
        Location::Tree(Tree {
            uri: "new".to_owned(),
            root: ROOT.to_owned()
        })
    );
    assert_eq!(location.root(), ROOT);
    assert_eq!(grants.list(), ["new"]);
    assert_eq!(store.children(ROOT).unwrap(), [] as [_; 0]);
}

#[test]
fn choosing_the_held_tree_again_keeps_it() {
    let grants = Grants::with(&["same"]);
    choose_tree(&grants, &MemoryStore::default(), "same").unwrap();
    assert_eq!(grants.list(), ["same"]);
}

#[test]
fn a_refused_grant_changes_nothing() {
    let grants = Grants {
        refuse_take: true,
        ..Grants::with(&["old"])
    };
    assert!(choose_tree(&grants, &MemoryStore::default(), "new").is_err());
    assert_eq!(grants.list(), ["old"]);
}

#[test]
fn a_tree_that_is_not_a_directory_is_dropped() {
    let grants = Grants::with(&["old"]);
    let store = MemoryStore::default();
    store.create_file(ROOT, "file", "x").unwrap();
    let error = choose_tree(&grants, &store, "file-tree").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotADirectory);
    assert_eq!(grants.list(), ["old"]);
}

#[test]
fn a_root_that_refuses_files_is_dropped() {
    let grants = Grants::with(&["old"]);
    let store = MemoryStore::default();
    store
        .revoked
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(choose_tree(&grants, &store, "new").is_err());
    assert_eq!(grants.list(), ["old"]);
}

#[test]
fn a_held_tree_that_fails_the_check_stays_held() {
    let grants = Grants::with(&["same"]);
    assert!(choose_tree(&grants, &MemoryStore::default(), "not-a-tree").is_err());
    assert_eq!(grants.list(), ["same"]);
}

#[test]
fn a_failed_release_is_an_error() {
    let grants = Grants {
        refuse_release: true,
        ..Grants::with(&["old"])
    };
    assert!(choose_tree(&grants, &MemoryStore::default(), "new").is_err());
}

#[test]
fn a_directory_is_created_and_proved_writable() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("a").join("b");
    let location = choose_directory(&path).unwrap();
    assert_eq!(location, Location::Directory(path.clone()));
    assert_eq!(location.root(), path.to_string_lossy());
    assert!(path.is_dir());
    assert_eq!(FileStore.children(&location.root()).unwrap(), [] as [_; 0]);
}

#[test]
fn a_directory_below_a_file_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("f"), b"x").unwrap();
    assert!(choose_directory(&temp.path().join("f").join("d")).is_err());
}

#[test]
fn the_status_follows_the_grant_and_the_directory() {
    let grants = Grants::with(&["tree"]);
    let store = MemoryStore::default();
    let tree = Location::Tree(Tree {
        uri: "tree".to_owned(),
        root: ROOT.to_owned(),
    });
    assert_eq!(status(&grants, &store, &tree), Status::Usable);
    let gone = Location::Tree(Tree {
        uri: "tree".to_owned(),
        root: "gone".to_owned(),
    });
    assert_eq!(status(&grants, &store, &gone), Status::Missing);
    let lost = Grants::with(&[]);
    assert_eq!(status(&lost, &store, &tree), Status::PermissionLost);
    let unreadable = Grants {
        refuse_held: true,
        ..Grants::default()
    };
    assert_eq!(status(&unreadable, &store, &tree), Status::PermissionLost);
}

#[test]
fn the_status_of_a_path_is_its_directory() {
    let temp = tempfile::tempdir().unwrap();
    let grants = Grants::default();
    let store = MemoryStore::default();
    let here = Location::Directory(temp.path().to_owned());
    assert_eq!(status(&grants, &store, &here), Status::Usable);
    let missing = Location::Directory(temp.path().join("missing"));
    assert_eq!(status(&grants, &store, &missing), Status::Missing);
}
