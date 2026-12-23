use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::library::Gallery;
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use ehviewer_testing::scratch;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// A gallery row of `gid` with the token `t{gid}` and every other column empty.
pub fn gallery(gid: i64) -> Gallery {
    Gallery {
        gid,
        token: format!("t{gid}"),
        title: None,
        title_jpn: None,
        thumb_key: None,
        category: 0,
        posted: None,
        uploader: None,
        rating: 0.0,
        simple_tags: None,
        pages: 0,
        simple_language: None,
        favorite_slot: 0,
    }
}

/// A device with 4 KiB `/data` blocks and an `en_US` default locale.
pub fn platform(journal: JournalMode) -> Platform {
    platform_with(journal, 4096, "en_US")
}

pub fn platform_with(journal: JournalMode, page_size: i64, locale: &str) -> Platform {
    Platform {
        journal,
        page_size,
        locale: locale.to_owned(),
    }
}

/// The path of a database in a directory of its own.
pub fn database_path() -> PathBuf {
    scratch().join("copy.db")
}

/// Creates a synthetic database at `path` using DDL of `ddl_version`
/// wrapped in a transaction, optionally skipping foreign keys, then runs
/// `rows` and sets `user_version = version`.
pub fn write_copy(
    path: &Path,
    database: Database,
    ddl_version: u32,
    user_version: i64,
    rows: &str,
    foreign_keys: bool,
) {
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    if !foreign_keys {
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .unwrap();
    }
    connection.execute_batch("BEGIN").unwrap();
    for statement in schema(database, ddl_version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    if !rows.is_empty() {
        connection.execute_batch(rows).unwrap();
    }
    connection.execute_batch("COMMIT").unwrap();
    connection
        .pragma_update(None, "user_version", user_version)
        .unwrap();
}

pub fn copy_with(database: Database, version: u32, rows: &str, foreign_keys: bool) -> PathBuf {
    let path = database_path();
    write_copy(
        &path,
        database,
        version,
        i64::from(version),
        rows,
        foreign_keys,
    );
    path
}

/// The writer of the current `EhDatabase` at `path`.
pub fn open_eh(path: &Path) -> Writer {
    writer::open(path, Database::Eh, &platform(JournalMode::Truncate)).unwrap()
}

/// A current `EhDatabase` holding `rows`, foreign keys not enforced on them.
pub fn current_unchecked(rows: &str) -> Writer {
    open_eh(&copy_with(Database::Eh, 25, rows, false))
}

/// Tables that are not the schema's own, under a valid current identity.
pub fn forged_eh(tables: &str) -> Writer {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    connection.execute_batch("BEGIN").unwrap();
    connection.execute_batch(tables).unwrap();
    for statement in schema(Database::Eh, 25).unwrap().setup_queries {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch("COMMIT").unwrap();
    connection.pragma_update(None, "user_version", 25).unwrap();
    drop(connection);
    open_eh(&path)
}

/// A current `SearchDatabase`, which no `EhDatabase` query accepts.
pub fn search_store() -> Writer {
    open_writer(Database::Search, 2, JournalMode::Truncate)
}

pub fn open_writer(database: Database, version: u32, journal: JournalMode) -> Writer {
    let path = copy_with(database, version, "", true);
    writer::open(&path, database, &platform(journal)).unwrap()
}

pub fn current_writer(rows: &str) -> Writer {
    let path = copy_with(Database::Eh, 25, rows, true);
    writer::open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap()
}

pub fn query<T: rusqlite::types::FromSql>(path: &Path, sql: &str) -> Vec<Vec<T>> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|index| row.get(index)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
