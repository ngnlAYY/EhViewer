//! What Android's `SQLiteConnection.open` leaves in a file: page layout for
//! new files and `android_metadata`.

use ehviewer_database::schema::{Database, schema, schemas};
use ehviewer_storage::writer::{self, JournalMode, OpenError, Platform};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-framework-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// A current copy of `EhDatabase`, then `extra`.
fn current(extra: &str) -> PathBuf {
    let path = scratch();
    let connection = Connection::open(&path).unwrap();
    let version = schemas(Database::Eh).last().unwrap().version;
    for statement in schema(Database::Eh, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(extra).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn platform(journal: JournalMode, page_size: i64, locale: &str) -> Platform {
    Platform {
        journal,
        page_size,
        locale: locale.to_owned(),
    }
}

fn open(path: &Path, platform: &Platform) -> Result<(), OpenError> {
    writer::open(path, Database::Eh, platform).map(drop)
}

fn values(path: &Path, sql: &str) -> Vec<String> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    statement
        .query_map([], |row| {
            Ok(match row.get_ref(0)? {
                rusqlite::types::ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned(),
                other => format!("{:?}", other.data_type()),
            })
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// `(page_size, auto_vacuum)` as stored in the file.
fn layout(path: &Path) -> (i64, i64) {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT page_size, auto_vacuum FROM pragma_page_size, pragma_auto_vacuum",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
}

#[test]
fn new_files_take_the_device_page_size_and_full_auto_vacuum() {
    for journal in [JournalMode::WriteAheadLogging, JournalMode::Truncate] {
        let path = scratch();
        fs::File::create(&path).unwrap();
        open(&path, &platform(journal, 8192, "zh_CN_#Hans")).unwrap();
        assert_eq!(layout(&path), (8192, 1));
        assert_eq!(
            values(&path, "SELECT locale FROM android_metadata"),
            ["zh_CN_#Hans"]
        );
    }
}

#[test]
fn existing_files_keep_their_layout_and_record_the_locale() {
    let path = current("");
    let device = platform(JournalMode::WriteAheadLogging, 8192, "en_US");
    open(&path, &device).unwrap();
    assert_eq!(layout(&path), (4096, 0));
    let connection = Connection::open(&path).unwrap();
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata"),
        ["en_US"]
    );

    // Only the greatest locale is compared; an equal one rewrites nothing.
    connection
        .execute_batch("INSERT INTO android_metadata VALUES ('aa')")
        .unwrap();
    open(&path, &device).unwrap();
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata ORDER BY locale"),
        ["aa", "en_US"]
    );
    open(
        &path,
        &platform(JournalMode::WriteAheadLogging, 4096, "fr_FR"),
    )
    .unwrap();
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata"),
        ["fr_FR"]
    );

    // A blob reads as its text; a number never equals a locale.
    connection
        .execute_batch(
            "DELETE FROM android_metadata; INSERT INTO android_metadata VALUES (X'66725F4652')",
        )
        .unwrap();
    open(
        &path,
        &platform(JournalMode::WriteAheadLogging, 4096, "fr_FR"),
    )
    .unwrap();
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata"),
        ["Blob"]
    );
    connection
        .execute_batch("DELETE FROM android_metadata; INSERT INTO android_metadata VALUES (5)")
        .unwrap();
    open(&path, &device).unwrap();
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata"),
        ["en_US"]
    );
}

#[test]
fn metadata_that_cannot_be_written_fails_the_open() {
    let path = current("CREATE VIEW android_metadata AS SELECT 'old' AS locale");
    let error = open(
        &path,
        &platform(JournalMode::WriteAheadLogging, 4096, "en_US"),
    )
    .unwrap_err();
    assert_eq!(error, OpenError::Configure);
    assert_eq!(
        values(&path, "SELECT locale FROM android_metadata"),
        ["old"]
    );
}
