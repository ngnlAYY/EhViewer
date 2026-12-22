//! The shared preferences handle against a real filesystem.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_preferences::store::{Error, PreferencesFile};

/// A directory of its own per test, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ehviewer-preferences-shared-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch directory");
        Self(dir)
    }

    fn path(&self) -> PathBuf {
        self.0.join("settings.preferences_pb")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn integer(shared: &SharedPreferences, key: &str) -> Option<i32> {
    match shared
        .with(|preferences| preferences.get(key).cloned())
        .unwrap()
    {
        Some(Value::Integer(value)) => Some(value),
        _ => None,
    }
}

#[test]
fn a_value_one_clone_writes_is_read_by_the_others_at_once() {
    let scratch = Scratch::new("clones");
    let first = SharedPreferences::new(scratch.path());
    let second = first.clone();
    assert_eq!(integer(&second, "count"), None);

    assert!(
        first
            .change(|preferences| preferences.set("count".to_owned(), Value::Integer(7)))
            .unwrap()
    );

    assert_eq!(integer(&second, "count"), Some(7));
}

#[test]
fn an_edit_that_changes_nothing_writes_nothing() {
    let scratch = Scratch::new("unchanged");
    let shared = SharedPreferences::new(scratch.path());

    assert!(!shared.change(|_| {}).unwrap());
    assert!(!scratch.path().exists());
}

#[test]
fn a_file_converts_into_a_shared_handle_that_hides_its_content() {
    let scratch = Scratch::new("convert");
    let shared: SharedPreferences = PreferencesFile::new(scratch.path()).into();

    shared
        .change(|preferences| preferences.set("flag".to_owned(), Value::Boolean(true)))
        .unwrap();

    assert_eq!(
        shared.with(Clone::clone).unwrap().get("flag"),
        Some(&Value::Boolean(true))
    );
    assert_eq!(format!("{shared:?}"), "SharedPreferences([redacted])");
}

#[test]
fn an_undecodable_file_is_an_error_for_every_clone() {
    let scratch = Scratch::new("corrupt");
    fs::write(scratch.path(), [0xff, 0xff, 0xff]).unwrap();
    let shared = SharedPreferences::new(scratch.path());

    assert!(matches!(
        shared.clone().change(|_| {}),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(shared.with(|_| ()), Err(Error::Corrupt(_))));
}

#[test]
fn with_borrows_current_preferences_across_clones_without_cloning() {
    let scratch = Scratch::new("with");
    let first = SharedPreferences::new(scratch.path());
    let second = first.clone();
    assert_eq!(
        second.with(|prefs| prefs.get("theme").cloned()).unwrap(),
        None
    );
    first
        .change(|prefs| prefs.set("theme".to_owned(), Value::String("dark".to_owned())))
        .unwrap();
    let seen = second
        .with(|prefs| match prefs.get("theme") {
            Some(Value::String(value)) => Some(value.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(seen.as_deref(), Some("dark"));
}

#[test]
fn every_write_moves_the_revision_and_notifies() {
    static NOTIFIED: AtomicUsize = AtomicUsize::new(0);
    let scratch = Scratch::new("revision");
    let shared = SharedPreferences::new(scratch.path());
    shared.on_change(|| {
        NOTIFIED.fetch_add(1, Ordering::SeqCst);
    });
    let other = shared.clone();

    other
        .change(|preferences| preferences.set("count".to_owned(), Value::Integer(1)))
        .unwrap();
    other.change(|_| {}).unwrap();

    assert_eq!(shared.revision(), 1);
    assert_eq!(NOTIFIED.load(Ordering::SeqCst), 1);
}

/// What the file at `path` holds under `key`.
fn stored(path: PathBuf, key: &str) -> Option<Value> {
    PreferencesFile::new(path).read().unwrap().get(key).cloned()
}

fn put(shared: &SharedPreferences, key: &str, value: i32) -> bool {
    shared
        .change(|preferences| preferences.set(key.to_owned(), Value::Integer(value)))
        .unwrap()
}

#[test]
fn a_deferred_change_is_read_at_once_and_on_disk_after_a_flush() {
    let scratch = Scratch::new("deferred");
    let first = SharedPreferences::deferred(scratch.path());
    let second = first.clone();
    for value in 1..=50 {
        assert!(put(&first, "count", value));
    }
    assert!(!put(&first, "count", 50));
    assert_eq!(integer(&second, "count"), Some(50));

    second.flush().unwrap();

    assert_eq!(stored(scratch.path(), "count"), Some(Value::Integer(50)));
}

#[test]
fn a_commit_and_the_last_drop_leave_the_file_written() {
    let scratch = Scratch::new("commit");
    let shared = SharedPreferences::deferred(scratch.path());
    assert!(
        shared
            .commit(|preferences| preferences.set("a".to_owned(), Value::Integer(1)))
            .unwrap()
    );
    assert_eq!(stored(scratch.path(), "a"), Some(Value::Integer(1)));

    put(&shared, "b", 2);
    drop(shared);

    assert_eq!(stored(scratch.path(), "b"), Some(Value::Integer(2)));
}

#[test]
fn a_deferred_handle_reads_its_file_once() {
    let scratch = Scratch::new("once");
    let shared = SharedPreferences::deferred(scratch.path());
    assert_eq!(integer(&shared, "count"), None);

    fs::write(scratch.path(), [0xff, 0xff, 0xff]).unwrap();

    assert_eq!(integer(&shared, "count"), None);
    put(&shared, "count", 3);
    shared.flush().unwrap();
    assert_eq!(stored(scratch.path(), "count"), Some(Value::Integer(3)));
}

#[test]
fn a_failed_deferred_write_keeps_the_value_for_the_next_flush() {
    let scratch = Scratch::new("failed");
    let shared = SharedPreferences::deferred(scratch.path());
    assert_eq!(integer(&shared, "count"), None);
    fs::create_dir(scratch.path()).unwrap();
    fs::write(scratch.path().join("child"), []).unwrap();

    put(&shared, "count", 4);

    assert!(matches!(shared.flush(), Err(Error::Io(_))));
    assert_eq!(integer(&shared, "count"), Some(4));
    fs::remove_dir_all(scratch.path()).unwrap();
    shared.flush().unwrap();
    assert_eq!(stored(scratch.path(), "count"), Some(Value::Integer(4)));
}

#[test]
fn an_undecodable_file_fails_a_deferred_handle_until_it_can_be_read() {
    let scratch = Scratch::new("deferred-corrupt");
    fs::write(scratch.path(), [0xff, 0xff, 0xff]).unwrap();
    let shared = SharedPreferences::deferred(scratch.path());
    assert!(matches!(shared.with(|_| ()), Err(Error::Corrupt(_))));
    assert!(matches!(shared.change(|_| {}), Err(Error::Corrupt(_))));

    fs::remove_file(scratch.path()).unwrap();

    assert_eq!(integer(&shared, "count"), None);
}
