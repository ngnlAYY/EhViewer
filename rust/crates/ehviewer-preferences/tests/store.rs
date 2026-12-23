//! The single-process file store against a real filesystem.

use ehviewer_preferences::{
    preferences::{self, Preferences, Value},
    shared::SharedPreferences,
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

/// Writes `next` through a handle's commit, which first reads the file.
fn commit(shared: &SharedPreferences, key: &str, value: i32) -> Result<bool, Error> {
    shared.commit(|preferences| preferences.set(key.to_owned(), Value::Integer(value)))
}

/// What initialization makes of `imported` on top of the file.
fn initialize(file: &PreferencesFile, imported: Vec<(String, Value)>) -> Result<bool, Error> {
    let current = file.read()?;
    file.initialize(&current, imported)
}

#[test]
fn absent_file_reads_empty_and_an_unchanged_commit_writes_nothing() {
    let dir = Scratch::new("absent");
    let path = dir.path("nested/settings.preferences_pb");
    let file = PreferencesFile::new(&path);
    assert!(file.read().expect("absent reads empty").is_empty());
    assert!(!initialize(&file, Vec::new()).expect("no change"));
    let shared = SharedPreferences::deferred(&path);
    assert!(!shared.commit(|_| {}).expect("no change"));
    assert!(!path.exists());
    assert!(!path.parent().expect("parent").exists());
    assert_eq!(format!("{file:?}"), "PreferencesFile([redacted])");
}

#[test]
fn a_write_creates_parents_and_goes_through_the_scratch_file() {
    let dir = Scratch::new("update");
    let path = dir.path("a/b/settings.preferences_pb");
    let first = preferences(&[("b", Value::Integer(1)), ("a", Value::Boolean(true))]);
    let shared = SharedPreferences::deferred(&path);
    assert!(
        shared
            .commit(|content| *content = first.clone())
            .expect("written")
    );
    assert_eq!(fs::read(&path).expect("file"), first.encode());
    assert!(!scratch_of(&path).exists());
    let reordered = preferences(&[("a", Value::Boolean(true)), ("b", Value::Integer(1))]);
    assert!(
        !shared
            .commit(|content| *content = reordered.clone())
            .expect("equal")
    );
    assert_eq!(fs::read(&path).expect("file"), first.encode());

    assert_eq!(
        PreferencesFile::new(&path).read().expect("reads back"),
        first
    );
    let mut second = first.clone();
    second.set("b".to_owned(), Value::Long(1));
    assert!(
        SharedPreferences::deferred(&path)
            .commit(|content| *content = second.clone())
            .expect("type change writes")
    );
    assert_eq!(fs::read(&path).expect("file"), second.encode());
}

#[test]
fn importing_adds_only_absent_keys() {
    let dir = Scratch::new("import");
    let path = dir.path("settings.preferences_pb");
    let file = PreferencesFile::new(&path);
    assert!(commit(&SharedPreferences::deferred(&path), "a", 1).expect("seed"));
    let imported = || {
        vec![
            ("c".to_owned(), Value::String("three".to_owned())),
            ("a".to_owned(), Value::Integer(9)),
            ("b".to_owned(), Value::FloatBits(0x3f80_0000)),
        ]
    };
    assert!(initialize(&file, imported()).expect("merged"));
    let expected = preferences(&[
        ("a", Value::Integer(1)),
        ("c", Value::String("three".to_owned())),
        ("b", Value::FloatBits(0x3f80_0000)),
    ]);
    assert_eq!(fs::read(&path).expect("file"), expected.encode());
    assert!(!initialize(&file, imported()).expect("nothing new"));
    assert!(!initialize(&file, Vec::new()).expect("nothing to merge"));
    assert_eq!(fs::read(&path).expect("file"), expected.encode());
}

#[test]
fn corrupt_content_is_reported_until_the_file_is_repaired() {
    let dir = Scratch::new("corrupt");
    let path = dir.path("settings.preferences_pb");
    fs::write(&path, [0x0a, 0x00]).expect("value not set");
    let file = PreferencesFile::new(&path);
    let error = file.read().expect_err("corrupt");
    assert_eq!(error, Error::Corrupt(preferences::Error::ValueNotSet));
    assert_eq!(error.to_string(), "Value not set.");
    fs::write(&path, [0x80]).expect("truncated varint");
    assert_eq!(
        file.read(),
        Err(Error::Corrupt(preferences::Error::Unparsable))
    );
    let valid = preferences(&[("x", Value::Bytes(vec![1]))]);
    fs::write(&path, valid.encode()).expect("repaired");
    assert_eq!(file.read().expect("reread"), valid);
}

#[test]
fn unreadable_paths_follow_file_read_scope() {
    let dir = Scratch::new("unreadable");
    let directory = dir.path("directory");
    fs::create_dir(&directory).expect("directory");
    let error = PreferencesFile::new(&directory)
        .read()
        .expect_err("directory");
    assert!(matches!(error, Error::Io(_)));
    assert!(error.to_string().contains("I/O"));

    let dangling = dir.path("dangling");
    symlink(dir.path("missing"), &dangling).expect("symlink");
    assert!(
        PreferencesFile::new(&dangling)
            .read()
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
                .read()
                .expect_err("permission"),
            Error::Io(io::ErrorKind::PermissionDenied)
        );
    }
}

/// A handle that has read the file at `path` before an obstacle appears.
fn loaded(path: &Path) -> SharedPreferences {
    let shared = SharedPreferences::deferred(path);
    shared.with(|_| ()).expect("loaded");
    shared
}

#[test]
fn a_parent_that_is_a_file_fails_before_writing() {
    let dir = Scratch::new("parent");
    fs::write(dir.path("blocker"), []).expect("file");
    let path = dir.path("blocker/settings.preferences_pb");
    let shared = loaded(&path);
    assert!(matches!(commit(&shared, "a", 1), Err(Error::Io(_))));
    assert!(!scratch_of(&path).exists());
}

#[test]
fn a_failed_scratch_write_leaves_the_file_as_it_was() {
    let dir = Scratch::new("scratch");
    let path = dir.path("settings.preferences_pb");
    let shared = SharedPreferences::deferred(&path);
    assert!(commit(&shared, "a", 1).expect("seed"));
    let seeded = fs::read(&path).expect("file");
    fs::create_dir(scratch_of(&path)).expect("scratch blocked");
    assert!(matches!(commit(&shared, "a", 3), Err(Error::Io(_))));
    assert_eq!(fs::read(&path).expect("file"), seeded);
}

#[test]
fn a_failed_rename_removes_the_scratch_file() {
    let dir = Scratch::new("rename");
    let path = dir.path("settings.preferences_pb");
    let shared = loaded(&path);
    fs::create_dir(&path).expect("directory in the way");
    fs::write(path.join("child"), []).expect("non-empty");
    assert!(matches!(commit(&shared, "a", 1), Err(Error::Io(_))));
    assert!(!scratch_of(&path).exists());
}

#[test]
fn a_failed_initialization_write_is_reported() {
    let dir = Scratch::new("import-rename");
    let path = dir.path("settings.preferences_pb");
    let file = PreferencesFile::new(&path);
    fs::create_dir(&path).expect("directory in the way");
    fs::write(path.join("child"), []).expect("non-empty");
    let imported = vec![("a".to_owned(), Value::Integer(1))];
    assert!(matches!(
        file.initialize(&Preferences::default(), imported),
        Err(Error::Io(_))
    ));
    assert!(!scratch_of(&path).exists());
}
