//! Tracker setup, name resolution and trigger sync on synthetic copies.

use super::{SubscribeError, Tracker, subscribe, take, unsubscribe};
use crate::writer::{self, JournalMode, Platform, Writer};
use ehviewer_database::schema::{Database, schema, schemas};
use rusqlite::Connection;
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

/// A current copy of `database` in a private scratch directory, opened.
fn open(database: Database) -> (PathBuf, Writer) {
    let directory = std::env::temp_dir().join(format!(
        "ehviewer-storage-invalidation-unit-{}-{}",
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
    drop(connection);
    let writer = writer::open(&path, database, &platform(JournalMode::WriteAheadLogging)).unwrap();
    (path, writer)
}

fn cleanup(path: &Path, writer: Writer) {
    drop(writer);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

fn triggers(writer: &mut Writer) -> Vec<String> {
    let (_, connection) = writer.tracking();
    connection
        .prepare("SELECT name FROM sqlite_temp_master WHERE type = 'trigger' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn logged(writer: &mut Writer) -> Vec<(i64, i64)> {
    let (_, connection) = writer.tracking();
    connection
        .prepare("SELECT table_id, invalidated FROM room_table_modification_log ORDER BY table_id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn named(tables: &[&str]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| {
            ["DELETE", "INSERT", "UPDATE"]
                .map(|kind| format!("room_table_modification_trigger_{table}_{kind}"))
        })
        .collect()
}

#[test]
fn names_resolve_case_insensitively_and_shadows_share_an_id() {
    let eh = Tracker::new(Database::Eh);
    assert_eq!(
        eh.tracked,
        [
            "galleries",
            "download_labels",
            "downloads",
            "download_dirname",
            "download_artists",
            "filter",
            "history",
            "local_favorites",
            "progress",
            "quick_search",
            "galleries",
        ]
    );
    assert_eq!(eh.id("GALLERIES_FTS"), Some(0));
    assert_eq!(eh.id("galleries_fts"), Some(0));
    assert_eq!(eh.id("Galleries"), Some(0));
    assert_eq!(eh.id("Quick_Search"), Some(9));
    assert_eq!(eh.id("suggestions"), None);
    let search = Tracker::new(Database::Search);
    assert_eq!(search.tracked, ["suggestions"]);
    assert_eq!(search.id("SUGGESTIONS"), Some(0));
    assert_eq!(search.id("GALLERIES"), None);
}

#[test]
fn setup_creates_the_temp_log_unless_the_connection_is_query_only() {
    let connection = Connection::open_in_memory().unwrap();
    let temp = |connection: &Connection| -> i64 {
        connection
            .query_row("SELECT count(*) FROM sqlite_temp_master", [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    connection.pragma_update(None, "query_only", true).unwrap();
    let mut tracker = Tracker::new(Database::Eh);
    tracker.init(&connection).unwrap();
    assert!(!tracker.needs_sync);
    assert_eq!(temp(&connection), 0);
    connection.pragma_update(None, "query_only", false).unwrap();
    tracker.init(&connection).unwrap();
    assert!(tracker.needs_sync);
    assert_eq!(temp(&connection), 1);
}

#[test]
fn triggers_follow_subscriptions_and_drop_at_the_next_sync() {
    let (path, mut writer) = open(Database::Eh);
    assert_eq!(triggers(&mut writer), Vec::<String>::new());
    let first = subscribe(&mut writer, &["HISTORY", "GALLERIES_FTS"]).unwrap();
    let second = subscribe(&mut writer, &["history"]).unwrap();
    assert_eq!(triggers(&mut writer), named(&["galleries", "history"]));
    assert_eq!(logged(&mut writer), [(0, 0), (6, 0)]);
    unsubscribe(&mut writer, first);
    assert_eq!(triggers(&mut writer), named(&["galleries", "history"]));
    writer.write(Database::Eh, |_| Ok(())).unwrap();
    assert_eq!(triggers(&mut writer), named(&["history"]));
    unsubscribe(&mut writer, second);
    unsubscribe(&mut writer, second);
    writer.write(Database::Eh, |_| Ok(())).unwrap();
    assert_eq!(triggers(&mut writer), Vec::<String>::new());
    // Stopping keeps the log rows.
    assert_eq!(logged(&mut writer), [(0, 0), (6, 0)]);
    assert_eq!(take(&mut writer), Vec::new());
    cleanup(&path, writer);
}

#[test]
fn failed_trigger_syncs_subscribe_nothing_and_are_retried() {
    let (path, mut writer) = open(Database::Eh);
    writer.tracking().1.busy_timeout(Duration::ZERO).unwrap();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        subscribe(&mut writer, &["FILTER"]),
        Err(SubscribeError::Unwritable)
    );
    assert_eq!(writer.tracking().0.counts[5], 0);
    other.execute_batch("ROLLBACK").unwrap();
    let filter = subscribe(&mut writer, &["FILTER"]).unwrap();
    assert_eq!(triggers(&mut writer), named(&["filter"]));
    unsubscribe(&mut writer, filter);
    // A write syncs first; while another connection holds the lock, it fails
    // before its own transaction and keeps the triggers for the next try.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        writer.write(Database::Eh, |_| Ok(())),
        Err(crate::query::Error::Unwritable)
    );
    assert_eq!(triggers(&mut writer), named(&["filter"]));
    other.execute_batch("ROLLBACK").unwrap();
    writer.write(Database::Eh, |_| Ok(())).unwrap();
    assert_eq!(triggers(&mut writer), Vec::<String>::new());
    drop(other);
    cleanup(&path, writer);
}
