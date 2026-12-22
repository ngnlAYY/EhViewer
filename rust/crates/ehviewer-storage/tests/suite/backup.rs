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
use rusqlite::Connection;
use std::{fs, io};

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

#[test]
fn export_checkpoints_vacuums_and_copies_an_identified_file() {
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
    // Uncheckpointed frames live in the WAL until export folds them in.
    assert!(fs::metadata(wal_dir.join("copy.db-wal")).unwrap().len() > 0);
    let mut exported = Vec::new();
    let copied = backup::export(&mut writer, &mut exported).unwrap();
    assert_eq!(copied, u64::try_from(exported.len()).unwrap());
    // In WAL mode VACUUM writes into the WAL after the checkpoint, so the copied
    // main file holds the same rows whether or not an automatic checkpoint ran.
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
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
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
