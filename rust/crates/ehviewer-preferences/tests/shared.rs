//! The shared preferences handle against a real filesystem.

use std::fs;
use std::path::PathBuf;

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
    match shared.read().unwrap().get(key) {
        Some(Value::Integer(value)) => Some(*value),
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
        shared.read().unwrap().get("flag"),
        Some(&Value::Boolean(true))
    );
    assert_eq!(format!("{shared:?}"), "SharedPreferences([redacted])");
}

#[test]
fn an_undecodable_file_is_an_error_for_every_clone() {
    let scratch = Scratch::new("corrupt");
    fs::write(scratch.path(), [0xff, 0xff, 0xff]).unwrap();
    let shared = SharedPreferences::new(scratch.path());

    assert!(matches!(shared.read(), Err(Error::Corrupt(_))));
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
