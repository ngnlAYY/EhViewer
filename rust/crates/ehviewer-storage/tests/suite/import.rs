//! Backup import on synthetic copies: merge rules, failures and cleanup.

use super::support::{platform, query, write_copy};
use ehviewer_database::schema::Database;
use ehviewer_storage::{
    backup::{self, ImportError, Imported},
    downloads, inspection,
    lists::DownloadLabel,
    query::Error,
    writer::{self, JournalMode, OpenError, Writer},
};
use ehviewer_testing::scratch;
use rusqlite::Connection;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn copy(directory: &Path, name: &str, database: Database, version: u32, rows: &str) -> PathBuf {
    let path = directory.join(name);
    write_copy(&path, database, version, i64::from(version), rows, false);
    path
}

fn open(path: &Path) -> Writer {
    writer::open(
        path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap()
}

fn import(
    writer: &mut Writer,
    backup: &Path,
    scratch: &Path,
) -> (Imported, Result<(), ImportError>) {
    let mut source = fs::File::open(backup).unwrap();
    backup::import(
        writer,
        &mut source,
        scratch,
        &platform(JournalMode::WriteAheadLogging),
    )
}

const GALLERY: &str =
    "INSERT INTO GALLERIES (GID, TOKEN, TITLE, CATEGORY, RATING, FAVORITE_SLOT) VALUES";
const QUICK_SEARCH: &str = "INSERT INTO QUICK_SEARCH (NAME, MODE, CATEGORY, KEYWORD, ADVANCE_SEARCH, MIN_RATING, PAGE_FROM, PAGE_TO, POSITION, _id) VALUES";

fn current(directory: &Path) -> PathBuf {
    copy(
        directory,
        "eh.db",
        Database::Eh,
        25,
        &format!(
            "{GALLERY} (1, 'c1', 'current', 0, 0, -2);
             INSERT INTO DOWNLOAD_LABELS (LABEL, POSITION, _id) VALUES ('kept', 4, 1);
             INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL) VALUES (1, 3, 0, 100, 'kept');
             {QUICK_SEARCH} ('same', 0, 0, 'k', 0, 0, 0, 0, 0, 1);
             INSERT INTO FILTER (MODE, TEXT, ENABLE, _id) VALUES (0, 'dup', 1, 1);"
        ),
    )
}

const BACKUP: &str = "
    INSERT INTO PROGRESS (GID, PAGE) VALUES (2, 7);
    INSERT INTO DOWNLOAD_LABELS (LABEL, POSITION, _id) VALUES ('new', 0, 1), ('kept', 1, 2);
    INSERT INTO DOWNLOAD_DIRNAME (GID, DIRNAME) VALUES (2, 'dir2');
    INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL)
        VALUES (1, 4, 0, 5, NULL), (2, 2, 0, 10, 'new'), (3, 1, 0, 20, 'kept');
    INSERT INTO DOWNLOAD_ARTISTS (GID, ARTIST) VALUES (2, 'a'), (2, 'b');
    INSERT INTO HISTORY (GID, TIME) VALUES (4, 40);
    INSERT INTO LOCAL_FAVORITES (GID, TIME) VALUES (3, 30);
    INSERT INTO FILTER (MODE, TEXT, ENABLE, _id) VALUES (0, 'dup', 0, 1), (1, 'fresh', 1, 2);";

fn backup(directory: &Path, extra: &str) -> PathBuf {
    copy(
        directory,
        "backup.db",
        Database::Eh,
        25,
        &format!(
            "{GALLERY} (1, 'b1', 'backup', 0, 0, -2), (2, 't2', 'two', 0, 0, -2),
                 (3, 't3', 'three', 0, 0, -2), (4, 't4', 'four', 0, 0, -2);
             {QUICK_SEARCH} ('same', 0, 0, 'b', 0, 0, 0, 0, 0, 1), ('other', 0, 0, 'o', 0, 0, 0, 0, 1, 2);
             {BACKUP} {extra}"
        ),
    )
}

fn sidecars(scratch: &Path) -> Vec<bool> {
    ["", "-wal", "-shm", "-journal"]
        .iter()
        .map(|suffix| Path::new(&format!("{}{suffix}", scratch.display())).exists())
        .collect()
}

#[test]
fn sidecars_left_by_a_killed_import_are_not_replayed() {
    let directory = scratch();
    let live = current(&directory);
    let tmp = directory.join("tmp.db");
    // The log of an earlier import that the process did not finish.
    let earlier = copy(&directory, "earlier.db", Database::Eh, 25, "");
    let connection = Connection::open(&earlier).unwrap();
    connection
        .execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             INSERT INTO GALLERIES (GID, TOKEN, TITLE, CATEGORY, RATING, FAVORITE_SLOT)
                 VALUES (99, 'old', 'earlier', 0, 0, -2);",
        )
        .unwrap();
    fs::copy(
        directory.join("earlier.db-wal"),
        directory.join("tmp.db-wal"),
    )
    .unwrap();
    drop(connection);

    let source = backup(&directory, "");
    let mut writer = open(&live);
    import(&mut writer, &source, &tmp).1.unwrap();
    drop(writer);
    assert_eq!(
        query::<i64>(&live, "SELECT GID FROM GALLERIES ORDER BY GID"),
        [[1], [2], [3], [4]]
    );
    assert_eq!(sidecars(&tmp), [false; 4]);
}

#[test]
fn a_new_download_of_a_stored_gallery_takes_only_the_page_count_of_the_backup() {
    let directory = scratch();
    let live = current(&directory);
    let connection = Connection::open(&live).unwrap();
    connection
        .execute_batch(&format!(
            "{GALLERY} (2, 'c2', 'kept title', 0, 0, 3), (3, 'c3', 'uncounted', 0, 0, -2);
             UPDATE GALLERIES SET PAGES = 9;
             INSERT INTO HISTORY (GID, TIME) VALUES (2, 1), (3, 1);"
        ))
        .unwrap();
    drop(connection);
    // The backup counts no pages of gallery 3; gallery 1 is downloaded already.
    let source = backup(
        &directory,
        "UPDATE GALLERIES SET PAGES = 3 WHERE GID IN (1, 2);",
    );
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &source, &directory.join("tmp.db"));
    outcome.unwrap();
    let kept = imported
        .downloads
        .iter()
        .find(|info| info.gallery.gid == 2)
        .unwrap();
    assert_eq!(kept.gallery.title.as_deref(), Some("kept title"));
    assert_eq!(kept.gallery.favorite_slot, 3);
    let pages: Vec<_> = imported
        .downloads
        .iter()
        .map(|info| (info.gallery.gid, info.gallery.pages))
        .collect();
    assert_eq!(pages, [(2, 3), (3, 9)]);
    drop(writer);
    assert_eq!(
        query::<i64>(
            &live,
            "SELECT PAGES FROM GALLERIES WHERE GID < 4 ORDER BY GID"
        ),
        [[9], [3], [9]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT TITLE FROM GALLERIES WHERE GID = 2"),
        [["kept title".to_owned()]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT FAVORITE_SLOT FROM GALLERIES WHERE GID = 2"),
        [[3]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT STATE FROM DOWNLOADS WHERE GID = 2").len(),
        1
    );
}

#[test]
fn an_imported_download_names_the_directory_the_database_keeps() {
    let directory = scratch();
    let live = current(&directory);
    let connection = Connection::open(&live).unwrap();
    connection
        .execute_batch(
            "INSERT INTO DOWNLOAD_DIRNAME (GID, DIRNAME) VALUES (2, 'local2'), (3, 'local3');",
        )
        .unwrap();
    drop(connection);
    // The backup names another directory for gallery 2 and none for gallery 3.
    let source = backup(&directory, "");
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &source, &directory.join("tmp.db"));
    outcome.unwrap();
    let names: Vec<_> = imported
        .downloads
        .iter()
        .map(|info| (info.download.gid, info.dirname.as_deref()))
        .collect();
    assert_eq!(names, [(2, Some("local2")), (3, Some("local3"))]);
}

#[test]
fn a_download_whose_gallery_cannot_be_read_is_left_out_and_the_rest_is_imported() {
    let directory = scratch();
    let live = current(&directory);
    // A title that is not text makes reading the stored gallery 3 fail.
    Connection::open(&live)
        .unwrap()
        .execute_batch(&format!("{GALLERY} (3, 'c3', X'00', 0, 0, -2);"))
        .unwrap();
    let source = backup(
        &directory,
        "INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL) VALUES (4, 3, 0, 30, NULL);",
    );
    let scratch = directory.join("tmp.db");
    let mut writer = open(&live);
    let gids = |imported: &Imported| -> Vec<i64> {
        imported
            .downloads
            .iter()
            .map(|info| info.gallery.gid)
            .collect()
    };

    let (imported, outcome) = import(&mut writer, &source, &scratch);
    assert!(matches!(outcome, Err(ImportError::Store(_))));
    assert_eq!(gids(&imported), [2, 4]);
    assert_eq!(
        query::<i64>(&live, "SELECT GID FROM DOWNLOADS ORDER BY GID"),
        [[1], [2], [4]]
    );
    // The list of downloads still loads, and the steps after the downloads ran.
    assert_eq!(downloads::download_infos(&writer).unwrap().len(), 3);
    assert_eq!(query::<i64>(&live, "SELECT GID FROM HISTORY"), [[4]]);
    assert_eq!(
        query::<String>(&live, "SELECT TEXT FROM FILTER ORDER BY _id"),
        [["dup"], ["fresh"]]
    );

    // A retry finds the same row and adds nothing.
    let (imported, outcome) = import(&mut writer, &source, &scratch);
    assert!(matches!(outcome, Err(ImportError::Store(_))));
    assert_eq!(gids(&imported), [] as [i64; 0]);
    assert_eq!(
        query::<i64>(&live, "SELECT GID FROM DOWNLOADS ORDER BY GID"),
        [[1], [2], [4]]
    );
}

#[test]
fn a_download_listed_anew_without_a_label_takes_the_label_and_time_of_the_backup() {
    let directory = scratch();
    let live = current(&directory);
    // Gallery 2 was listed after its backup row was added, gallery 3 before,
    // and gallery 4 after it but with history, as a download the user added.
    let connection = Connection::open(&live).unwrap();
    connection
        .execute_batch(&format!(
            "{GALLERY} (2, 'c2', 'two', 0, 0, -2), (3, 'c3', 'three', 0, 0, -2),
                 (4, 'c4', 'four', 0, 0, -2);
             INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL)
                 VALUES (2, 3, 0, 1000, NULL), (3, 3, 0, 15, NULL), (4, 3, 0, 1000, NULL);
             INSERT INTO HISTORY (GID, TIME) VALUES (4, 1000);
             INSERT INTO DOWNLOAD_ARTISTS (GID, ARTIST) VALUES (2, 'local');"
        ))
        .unwrap();
    drop(connection);
    let source = backup(
        &directory,
        "INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL) VALUES (4, 3, 0, 1, 'new');",
    );
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &source, &directory.join("tmp.db"));
    outcome.unwrap();
    assert_eq!(imported.downloads, [] as [_; 0]);
    let restored: Vec<_> = imported
        .restored
        .iter()
        .map(|row| {
            let download = &row.download;
            (download.gid, download.time, download.label.as_deref())
        })
        .collect();
    assert_eq!(restored, [(2, 10, Some("new"))]);
    assert_eq!(imported.restored[0].artists, ["a", "b"]);
    drop(writer);
    // The state stays that of the listed download.
    assert_eq!(
        query::<i64>(&live, "SELECT GID, STATE, TIME FROM DOWNLOADS ORDER BY GID"),
        [[1, 3, 100], [2, 3, 10], [3, 3, 15], [4, 3, 1000]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT LABEL FROM DOWNLOADS WHERE GID = 2"),
        [["new".to_owned()]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT ARTIST FROM DOWNLOAD_ARTISTS ORDER BY ARTIST"),
        [["a"], ["b"]]
    );
}

#[test]
fn backups_merge_step_by_step() {
    let directory = scratch();
    let live = current(&directory);
    let source = backup(&directory, "");
    let before = fs::read(&source).unwrap();
    let scratch = directory.join("tmp.db");
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &source, &scratch);
    outcome.unwrap();
    drop(writer);
    // Existing rows win; new ones arrive.
    assert_eq!(
        query::<String>(&live, "SELECT TITLE FROM GALLERIES ORDER BY GID"),
        [["current"], ["two"], ["three"], ["four"]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT GID, PAGE FROM PROGRESS"),
        [[2, 7]]
    );
    // New labels only, appended after the current maximum with fresh ids.
    assert_eq!(
        imported.labels,
        [DownloadLabel {
            label: "new".into(),
            position: 5,
            id: Some(2)
        }]
    );
    assert_eq!(
        query::<String>(&live, "SELECT LABEL FROM DOWNLOAD_LABELS ORDER BY POSITION"),
        [["kept"], ["new"]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT DIRNAME FROM DOWNLOAD_DIRNAME"),
        [["dir2"]]
    );
    // Oldest first, existing gids skipped, waiting and downloading reset to none.
    let added: Vec<_> = imported
        .downloads
        .iter()
        .map(|info| (info.gallery.gid, info.download.state))
        .collect();
    assert_eq!(added, [(2, 0), (3, 0)]);
    assert_eq!(
        query::<i64>(&live, "SELECT GID, STATE, TIME FROM DOWNLOADS ORDER BY GID"),
        [[1, 3, 100], [2, 0, 10], [3, 0, 20]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT ARTIST FROM DOWNLOAD_ARTISTS ORDER BY ARTIST"),
        [["a"], ["b"]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT GID, TIME FROM HISTORY"),
        [[4, 40]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT GID, TIME FROM LOCAL_FAVORITES"),
        [[3, 30]]
    );
    // New quick search names follow the current rows.
    assert_eq!(
        query::<String>(
            &live,
            "SELECT NAME || ':' || KEYWORD || ':' || POSITION || ':' || _id FROM QUICK_SEARCH ORDER BY POSITION"
        ),
        [["same:k:0:1"], ["other:o:1:2"]]
    );
    // A filter whose text and mode are already present is skipped.
    assert_eq!(
        query::<i64>(&live, "SELECT MODE, ENABLE, _id FROM FILTER ORDER BY _id"),
        [[0, 1, 1], [1, 1, 2]]
    );
    assert_eq!(sidecars(&scratch), [false; 4]);
    assert_eq!(fs::read(&source).unwrap(), before);
    assert_eq!(format!("{imported:?}"), "Imported([redacted])");
}

#[test]
fn older_and_empty_backups_open_through_the_writer() {
    let directory = scratch();
    let live = current(&directory);
    let older = copy(
        &directory,
        "older.db",
        Database::Eh,
        4,
        "INSERT INTO HISTORY (TIME, MODE, GID, TOKEN, TITLE, THUMB, CATEGORY, RATING)
             VALUES (10, 0, 9, 't9', 'nine', NULL, 2, 4.5)",
    );
    let scratch = directory.join("tmp.db");
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &older, &scratch);
    outcome.unwrap();
    assert_eq!(imported, Imported::default());
    assert_eq!(
        query::<i64>(&live, "SELECT GID, TIME FROM HISTORY"),
        [[9, 10]]
    );
    // An empty file is created as an empty database, so nothing is merged.
    let empty = directory.join("empty.db");
    fs::File::create(&empty).unwrap();
    let (imported, outcome) = import(&mut writer, &empty, &scratch);
    outcome.unwrap();
    assert_eq!(imported, Imported::default());
    assert_eq!(query::<i64>(&live, "SELECT count(*) FROM GALLERIES"), [[2]]);
    assert_eq!(sidecars(&scratch), [false; 4]);
}

struct Failing;

impl io::Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("unreadable"))
    }
}

#[test]
fn a_copy_with_unexpected_schema_objects_is_refused_and_deleted() {
    let directory = scratch();
    let live = current(&directory);
    let tmp = directory.join("tmp.db");
    let mut writer = open(&live);
    let refused = ImportError::Open(OpenError::Inspection(inspection::Error::Unreadable));
    for schema in [
        "DROP TABLE FILTER;
         CREATE VIEW FILTER AS SELECT 0 AS MODE, 'a' AS TEXT, 1 AS ENABLE, 1 AS _id;",
        "CREATE TABLE IF NOT EXISTS android_metadata (locale TEXT);
         CREATE TRIGGER extra AFTER INSERT ON android_metadata BEGIN SELECT 1; END;",
        "CREATE TABLE IF NOT EXISTS android_metadata (locale TEXT);
         CREATE TRIGGER room_fts_content_sync_x AFTER INSERT ON android_metadata
         BEGIN SELECT 1; END;",
        "CREATE TRIGGER ROOM_FTS_CONTENT_SYNC_x AFTER INSERT ON GALLERIES
         BEGIN SELECT 1; END;",
        "CREATE TRIGGER \"room_fts_content_sync_y --z\" AFTER INSERT ON GALLERIES
         BEGIN SELECT 1; END;",
        "CREATE VIRTUAL TABLE extra USING fts4(x);",
        "ALTER TABLE FILTER ADD COLUMN extra AS (1);",
    ] {
        let source = backup(&directory, "");
        Connection::open(&source)
            .unwrap()
            .execute_batch(schema)
            .unwrap();
        let (imported, outcome) = import(&mut writer, &source, &tmp);
        assert_eq!(outcome, Err(refused), "{schema}");
        assert_eq!(imported, Imported::default());
        assert_eq!(sidecars(&tmp), [false; 4]);
        fs::remove_file(source).unwrap();
    }
    let source = directory.join("not-a-database.db");
    fs::write(&source, [b'x'; 4096]).unwrap();
    let (_, outcome) = import(&mut writer, &source, &tmp);
    assert_eq!(outcome, Err(refused));
    assert_eq!(sidecars(&tmp), [false; 4]);
}

#[test]
fn nothing_is_copied_for_a_wrong_store_or_scratch_path() {
    let directory = scratch();
    let live = current(&directory);
    let source = backup(&directory, "");
    let mut writer = open(&live);
    let (_, outcome) = import(&mut writer, &source, &live);
    let error = outcome.unwrap_err();
    assert_eq!(error, ImportError::ScratchIsCurrent);
    assert_eq!(
        error.to_string(),
        "scratch copy path is the current database"
    );
    assert_eq!(
        query::<String>(&live, "SELECT TITLE FROM GALLERIES"),
        [["current"]]
    );

    let search = copy(&directory, "search.db", Database::Search, 2, "");
    let mut searches = writer::open(
        &search,
        Database::Search,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    let scratch = directory.join("tmp.db");
    let (_, outcome) = import(&mut searches, &source, &scratch);
    let error = outcome.unwrap_err();
    assert_eq!(error, ImportError::Store(Error::UnsupportedSchema));
    assert_eq!(error.to_string(), Error::UnsupportedSchema.to_string());
    assert!(!scratch.exists());

    // The partial copy of a source that fails is deleted.
    let (_, outcome) = backup::import(
        &mut writer,
        &mut Failing,
        &scratch,
        &platform(JournalMode::Truncate),
    );
    let error = outcome.unwrap_err();
    assert_eq!(error, ImportError::Copy);
    assert_eq!(error.to_string(), "backup could not be copied for import");
    assert!(!scratch.exists());
}

#[test]
fn failures_keep_earlier_steps_and_delete_the_copy() {
    let directory = scratch();
    let live = current(&directory);
    let scratch = directory.join("tmp.db");
    let mut writer = open(&live);

    let search = copy(&directory, "search.db", Database::Search, 2, "");
    let (_, outcome) = import(&mut writer, &search, &scratch);
    let error = outcome.unwrap_err();
    assert_eq!(error, ImportError::Open(OpenError::NoMigrationPath));
    assert_eq!(error.to_string(), OpenError::NoMigrationPath.to_string());
    assert_eq!(sidecars(&scratch), [false; 4]);

    // A new label after a label at the largest position fails after galleries
    // and progress were merged.
    let last_position = |position: i32| {
        Connection::open(&live)
            .unwrap()
            .execute("UPDATE DOWNLOAD_LABELS SET POSITION = ?1", [position])
            .unwrap();
    };
    last_position(i32::MAX);
    let full = copy(
        &directory,
        "full.db",
        Database::Eh,
        25,
        &format!(
            "{GALLERY} (2, 't2', 'two', 0, 0, -2);
             INSERT INTO PROGRESS (GID, PAGE) VALUES (2, 7);
             INSERT INTO DOWNLOAD_LABELS (LABEL, POSITION) VALUES ('new', 0);"
        ),
    );
    let (imported, outcome) = import(&mut writer, &full, &scratch);
    let error = outcome.unwrap_err();
    assert_eq!(error, ImportError::Plan);
    assert_eq!(
        error.to_string(),
        "backup label positions exceed the 32-bit range"
    );
    assert_eq!(imported, Imported::default());
    assert_eq!(
        query::<i64>(&live, "SELECT GID, PAGE FROM PROGRESS"),
        [[2, 7]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT count(*) FROM DOWNLOAD_LABELS"),
        [[1]]
    );
    assert_eq!(sidecars(&scratch), [false; 4]);
    last_position(4);

    // A download whose label the backup lacks fails its upsert last; earlier
    // downloads stay, later steps never run.
    let directory = self::scratch();
    let source = backup(
        &directory,
        &format!(
            "{GALLERY} (5, 't5', 'five', 0, 0, -2);
             INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL) VALUES (5, 3, 0, 50, 'ghost');"
        ),
    );
    let (imported, outcome) = import(&mut writer, &source, &scratch);
    assert_eq!(outcome, Err(ImportError::Store(Error::Constraint)));
    let added: Vec<_> = imported
        .downloads
        .iter()
        .map(|info| info.gallery.gid)
        .collect();
    assert_eq!(added, [2, 3]);
    assert_eq!(imported.labels.len(), 1);
    assert_eq!(
        query::<i64>(&live, "SELECT GID FROM DOWNLOADS ORDER BY GID"),
        [[1], [2], [3]]
    );
    assert_eq!(
        query::<String>(&live, "SELECT TITLE FROM GALLERIES WHERE GID = 5"),
        [["five"]]
    );
    assert_eq!(
        query::<i64>(&live, "SELECT GID FROM HISTORY"),
        Vec::<[i64; 1]>::new()
    );
    assert_eq!(sidecars(&scratch), [false; 4]);
}

/// Every row of every table but the full-text index and downloads, sorted, as
/// debug text.
fn rows(path: &Path) -> Vec<(String, Vec<String>)> {
    let tables = query::<String>(
        path,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND sql NOT LIKE 'CREATE VIRTUAL%'
             AND name NOT LIKE '%fts%' AND name NOT IN
                 ('room_master_table', 'android_metadata', 'sqlite_sequence', 'DOWNLOADS')
             ORDER BY name",
    );
    tables
        .into_iter()
        .map(|table| {
            let name = table[0].clone();
            let mut rows: Vec<String> =
                query::<rusqlite::types::Value>(path, &format!("SELECT * FROM {name}"))
                    .into_iter()
                    .map(|row| format!("{row:?}"))
                    .collect();
            rows.sort();
            (name, rows)
        })
        .collect()
}

#[test]
fn an_exported_backup_imports_back_into_an_empty_database() {
    let directory = scratch();
    let source = backup(
        &directory,
        &format!(
            "{GALLERY} (6, 't6', 'six', 0, 0, -2), (7, 't7', 'seven', 0, 0, -2);
             INSERT INTO DOWNLOADS (GID, STATE, LEGACY, TIME, LABEL)
                 VALUES (4, 0, 0, 30, NULL), (6, 3, 0, 40, 'new'), (7, 4, 0, 50, NULL);"
        ),
    );
    let mut writer = open(&source);
    let mut exported = Vec::new();
    backup::export(&mut writer, &mut exported).unwrap();
    drop(writer);
    let file = directory.join("exported.db");
    fs::write(&file, &exported).unwrap();

    let live = copy(&directory, "eh.db", Database::Eh, 25, "");
    let scratch = directory.join("tmp.db");
    let mut writer = open(&live);
    let (imported, outcome) = import(&mut writer, &file, &scratch);
    outcome.unwrap();
    drop(writer);

    let expected = rows(&source);
    let sizes: Vec<_> = expected
        .iter()
        .map(|(name, rows)| (name.as_str(), rows.len()))
        .collect();
    assert_eq!(
        sizes,
        [
            ("DOWNLOAD_ARTISTS", 2),
            ("DOWNLOAD_DIRNAME", 1),
            ("DOWNLOAD_LABELS", 2),
            ("FILTER", 2),
            ("GALLERIES", 6),
            ("HISTORY", 1),
            ("LOCAL_FAVORITES", 1),
            ("PROGRESS", 1),
            ("QUICK_SEARCH", 2),
        ]
    );
    assert_eq!(rows(&live), expected);
    // Waiting and downloading entries come back as none; nothing else changes.
    assert_eq!(
        query::<rusqlite::types::Value>(&live, "SELECT * FROM DOWNLOADS ORDER BY GID"),
        query::<rusqlite::types::Value>(
            &source,
            "SELECT GID, CASE WHEN STATE IN (1, 2) THEN 0 ELSE STATE END, LEGACY, TIME, LABEL
                 FROM DOWNLOADS ORDER BY GID"
        )
    );
    let added: Vec<_> = imported
        .downloads
        .iter()
        .map(|info| (info.gallery.gid, info.download.state))
        .collect();
    assert_eq!(added, [(1, 4), (2, 0), (3, 0), (4, 0), (6, 3), (7, 4)]);
    assert_eq!(imported.labels.len(), 2);
    assert_eq!(sidecars(&scratch), [false; 4]);
}
