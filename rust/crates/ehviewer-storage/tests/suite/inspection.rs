//! Identification at open of current copies built from supported DDL.

use super::support::{copy_with, platform, query};
use ehviewer_database::schema::{Database, schema, schemas};
use ehviewer_storage::{
    inspection::Error,
    writer::{self, JournalMode, OpenError},
};
use ehviewer_testing::scratch;
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn open(path: &Path, database: Database) -> Result<(), OpenError> {
    writer::open(path, database, &platform(JournalMode::Truncate)).map(drop)
}

fn rejected(path: &Path) -> OpenError {
    open(path, Database::Eh).unwrap_err()
}

/// A database holding only the statements `master` and `row`, at version 25.
fn empty_room(master: &str, row: Option<&str>) -> PathBuf {
    let path = scratch().join("room.db");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(master).unwrap();
    if let Some(row) = row {
        connection.execute_batch(row).unwrap();
    }
    connection.pragma_update(None, "user_version", 25).unwrap();
    path
}

#[test]
fn every_current_copy_is_identified_without_new_tables() {
    for database in [Database::Eh, Database::Search] {
        let current = schemas(database).last().unwrap();
        let path = copy_with(database, current.version, "", true);
        let tables = "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name";
        let mut before = query::<String>(&path, tables);
        open(&path, database).unwrap();
        before.push(vec!["android_metadata".to_owned()]);
        before.sort();
        let mut after = query::<String>(&path, tables);
        after.sort();
        assert_eq!(after, before);
    }
}

#[test]
fn version_selects_the_identity() {
    // Version 24 DDL labelled 25: identity of 24 is not the identity of 25.
    let relabelled = |from| {
        let path = copy_with(Database::Eh, from, "", true);
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 25)
            .unwrap();
        path
    };
    assert_eq!(
        rejected(&relabelled(24)),
        OpenError::Inspection(Error::IdentityMismatch)
    );
    // Versions 23 and 25 share one identity; the label decides.
    open(&relabelled(23), Database::Eh).unwrap();
}

#[test]
fn missing_or_malformed_identity_fails_closed() {
    const MASTER: &str =
        "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)";
    let identity = schema(Database::Eh, 25).unwrap().identity_hash;
    for row in [
        None,
        Some(format!(
            "INSERT INTO room_master_table VALUES (41, '{identity}')"
        )),
        Some("INSERT INTO room_master_table VALUES (42, NULL)".to_owned()),
    ] {
        assert_eq!(
            rejected(&empty_room(MASTER, row.as_deref())),
            OpenError::Inspection(Error::MissingIdentity)
        );
    }
    let upper = format!(
        "INSERT INTO room_master_table VALUES (42, '{}')",
        identity.to_ascii_uppercase()
    );
    // Another version's alternate hash never substitutes; TEXT affinity stores 7 as
    // '7'; an untyped column keeps a real number.
    let other = format!(
        "INSERT INTO room_master_table VALUES (42, '{}')",
        schema(Database::Eh, 24).unwrap().legacy_identity_hash
    );
    for (master, row) in [
        (MASTER, upper.as_str()),
        (MASTER, other.as_str()),
        (MASTER, "INSERT INTO room_master_table VALUES (42, 7)"),
        (
            "CREATE TABLE room_master_table (id INTEGER PRIMARY KEY,identity_hash)",
            "INSERT INTO room_master_table VALUES (42, 7.5)",
        ),
    ] {
        assert_eq!(
            rejected(&empty_room(master, Some(row))),
            OpenError::Inspection(Error::IdentityMismatch)
        );
    }
    // The value is read as text, so exact identity bytes match as TEXT or BLOB,
    // and the alternate identity hash is accepted too.
    let legacy = schema(Database::Eh, 25).unwrap().legacy_identity_hash;
    for row in [
        format!("INSERT INTO room_master_table VALUES (42, '{identity}')"),
        format!("INSERT INTO room_master_table VALUES (42, CAST('{identity}' AS BLOB))"),
        format!("INSERT INTO room_master_table VALUES (42, '{legacy}')"),
    ] {
        open(&empty_room(MASTER, Some(&row)), Database::Eh).unwrap();
    }
    assert_eq!(
        rejected(&empty_room(
            "CREATE TABLE room_master_table (id INTEGER)",
            None
        )),
        OpenError::Inspection(Error::Unreadable)
    );
}

#[test]
fn errors_are_redacted() {
    let garbage = scratch().join("private-marker.db");
    fs::write(&garbage, [0x5a_u8; 4096]).unwrap();
    assert_eq!(rejected(&garbage), OpenError::Inspection(Error::Unreadable));

    let all = [
        Error::Unreadable,
        Error::MissingIdentity,
        Error::IdentityMismatch,
        Error::Engine,
    ];
    let messages: Vec<_> = all.iter().map(ToString::to_string).collect();
    for (error, message) in all.iter().zip(&messages) {
        assert!(!message.contains("private-marker"));
        assert!(!message.contains('/'));
        assert!(!format!("{error:?}").contains("private-marker"));
        let source: &dyn std::error::Error = error;
        assert!(source.source().is_none());
    }
    let mut unique = messages.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), all.len());
}
