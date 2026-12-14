//! Room `SearchDao` parity over synthetic current `SearchDatabase` copies.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    inspection::{self, ReadOnlyCopy},
    query::Error,
    suggestions::{self, Suggestion},
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn copy_with(database: Database, version: u32, rows: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-suggestions-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("copy.db");
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(rows).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn current(rows: &str) -> ReadOnlyCopy {
    inspection::open(&copy_with(Database::Search, 2, rows), Database::Search).unwrap()
}

fn texts(list: &[Suggestion]) -> Vec<&str> {
    list.iter()
        .map(|suggestion| suggestion.query.as_str())
        .collect()
}

const SAMPLE: &str = "INSERT INTO suggestions (date, query) VALUES
    (10, 'apple'), (40, 'Äpfel'), (30, 'äpfel kuchen'), (20, 'banana'),
    (50, 'ΣΟΦΙΑ'), (5, '50%_off'), (1, 'straße');";

#[test]
fn recent_lists_distinct_queries_newest_first() {
    let copy = current(SAMPLE);
    assert_eq!(
        texts(&suggestions::recent(&copy, 3).unwrap()),
        ["ΣΟΦΙΑ", "Äpfel", "äpfel kuchen"]
    );
    assert_eq!(suggestions::recent(&copy, -1).unwrap().len(), 7);
    assert!(suggestions::recent(&copy, 0).unwrap().is_empty());
    let duplicates =
        current("INSERT INTO suggestions (date, query) VALUES (1, 'x'), (2, 'x'), (3, 'y');");
    let mut distinct = texts(&suggestions::recent(&duplicates, 10).unwrap())
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    distinct.sort();
    assert_eq!(distinct, ["x", "y"]);
    assert!(suggestions::recent(&current(""), 10).unwrap().is_empty());
}

#[test]
fn blank_prefixes_list_recent_queries_like_kotlin_is_blank() {
    let copy = current(SAMPLE);
    for blank in ["", " ", "\u{3000}\t", "\u{1f}"] {
        assert_eq!(
            texts(&suggestions::suggestions(&copy, blank, 2).unwrap()),
            ["ΣΟΦΙΑ", "Äpfel"]
        );
    }
    // NEL is not Kotlin whitespace: it stays a prefix and matches nothing.
    assert!(
        suggestions::suggestions(&copy, "\u{85}", 2)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        texts(&suggestions::suggestions(&copy, "ban", 2).unwrap()),
        ["banana"]
    );
}

#[test]
fn matching_uses_android_icu_like() {
    let copy = current(SAMPLE);
    // Unicode simple case folding, not SQLite's ASCII-only LIKE.
    assert_eq!(
        texts(&suggestions::matching(&copy, "ä", 10).unwrap()),
        ["Äpfel", "äpfel kuchen"]
    );
    assert_eq!(
        texts(&suggestions::matching(&copy, "σοφ", 10).unwrap()),
        ["ΣΟΦΙΑ"]
    );
    assert_eq!(
        texts(&suggestions::matching(&copy, "APP", 10).unwrap()),
        ["apple"]
    );
    assert!(
        suggestions::matching(&copy, "STRASSE", 10)
            .unwrap()
            .is_empty()
    );
    // The prefix is not escaped: '%' and '_' stay wildcards like the original.
    assert_eq!(
        texts(&suggestions::matching(&copy, "_ANANA", 10).unwrap()),
        ["banana"]
    );
    assert_eq!(suggestions::matching(&copy, "%", -1).unwrap().len(), 7);
    assert_eq!(
        texts(&suggestions::matching(&copy, "50%", 10).unwrap()),
        ["50%_off"]
    );
    assert_eq!(
        texts(&suggestions::matching(&copy, "", 2).unwrap()),
        ["ΣΟΦΙΑ", "Äpfel"]
    );
    assert!(suggestions::matching(&copy, "ä", 0).unwrap().is_empty());
}

#[test]
fn queries_run_only_on_the_current_search_schema() {
    let previous = inspection::open(&copy_with(Database::Search, 1, ""), Database::Search).unwrap();
    assert_eq!(
        suggestions::recent(&previous, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        suggestions::matching(&previous, "a", 1),
        Err(Error::UnsupportedSchema)
    );
    let eh = inspection::open(&copy_with(Database::Eh, 25, ""), Database::Eh).unwrap();
    assert_eq!(suggestions::recent(&eh, 1), Err(Error::UnsupportedSchema));
}

#[test]
fn storage_classes_room_never_writes_fail_closed() {
    let blob = current("INSERT INTO suggestions (date, query) VALUES (1, X'61');");
    assert_eq!(suggestions::recent(&blob, 10), Err(Error::Corrupt));
    // ICU LIKE reads the BLOB as text, so the row is selected and then rejected.
    assert_eq!(suggestions::matching(&blob, "A", 10), Err(Error::Corrupt));
    assert!(suggestions::matching(&blob, "b", 10).unwrap().is_empty());
    let invalid = current("INSERT INTO suggestions (date, query) VALUES (1, CAST(X'ff' AS TEXT));");
    assert_eq!(suggestions::recent(&invalid, 10), Err(Error::Corrupt));
}

#[test]
fn suggestions_are_redacted() {
    let copy = current("INSERT INTO suggestions (date, query) VALUES (1, 'private-marker');");
    let debug = format!("{:?}", suggestions::recent(&copy, 10).unwrap());
    assert_eq!(debug, "[Suggestion([redacted])]");
}
