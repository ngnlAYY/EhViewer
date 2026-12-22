//! Export of the library database over synthetic copies of the current `EhDatabase`.

use super::support::{copy_with, open_eh, platform, query};
use ehviewer_database::schema::Database;
use ehviewer_storage::{
    backup::{self, ExportError},
    library::{self, Gallery},
    query::Error,
    writer::{self, JournalMode, Writer},
};
use ehviewer_testing::scratch;
use rusqlite::{Connection, types::Value};
use std::{fs, io, path::Path};

fn gallery(gid: i64) -> Gallery {
    Gallery {
        gid,
        token: "t".to_owned(),
        title: Some("x".repeat(4096)),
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

struct Broken;

impl io::Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::Other.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The settings and every row of every table of the database at `path`.
fn content(path: &Path) -> Vec<String> {
    let mut content = Vec::new();
    for pragma in ["user_version", "page_size", "application_id", "encoding"] {
        content.push(format!(
            "{pragma} {:?}",
            query::<Value>(path, &format!("PRAGMA {pragma}"))
        ));
    }
    let schema = "SELECT type, name, sql FROM sqlite_master ORDER BY type, name";
    content.push(format!("{:?}", query::<Value>(path, schema)));
    for table in query::<String>(
        path,
        "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name",
    ) {
        let rows = format!("SELECT rowid, * FROM \"{}\" ORDER BY rowid", table[0]);
        content.push(format!("{} {:?}", table[0], query::<Value>(path, &rows)));
    }
    content
}

#[test]
fn an_export_holds_everything_committed_while_another_connection_reads() {
    let directory = scratch();
    let path = copy_with(Database::Eh, 25, "", true);
    let mut writer = writer::open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    library::put_history(&mut writer, &gallery(1), 1).unwrap();
    // A reader that began before the next commit keeps the log from being
    // folded into the main file past what it sees.
    let reader = Connection::open(&path).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM HISTORY;")
        .unwrap();
    library::put_history(&mut writer, &gallery(2), 2).unwrap();
    let mut exported = Vec::new();
    backup::export(&mut writer, &mut exported).unwrap();
    reader.execute_batch("ROLLBACK").unwrap();

    let target = directory.join("exported.db");
    fs::write(&target, &exported).unwrap();
    // Everything the original application checks before it opens the file, the
    // identity hash among it, is what the live database holds.
    assert_eq!(content(&target), content(&path));
    assert_eq!(
        query::<i64>(&target, "SELECT GID FROM HISTORY ORDER BY GID"),
        [[1], [2]]
    );
}

#[test]
fn an_export_leaves_no_copy_beside_the_database() {
    let path = copy_with(Database::Eh, 25, "", true);
    let mut writer = open_eh(&path);
    let sibling = path.with_file_name("copy.db-export");
    // What a killed export left is replaced.
    fs::write(&sibling, b"leftover").unwrap();
    let mut exported = Vec::new();
    backup::export(&mut writer, &mut exported).unwrap();
    assert!(exported.starts_with(b"SQLite format 3\0"));
    assert!(!sibling.exists());
    assert_eq!(
        backup::export(&mut writer, &mut Broken),
        Err(ExportError::Copy)
    );
    assert!(!sibling.exists());
}

#[test]
fn export_copies_an_identified_file_with_the_uncheckpointed_rows() {
    let directory = scratch();
    let path = copy_with(Database::Eh, 25, "", true);
    let wal_dir = path.parent().unwrap().to_path_buf();
    let mut writer: Writer = writer::open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    for gid in 0..64 {
        library::put_history(&mut writer, &gallery(gid), gid).unwrap();
    }
    library::clear_history(&mut writer).unwrap();
    library::put_history(&mut writer, &gallery(7), 7).unwrap();
    // The newest rows are only in the WAL.
    assert!(fs::metadata(wal_dir.join("copy.db-wal")).unwrap().len() > 0);
    let mut exported = Vec::new();
    let copied = backup::export(&mut writer, &mut exported).unwrap();
    assert_eq!(copied, u64::try_from(exported.len()).unwrap());
    let target = directory.join("exported.db");
    fs::write(&target, &exported).unwrap();
    assert_eq!(query::<i64>(&target, "PRAGMA user_version"), [[25]]);
    let copy = open_eh(&target);
    let gids: Vec<_> = library::history(&copy)
        .unwrap()
        .into_iter()
        .map(|record| record.gid)
        .collect();
    assert_eq!(gids, [7]);
    assert_eq!(
        backup::export(&mut writer, &mut Broken),
        Err(ExportError::Copy)
    );
}

#[test]
fn export_fails_before_copying_when_sqlite_refuses() {
    let search = copy_with(Database::Search, 2, "", true);
    let mut writer =
        writer::open(&search, Database::Search, &platform(JournalMode::Truncate)).unwrap();
    let mut sink = Vec::new();
    assert_eq!(
        backup::export(&mut writer, &mut sink),
        Err(ExportError::Store(Error::UnsupportedSchema))
    );
    let path = copy_with(Database::Eh, 25, "", true);
    let mut writer = writer::open(&path, Database::Eh, &platform(JournalMode::Truncate)).unwrap();
    let other = Connection::open(&path).unwrap();
    // The copy only reads, so nothing short of an exclusive lock refuses it.
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert_eq!(
        backup::export(&mut writer, &mut sink),
        Err(ExportError::Store(Error::Unwritable))
    );
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(sink, [] as [_; 0]);
    let messages =
        [ExportError::Copy, ExportError::Store(Error::Unwritable)].map(|error| error.to_string());
    assert_eq!(messages[1], Error::Unwritable.to_string());
    assert!(!messages[0].contains('/'));
    let source: &dyn std::error::Error = &ExportError::Copy;
    assert!(source.source().is_none());
}
