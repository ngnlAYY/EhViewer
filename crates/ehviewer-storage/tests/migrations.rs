//! Create and migrate transactions on synthetic copies of every supported version.

use ehviewer_database::schema::{Database, schema, schemas};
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

fn scratch() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-migrations-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// A copy of `database` at `version` (its DDL and identity), then `rows`.
fn copy(database: Database, version: u32, rows: &str) -> PathBuf {
    let path = scratch();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("PRAGMA synchronous = OFF; BEGIN")
        .unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(rows).unwrap();
    connection.execute_batch("COMMIT").unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn open(path: &Path, database: Database) -> Result<(), OpenError> {
    writer::open(path, database, &platform(JournalMode::WriteAheadLogging)).map(drop)
}

fn query<T: rusqlite::types::FromSql>(path: &Path, sql: &str) -> Vec<Vec<T>> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|index| row.get(index)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn version(path: &Path) -> i64 {
    query::<i64>(path, "PRAGMA user_version")[0][0]
}

#[test]
fn every_supported_version_migrates_to_the_current_schema() {
    for database in [Database::Eh, Database::Search] {
        let current = schemas(database).last().unwrap();
        for supported in schemas(database) {
            let path = copy(database, supported.version, "");
            open(&path, database).unwrap();
            assert_eq!(version(&path), i64::from(current.version));
            assert!(std::ptr::eq(
                inspection::inspect(&path, database).unwrap(),
                current
            ));
        }
    }
}

#[test]
fn rows_from_version_4_take_every_data_step() {
    let path = copy(
        Database::Eh,
        4,
        "INSERT INTO DOWNLOAD_LABELS (_id, LABEL, TIME) VALUES (1, 'later', 9), (2, 'first', 3);
         INSERT INTO HISTORY (TIME, MODE, GID, TOKEN, TITLE, THUMB, CATEGORY, RATING)
             VALUES (10, 0, 1, 't1', 'one', 'https://ehgt.org/ab/cd.jpg', 2, 4.5);
         INSERT INTO DOWNLOADS (STATE, LEGACY, TIME, LABEL, GID, TOKEN, TITLE, THUMB, CATEGORY, RATING)
             VALUES (3, 0, 20, 'later', 2, 't2', 'two', 'HTTPS://EXHENTAI.ORG/t/xy.jpg', 1, 3.0);
         INSERT INTO LOCAL_FAVORITES (TIME, GID, TOKEN, TITLE, THUMB, CATEGORY, RATING)
             VALUES (30, 3, 't3', 'three', 'https://s.exhentai.org/t/zz.jpg', 4, 2.5);",
    );
    open(&path, Database::Eh).unwrap();
    // Schema4to5 strips thumbnail hosts (LIKE ignores case); Schema12to13 copies
    // every list's galleries, downloads and favorites as NOT_FAVORITED.
    assert_eq!(
        query::<String>(
            &path,
            "SELECT TOKEN, TITLE, THUMB FROM GALLERIES ORDER BY GID"
        ),
        [
            ["t1", "one", "ab/cd.jpg"],
            ["t2", "two", "xy.jpg"],
            ["t3", "three", "zz.jpg"]
        ]
    );
    assert_eq!(
        query::<i64>(
            &path,
            "SELECT GID, FAVORITE_SLOT FROM GALLERIES WHERE GID > 1 ORDER BY GID"
        ),
        [[2, -2], [3, -2]]
    );
    assert_eq!(
        query::<i64>(&path, "SELECT GID, TIME FROM HISTORY"),
        [[1, 10]]
    );
    // Schema18to19 renames DOWNLOADS.POSITION, ranked by Schema10to11, to TIME.
    assert_eq!(
        query::<i64>(&path, "SELECT GID, STATE, TIME FROM DOWNLOADS"),
        [[2, 3, 0]]
    );
    assert_eq!(
        query::<String>(&path, "SELECT LABEL FROM DOWNLOADS"),
        [["later"]]
    );
    assert_eq!(
        query::<i64>(&path, "SELECT GID, TIME FROM LOCAL_FAVORITES"),
        [[3, 30]]
    );
    // Schema10to11 ranks labels by time.
    assert_eq!(
        query::<String>(&path, "SELECT LABEL FROM DOWNLOAD_LABELS ORDER BY POSITION"),
        [["first"], ["later"]]
    );
    // Schema20to21 rebuilt the index; the post-migration statements keep it in sync.
    assert_eq!(
        query::<i64>(
            &path,
            "SELECT rowid FROM GALLERIES_FTS WHERE GALLERIES_FTS MATCH 'two'"
        ),
        [[2]]
    );
}

#[test]
fn foreign_key_violations_roll_the_whole_migration_back() {
    let orphan = copy(
        Database::Eh,
        13,
        "INSERT INTO DOWNLOADS (STATE, LEGACY, TIME, POSITION, GID, TOKEN, CATEGORY, RATING)
             VALUES (0, 0, 1, 0, 5, 't5', 0, 0)",
    );
    let error = open(&orphan, Database::Eh).unwrap_err();
    assert_eq!(error, OpenError::ForeignKeyViolation("DOWNLOADS"));
    assert_eq!(
        error.to_string(),
        "migration left foreign key violations in DOWNLOADS"
    );
    assert_eq!(version(&orphan), 13);
    assert!(std::ptr::eq(
        inspection::inspect(&orphan, Database::Eh).unwrap(),
        schema(Database::Eh, 13).unwrap()
    ));
    // Schema17to18 drops galleries without a token; a download of one then
    // fails 18 -> 19's check, while an unreferenced one just disappears.
    let galleries = "INSERT INTO GALLERIES (GID, TOKEN, CATEGORY, RATING, FAVORITE_SLOT)
         VALUES (6, NULL, 0, 0, -2), (7, 't7', 0, 0, -2);";
    let tokenless = copy(Database::Eh, 17, galleries);
    open(&tokenless, Database::Eh).unwrap();
    assert_eq!(query::<i64>(&tokenless, "SELECT GID FROM GALLERIES"), [[7]]);
    let downloaded = copy(
        Database::Eh,
        17,
        &format!(
            "{galleries} INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, POSITION) VALUES (6, 0, 0, 1, 0)"
        ),
    );
    assert_eq!(
        open(&downloaded, Database::Eh).unwrap_err(),
        OpenError::ForeignKeyViolation("DOWNLOADS")
    );
    assert_eq!(version(&downloaded), 17);
}

#[test]
fn failing_statements_roll_back() {
    let path = copy(
        Database::Eh,
        4,
        "INSERT INTO DOWNLOAD_LABELS (_id, LABEL, TIME) VALUES (1, NULL, 0)",
    );
    let error = open(&path, Database::Eh).unwrap_err();
    assert_eq!(error, OpenError::MigrationFailed);
    assert_eq!(error.to_string(), "a database migration statement failed");
    assert_eq!(version(&path), 4);
    assert_eq!(
        query::<i64>(&path, "SELECT _id FROM DOWNLOAD_LABELS"),
        [[1]]
    );
}

#[test]
fn version_zero_is_created_and_conflicting_tables_are_refused() {
    let current = schemas(Database::Eh).last().unwrap();
    let empty = scratch();
    fs::File::create(&empty).unwrap();
    open(&empty, Database::Eh).unwrap();
    assert!(std::ptr::eq(
        inspection::inspect(&empty, Database::Eh).unwrap(),
        current
    ));
    let triggers: i64 = query(
        &empty,
        "SELECT count(*) FROM sqlite_master WHERE type = 'trigger'",
    )[0][0];
    assert_eq!(triggers, 4);

    let conflicting = scratch();
    Connection::open(&conflicting)
        .unwrap()
        .execute_batch("CREATE TABLE FILTER (x)")
        .unwrap();
    assert_eq!(
        open(&conflicting, Database::Eh).unwrap_err(),
        OpenError::InvalidSchema(Mismatch {
            table: "FILTER",
            entity: "com.ehviewer.core.database.model.Filter",
        })
    );
    assert_eq!(version(&conflicting), 0);
    // Only the open transaction rolls back; the framework's metadata stays.
    assert_eq!(
        query::<String>(&conflicting, "SELECT name FROM sqlite_master ORDER BY name"),
        [["FILTER"], ["android_metadata"]]
    );

    // Tables already in place at version 0 pass validation and are kept.
    let matching = copy(
        Database::Eh,
        current.version,
        "INSERT INTO FILTER (MODE, TEXT, ENABLE) VALUES (0, 'kept', 1)",
    );
    Connection::open(&matching)
        .unwrap()
        .execute_batch("PRAGMA user_version = 0; DELETE FROM room_master_table")
        .unwrap();
    open(&matching, Database::Eh).unwrap();
    assert_eq!(
        query::<String>(&matching, "SELECT TEXT FROM FILTER"),
        [["kept"]]
    );
    assert_eq!(version(&matching), i64::from(current.version));
}

#[test]
fn versions_without_a_registered_path_are_refused() {
    for unsupported in [-1, 3, 26] {
        let path = copy(Database::Eh, 25, "");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", unsupported)
            .unwrap();
        let error = open(&path, Database::Eh).unwrap_err();
        assert_eq!(error, OpenError::NoMigrationPath);
        assert_eq!(
            error.to_string(),
            "database version has no migration path to the current version"
        );
        assert_eq!(version(&path), unsupported);
    }
}
