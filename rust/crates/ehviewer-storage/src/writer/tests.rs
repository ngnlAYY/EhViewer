//! Connection settings and write transaction shape on synthetic copies.

use super::{JournalMode, Platform, Writer, open};
use crate::query::{self, Error};
use ehviewer_database::schema::{Database, schema, schemas};
use rusqlite::{Connection, ErrorCode};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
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

/// A current copy of `database` in a private scratch directory.
fn copy(database: Database) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "ehviewer-storage-writer-unit-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("copy.db");
    let version = schemas(database).last().unwrap().version;
    let connection = Connection::open(&path).unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn cleanup(path: &Path, writer: Writer) {
    drop(writer);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

fn pragma(writer: &Writer, database: Database, name: &str) -> String {
    let connection = query::current(writer, database).unwrap();
    connection
        .pragma_query_value(None, name, |row| row.get::<_, rusqlite::types::Value>(0))
        .map(|value| match value {
            rusqlite::types::Value::Integer(number) => number.to_string(),
            rusqlite::types::Value::Text(text) => text,
            _ => panic!("unexpected pragma value"),
        })
        .unwrap()
}

#[test]
fn eh_connections_get_platform_defaults_room_settings_and_foreign_keys() {
    let path = copy(Database::Eh);
    let writer = open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    let settings: Vec<_> = [
        "foreign_keys",
        "legacy_alter_table",
        "secure_delete",
        "busy_timeout",
        "journal_mode",
        "synchronous",
        "temp_store",
        "recursive_triggers",
        "journal_size_limit",
        "wal_autocheckpoint",
    ]
    .into_iter()
    .map(|name| pragma(&writer, Database::Eh, name))
    .collect();
    assert_eq!(
        settings,
        ["1", "1", "1", "3000", "wal", "1", "2", "1", "524288", "100"].map(str::to_owned)
    );
    cleanup(&path, writer);
}

#[test]
fn search_connections_keep_foreign_keys_off_and_low_ram_mode_truncates() {
    let path = copy(Database::Search);
    let writer = open(&path, Database::Search, &platform(JournalMode::Truncate)).unwrap();
    assert_eq!(pragma(&writer, Database::Search, "foreign_keys"), "0");
    assert_eq!(
        pragma(&writer, Database::Search, "journal_mode"),
        "truncate"
    );
    assert_eq!(pragma(&writer, Database::Search, "synchronous"), "2");
    cleanup(&path, writer);
}

#[test]
fn writes_hold_an_immediate_transaction_and_roll_back_on_error() {
    let path = copy(Database::Eh);
    let mut writer = open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    let other = Connection::open(&path).unwrap();
    other.busy_timeout(Duration::ZERO).unwrap();
    let insert = "INSERT INTO FILTER (MODE,TEXT,ENABLE) VALUES (0,'x',1)";
    let result: Result<(), Error> = writer.write(Database::Eh, |connection| {
        assert!(!connection.is_autocommit());
        // BEGIN IMMEDIATE already holds the write lock before the first statement.
        let busy = other.execute_batch("BEGIN IMMEDIATE").unwrap_err();
        assert_eq!(busy.sqlite_error_code(), Some(ErrorCode::DatabaseBusy));
        connection.execute(insert, []).unwrap();
        Err(Error::Constraint)
    });
    assert_eq!(result, Err(Error::Constraint));
    let count = |connection: &Connection| -> i64 {
        connection
            .query_row("SELECT COUNT(*) FROM FILTER", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(count(&other), 0);
    writer
        .write(Database::Eh, |connection| {
            connection.execute(insert, []).unwrap();
            Ok(())
        })
        .unwrap();
    assert_eq!(count(&other), 1);
    assert_eq!(
        writer.write(Database::Search, |_| Ok(())),
        Err(Error::UnsupportedSchema)
    );
    // A competing writer makes BEGIN IMMEDIATE fail after the busy timeout.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        writer.write(Database::Eh, |_| Ok(())),
        Err(Error::Unwritable)
    );
    other.execute_batch("ROLLBACK").unwrap();
    drop(other);
    cleanup(&path, writer);
}

#[test]
fn automatic_platform_picks_the_journal_mode_from_the_device() {
    assert_eq!(
        Platform::automatic(false, 4096, "en_US"),
        platform(JournalMode::WriteAheadLogging)
    );
    assert_eq!(
        Platform::automatic(true, 4096, "en_US"),
        platform(JournalMode::Truncate)
    );
}

#[test]
fn open_or_create_makes_an_owner_only_file_and_keeps_an_existing_one() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = std::env::temp_dir().join(format!(
        "ehviewer-storage-writer-create-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("eh.db");
    let platform = platform(JournalMode::WriteAheadLogging);
    drop(super::open_or_create(&path, Database::Eh, &platform).unwrap());
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let first = fs::metadata(&path).unwrap().len();
    drop(super::open_or_create(&path, Database::Eh, &platform).unwrap());
    assert!(fs::metadata(&path).unwrap().len() >= first);
    assert!(matches!(
        super::open_or_create(
            &directory.join("missing").join("eh.db"),
            Database::Eh,
            &platform
        ),
        Err(super::OpenError::Open)
    ));
    fs::remove_dir_all(&directory).unwrap();
}
