use std::io::ErrorKind;

use super::{HostLocation, Location};

#[test]
fn a_directory_is_looked_up_made_and_removed_by_name() {
    let temp = tempfile::tempdir().unwrap();
    let location = HostLocation::new(temp.path());
    assert!(location.directory("a", false).unwrap().is_none());
    let directory = location.directory("a", true).unwrap().unwrap();
    directory.write_file("f", b"1").unwrap();
    assert!(location.directory("a", false).unwrap().is_some());
    location.remove("a").unwrap();
    assert!(!temp.path().join("a").exists());
    location.remove("a").unwrap();
}

#[test]
fn directories_lists_only_subdirectories_sorted_and_missing_root_is_empty() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let location = HostLocation::new(&root);
    assert_eq!(location.directories().unwrap(), [] as [String; 0]);
    std::fs::create_dir_all(root.join("b")).unwrap();
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(root.join("file"), b"x").unwrap();
    assert_eq!(location.directories().unwrap(), ["a", "b"]);
}

#[test]
fn a_name_with_several_components_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let location = HostLocation::new(temp.path());
    for name in ["a/b", "..", "", "/"] {
        let error = location.directory(name, true).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::InvalidInput, "{name}");
        assert!(location.remove(name).is_err());
    }
}

#[test]
fn a_directory_that_cannot_be_removed_is_an_error() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("file"), b"x").unwrap();
    let location = HostLocation::new(temp.path());
    assert!(location.remove("file").is_err());
}

#[test]
fn the_root_holds_files_beside_the_download_directories() {
    let temp = tempfile::tempdir().unwrap();
    let location = HostLocation::new(temp.path());
    let root = location.root().unwrap().unwrap();
    root.write_file(".nomedia", b"").unwrap();
    assert!(temp.path().join(".nomedia").is_file());
}

#[test]
fn a_root_that_is_not_a_directory_is_none() {
    let temp = tempfile::tempdir().unwrap();
    assert!(
        HostLocation::new(temp.path().join("missing"))
            .root()
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_link_to_a_directory_is_listed_like_a_directory() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(temp.path().join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(temp.path().join("elsewhere"), root.join("linked")).unwrap();
    assert_eq!(HostLocation::new(&root).directories().unwrap(), ["linked"]);
}
