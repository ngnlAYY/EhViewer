//! The single-process file store against a real filesystem.

use ehviewer_preferences::{
    preferences::{self, Preferences, Value},
    store::{Error, PreferencesFile},
};
use std::{
    fs, io,
    os::unix::fs::{PermissionsExt as _, symlink},
    path::{Path, PathBuf},
};

/// A directory of its own per test, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ehviewer-preferences-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch directory");
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn preferences(entries: &[(&str, Value)]) -> Preferences {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn scratch_of(path: &Path) -> PathBuf {
    let mut scratch = path.as_os_str().to_owned();
    scratch.push(".tmp");
    scratch.into()
}

#[test]
fn absent_file_reads_empty_and_an_equal_update_writes_nothing() {
    let dir = Scratch::new("absent");
    let path = dir.path("nested/settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    assert!(file.data().expect("absent reads empty").is_empty());
    assert!(!file.update(Preferences::default()).expect("no change"));
    assert!(!path.exists());
    assert!(!path.parent().expect("parent").exists());
    assert_eq!(format!("{file:?}"), "PreferencesFile([redacted])");
}

#[test]
fn update_creates_parents_and_writes_through_the_scratch_file() {
    let dir = Scratch::new("update");
    let path = dir.path("a/b/settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    let first = preferences(&[("b", Value::Integer(1)), ("a", Value::Boolean(true))]);
    assert!(file.update(first.clone()).expect("written"));
    assert_eq!(fs::read(&path).expect("file"), first.encode());
    assert!(!scratch_of(&path).exists());
    let reordered = preferences(&[("a", Value::Boolean(true)), ("b", Value::Integer(1))]);
    assert!(!file.update(reordered).expect("equal"));
    assert_eq!(fs::read(&path).expect("file"), first.encode());

    let mut reopened = PreferencesFile::new(&path);
    assert_eq!(reopened.data().expect("reads back"), &first);
    let mut second = first.clone();
    second.set("b".to_owned(), Value::Long(1));
    assert!(reopened.update(second.clone()).expect("type change writes"));
    assert_eq!(fs::read(&path).expect("file"), second.encode());
}

#[test]
fn shared_preferences_migration_adds_only_absent_keys() {
    let dir = Scratch::new("migrate");
    let path = dir.path("settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    assert!(
        file.update(preferences(&[("a", Value::Integer(1))]))
            .expect("seed")
    );
    let legacy = || {
        vec![
            ("c".to_owned(), Value::String("three".to_owned())),
            ("a".to_owned(), Value::Integer(9)),
            ("b".to_owned(), Value::FloatBits(0x3f80_0000)),
        ]
    };
    assert!(file.migrate_shared_preferences(legacy()).expect("migrated"));
    let expected = [
        ("a", Value::Integer(1)),
        ("c", Value::String("three".to_owned())),
        ("b", Value::FloatBits(0x3f80_0000)),
    ];
    assert_eq!(
        fs::read(&path).expect("file"),
        preferences(&expected).encode()
    );
    assert!(
        !file
            .migrate_shared_preferences(legacy())
            .expect("nothing new")
    );
}

#[test]
fn corrupt_content_is_reported_and_not_cached() {
    let dir = Scratch::new("corrupt");
    let path = dir.path("settings.preferences_pb");
    fs::write(&path, [0x0a, 0x00]).expect("value not set");
    let mut file = PreferencesFile::new(&path);
    let error = file.data().expect_err("corrupt");
    assert_eq!(error, Error::Corrupt(preferences::Error::ValueNotSet));
    assert_eq!(error.to_string(), "Value not set.");
    fs::write(&path, [0x80]).expect("truncated varint");
    assert_eq!(
        file.update(Preferences::default()),
        Err(Error::Corrupt(preferences::Error::Unparsable))
    );
    let valid = preferences(&[("x", Value::Bytes(vec![1]))]);
    fs::write(&path, valid.encode()).expect("repaired");
    assert_eq!(file.data().expect("reread"), &valid);
}

#[test]
fn unreadable_paths_follow_file_read_scope() {
    let dir = Scratch::new("unreadable");
    let directory = dir.path("directory");
    fs::create_dir(&directory).expect("directory");
    let error = PreferencesFile::new(&directory)
        .data()
        .expect_err("directory");
    assert!(matches!(error, Error::Io(_)));
    assert!(error.to_string().contains("I/O"));

    let dangling = dir.path("dangling");
    symlink(dir.path("missing"), &dangling).expect("symlink");
    assert!(
        PreferencesFile::new(&dangling)
            .data()
            .expect("reads empty")
            .is_empty()
    );

    let locked = dir.path("locked");
    fs::write(&locked, []).expect("file");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    // Root reads it anyway; everyone else gets the retried open's error.
    if fs::File::open(&locked).is_err() {
        assert_eq!(
            PreferencesFile::new(&locked)
                .data()
                .expect_err("permission"),
            Error::Io(io::ErrorKind::PermissionDenied)
        );
    }
}

#[test]
fn a_parent_that_is_a_file_fails_before_writing() {
    let dir = Scratch::new("parent");
    fs::write(dir.path("blocker"), []).expect("file");
    let path = dir.path("blocker/settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    assert!(file.data().expect("absent").is_empty());
    let next = preferences(&[("a", Value::Integer(1))]);
    assert!(matches!(file.update(next), Err(Error::Io(_))));
    assert!(file.data().expect("cache kept").is_empty());
}

#[test]
fn a_failed_scratch_write_drops_the_cache() {
    let dir = Scratch::new("scratch");
    let path = dir.path("settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    assert!(
        file.update(preferences(&[("a", Value::Integer(1))]))
            .expect("seed")
    );
    let outside = preferences(&[("a", Value::Integer(2))]);
    fs::write(&path, outside.encode()).expect("written elsewhere");
    fs::create_dir(scratch_of(&path)).expect("scratch blocked");
    let next = preferences(&[("a", Value::Integer(3))]);
    assert!(matches!(file.update(next), Err(Error::Io(_))));
    assert_eq!(file.data().expect("reread"), &outside);
}

#[test]
fn a_failed_rename_keeps_the_new_value_cached() {
    let dir = Scratch::new("rename");
    let path = dir.path("settings.preferences_pb");
    let mut file = PreferencesFile::new(&path);
    assert!(file.data().expect("absent").is_empty());
    fs::create_dir(&path).expect("directory in the way");
    fs::write(path.join("child"), []).expect("non-empty");
    let next = preferences(&[("a", Value::Integer(1))]);
    assert!(matches!(file.update(next.clone()), Err(Error::Io(_))));
    assert!(!scratch_of(&path).exists());
    assert_eq!(file.data().expect("cached"), &next);
}
