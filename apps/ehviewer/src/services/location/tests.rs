use std::path::Path;

use ehviewer_preferences::preferences::{Preferences, Value};

use super::{FileLocations, Locations, Target};
use crate::services::Error;

fn preferences(entries: &[(&str, Value)]) -> Preferences {
    let mut preferences = Preferences::default();
    for (key, value) in entries {
        preferences.set((*key).to_owned(), value.clone());
    }
    preferences
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

#[test]
fn no_scheme_selects_the_default_directory() {
    let target = Target::from_preferences(&Preferences::default(), Path::new("/default")).unwrap();
    assert_eq!(target, Target::Directory("/default".into()));
}

#[test]
fn a_file_uri_names_a_directory() {
    let stored = preferences(&[
        ("image_scheme", text("file")),
        ("image_path", text("/storage/emulated/0/My%20Downloads")),
    ]);
    assert_eq!(
        Target::from_preferences(&stored, Path::new("/default")).unwrap(),
        Target::Directory("/storage/emulated/0/My Downloads".into())
    );
}

#[test]
fn a_content_uri_names_a_tree_with_every_part() {
    let stored = preferences(&[
        ("image_scheme", text("content")),
        (
            "image_authority",
            text("com.android.externalstorage.documents"),
        ),
        ("image_path", text("/tree/primary%3ADownload")),
        ("image_query", text("a=b")),
        ("image_fragment", text("top")),
    ]);
    assert_eq!(
        Target::from_preferences(&stored, Path::new("/default")).unwrap(),
        Target::Tree(
            "content://com.android.externalstorage.documents/tree/primary%3ADownload?a=b#top"
                .to_owned()
        )
    );
}

#[test]
fn other_schemes_and_malformed_parts_are_rejected() {
    let default = Path::new("/default");
    let ftp = preferences(&[("image_scheme", text("ftp"))]);
    assert!(matches!(
        Target::from_preferences(&ftp, default),
        Err(Error::Setting("image_scheme"))
    ));
    let remote = preferences(&[
        ("image_scheme", text("file")),
        ("image_authority", text("example.org")),
        ("image_path", text("/share")),
    ]);
    assert!(matches!(
        Target::from_preferences(&remote, default),
        Err(Error::Setting("image_path"))
    ));
    let number = preferences(&[("image_scheme", Value::Integer(1))]);
    assert!(matches!(
        Target::from_preferences(&number, default),
        Err(Error::Setting("image_scheme"))
    ));
}

#[test]
fn plain_directories_are_proved_writable_and_trees_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("a").join("b");
    assert_eq!(
        FileLocations.choose_directory(&path).unwrap(),
        Target::Directory(path.clone())
    );
    assert!(path.is_dir());
    assert!(path.read_dir().unwrap().next().is_none());
    assert_eq!(
        FileLocations
            .choose_tree("content://tree")
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::Unsupported
    );
    FileLocations.release_trees().unwrap();
    std::fs::write(root.path().join("file"), "x").unwrap();
    assert!(
        FileLocations
            .choose_directory(&root.path().join("file"))
            .is_err()
    );
}
