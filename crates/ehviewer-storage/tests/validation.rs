//! Room's `checkIdentity` adoption of current copies without `room_master_table`.

use ehviewer_database::schema::{Database, schemas};
use ehviewer_storage::{
    inspection,
    validation::Mismatch,
    writer::{self, JournalMode, OpenError, Platform},
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

/// A device with 4 KiB `/data` blocks and an `en_US` default locale.
fn platform(journal: JournalMode) -> Platform {
    Platform {
        journal,
        page_size: 4096,
        locale: "en_US".to_owned(),
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A copy of `database` at `version` without its identity and FTS sync
/// triggers, then `extra`.
fn copy(database: Database, version: u32, extra: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-validation-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("copy.db");
    let connection = Connection::open(&path).unwrap();
    let schema = schemas(database)
        .iter()
        .find(|schema| schema.version == version)
        .unwrap();
    for statement in schema.ddl {
        if !statement.contains("room_master_table") && !statement.contains("room_fts_content_sync")
        {
            connection.execute_batch(statement).unwrap();
        }
    }
    connection.execute_batch(extra).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn names(path: &Path, kind: &str) -> Vec<String> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = ?1 ORDER BY name")
        .unwrap();
    statement
        .query_map([kind], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn identity(path: &Path) -> Option<String> {
    let connection = Connection::open(path).unwrap();
    connection
        .query_row(
            "SELECT identity_hash FROM room_master_table WHERE id = 42",
            [],
            |row| row.get(0),
        )
        .ok()
}

#[test]
fn current_copies_without_identity_are_validated_then_adopted() {
    for database in [Database::Eh, Database::Search] {
        let current = schemas(database).last().unwrap();
        let path = copy(database, current.version, "");
        assert_eq!(identity(&path), None);
        let writer =
            writer::open(&path, database, &platform(JournalMode::WriteAheadLogging)).unwrap();
        assert!(std::ptr::eq(writer.schema(), current));
        drop(writer);
        assert_eq!(identity(&path).as_deref(), Some(current.identity_hash));
        let triggers = names(&path, "trigger");
        assert_eq!(triggers.len(), if database == Database::Eh { 4 } else { 0 });
        assert!(
            triggers
                .iter()
                .all(|name| name.starts_with("room_fts_content_sync_GALLERIES_FTS_"))
        );
        assert!(std::ptr::eq(
            inspection::inspect(&path, database).unwrap(),
            current
        ));
    }
}

#[test]
fn invalid_schemas_are_refused_without_writing() {
    let path = copy(
        Database::Eh,
        25,
        "ALTER TABLE HISTORY ADD COLUMN EXTRA TEXT",
    );
    let error = writer::open(&path, Database::Eh, &platform(JournalMode::Truncate)).unwrap_err();
    assert_eq!(
        error,
        OpenError::InvalidSchema(Mismatch {
            table: "HISTORY",
            entity: "com.ehviewer.core.database.model.HistoryInfo",
        })
    );
    assert_eq!(
        error.to_string(),
        "database table HISTORY does not match com.ehviewer.core.database.model.HistoryInfo"
    );
    assert_eq!(identity(&path), None);
    assert!(names(&path, "trigger").is_empty());
    assert!(!names(&path, "table").contains(&"room_master_table".to_owned()));
}

#[test]
fn a_master_table_without_its_row_is_refused_and_older_copies_migrate() {
    let empty = copy(
        Database::Eh,
        25,
        "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)",
    );
    assert_eq!(
        writer::open(
            &empty,
            Database::Eh,
            &platform(JournalMode::WriteAheadLogging)
        )
        .unwrap_err(),
        OpenError::Inspection(inspection::Error::MissingIdentity)
    );
    assert_eq!(identity(&empty), None);
    // Room checks no identity before migrating and writes the current one after.
    let older = copy(Database::Eh, 24, "");
    drop(
        writer::open(
            &older,
            Database::Eh,
            &platform(JournalMode::WriteAheadLogging),
        )
        .unwrap(),
    );
    assert_eq!(
        identity(&older).as_deref(),
        Some(schemas(Database::Eh).last().unwrap().identity_hash)
    );
}

#[test]
fn unreadable_schemas_fail_adoption_as_unreadable() {
    // A view over a missing table passes identification but not `PRAGMA table_info`.
    let path = copy(
        Database::Eh,
        25,
        "DROP TABLE GALLERIES; CREATE VIEW GALLERIES AS SELECT * FROM MISSING",
    );
    assert_eq!(
        writer::open(
            &path,
            Database::Eh,
            &platform(JournalMode::WriteAheadLogging)
        )
        .unwrap_err(),
        OpenError::Inspection(inspection::Error::Unreadable)
    );
    assert_eq!(identity(&path), None);
}

#[test]
fn a_busy_adoption_fails_after_the_busy_timeout() {
    // The framework's metadata is current, so only Room's adoption needs the lock.
    let path = copy(
        Database::Search,
        2,
        "PRAGMA journal_mode = WAL;
         CREATE TABLE android_metadata (locale TEXT);
         INSERT INTO android_metadata VALUES ('en_US');",
    );
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let error = writer::open(
        &path,
        Database::Search,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap_err();
    assert_eq!(error, OpenError::Unwritable);
    assert_eq!(
        error.to_string(),
        "database copy cannot be prepared for Room"
    );
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(identity(&path), None);
}
