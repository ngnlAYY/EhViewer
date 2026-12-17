use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::downloads::{self, Download, DownloadInfo};
use ehviewer_storage::library::Gallery;
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use rusqlite::Connection;

use super::DatabaseRecords;
use crate::documents::{DownloadRecords, locked};

/// A current `EhDatabase` copy in a temporary directory.
fn open(directory: &std::path::Path) -> Writer {
    let path = directory.join("eh.db");
    let connection = Connection::open(&path).unwrap();
    for statement in schema(Database::Eh, 25).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.pragma_update(None, "user_version", 25).unwrap();
    drop(connection);
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    writer::open(&path, Database::Eh, &platform).unwrap()
}

fn info(gid: i64) -> DownloadInfo {
    DownloadInfo {
        gallery: Gallery {
            gid,
            token: "token".to_owned(),
            title: Some("title".to_owned()),
            title_jpn: None,
            thumb_key: None,
            category: 1,
            posted: None,
            uploader: None,
            rating: 2.5,
            simple_tags: None,
            pages: 3,
            simple_language: None,
            favorite_slot: -2,
        },
        dirname: None,
        artists: Vec::new(),
        download: Download {
            gid,
            state: 0,
            legacy: 0,
            time: 1,
            label: None,
        },
    }
}

#[test]
fn directory_names_are_stored_and_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let mut writer = open(temp.path());
    downloads::put_download_info(&mut writer, &info(1)).unwrap();
    let records = DatabaseRecords::new(writer);
    assert_eq!(records.dirname(1).unwrap(), None);
    records.put_dirname(1, "1-first").unwrap();
    assert_eq!(records.dirname(1).unwrap().as_deref(), Some("1-first"));
    records.put_dirname(1, "1-second").unwrap();
    assert_eq!(records.dirname(1).unwrap().as_deref(), Some("1-second"));
    let stored = downloads::download_infos(&locked(&records.writer)).unwrap();
    assert_eq!(stored[0].dirname.as_deref(), Some("1-second"));
}

#[test]
fn artists_replace_the_stored_ones_unless_empty() {
    let temp = tempfile::tempdir().unwrap();
    let mut writer = open(temp.path());
    downloads::put_download_info(&mut writer, &info(1)).unwrap();
    let records = DatabaseRecords::new(writer);
    let artists = |records: &DatabaseRecords| {
        let mut list = downloads::download_infos(&locked(&records.writer)).unwrap()[0]
            .artists
            .clone();
        list.sort();
        list
    };
    records
        .put_artists(1, &["b".to_owned(), "a".to_owned()])
        .unwrap();
    assert_eq!(artists(&records), ["a", "b"]);
    records.put_artists(1, &["c".to_owned()]).unwrap();
    assert_eq!(artists(&records), ["c"]);
    records.put_artists(1, &[]).unwrap();
    assert_eq!(artists(&records), ["c"]);
}

#[test]
fn artists_of_a_gallery_without_a_download_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let records = DatabaseRecords::new(open(temp.path()));
    assert!(records.put_artists(9, &["a".to_owned()]).is_err());
}
