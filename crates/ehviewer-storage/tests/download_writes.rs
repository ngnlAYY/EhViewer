//! Room DAO and `EhDB` download writes over synthetic copies of the current `EhDatabase`.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    downloads::{self, Artist, Dirname, Download, DownloadInfo},
    library::{self, Gallery},
    lists::{self, DownloadLabel},
    query::Error,
    writer::{self, JournalMode, Platform, Writer},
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

fn open(database: Database, version: u32) -> Writer {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-download-writes-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    let path: PathBuf = directory.join("copy.db");
    let connection = Connection::open(&path).unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    drop(connection);
    writer::open(&path, database, &platform(JournalMode::WriteAheadLogging)).unwrap()
}

fn current() -> Writer {
    open(Database::Eh, 25)
}

fn gallery(gid: i64) -> Gallery {
    Gallery {
        gid,
        token: format!("token{gid}"),
        title: Some(format!("title{gid}")),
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
    }
}

fn download(gid: i64, state: i32, time: i64, label: Option<&str>) -> Download {
    Download {
        gid,
        state,
        legacy: 0,
        time,
        label: label.map(str::to_owned),
    }
}

fn info(gid: i64, state: i32, time: i64, label: Option<&str>) -> DownloadInfo {
    DownloadInfo {
        gallery: gallery(gid),
        dirname: None,
        artists: Vec::new(),
        download: download(gid, state, time, label),
    }
}

fn artist(gid: i64, name: &str) -> Artist {
    Artist {
        gid,
        artist: name.to_owned(),
    }
}

fn rows(writer: &Writer) -> Vec<(i64, i32, Option<String>)> {
    downloads::downloads(writer)
        .unwrap()
        .into_iter()
        .map(|download| (download.gid, download.state, download.label))
        .collect()
}

fn artists(writer: &Writer) -> Vec<(i64, Vec<String>)> {
    downloads::download_infos(writer)
        .unwrap()
        .into_iter()
        .map(|info| (info.download.gid, info.artists))
        .collect()
}

#[test]
fn put_download_info_upserts_and_follows_the_label_foreign_key() {
    let mut writer = current();
    lists::add_download_label(
        &mut writer,
        &DownloadLabel {
            label: "work".to_owned(),
            position: 0,
            id: None,
        },
    )
    .unwrap();
    downloads::put_download_info(&mut writer, &info(1, 1, 10, Some("work"))).unwrap();
    downloads::put_download_info(&mut writer, &info(1, 3, 10, Some("work"))).unwrap();
    downloads::put_download_info(&mut writer, &info(2, 0, 20, None)).unwrap();
    assert_eq!(
        rows(&writer),
        [(1, 3, Some("work".to_owned())), (2, 0, None)]
    );
    // An unknown label fails the download after the gallery was already written.
    assert_eq!(
        downloads::put_download_info(&mut writer, &info(3, 0, 30, Some("missing"))),
        Err(Error::Constraint)
    );
    assert!(library::gallery(&writer, 3).unwrap().is_some());
    assert_eq!(rows(&writer).len(), 2);
    // ON UPDATE CASCADE and ON DELETE SET NULL follow label writes.
    let stored = lists::download_labels(&writer).unwrap().remove(0);
    lists::update_download_labels(
        &mut writer,
        &[DownloadLabel {
            label: "renamed".to_owned(),
            ..stored.clone()
        }],
    )
    .unwrap();
    assert_eq!(rows(&writer)[0], (1, 3, Some("renamed".to_owned())));
    lists::remove_download_label(&mut writer, &stored).unwrap();
    assert_eq!(rows(&writer)[0], (1, 3, None));
}

#[test]
fn download_dao_writes_bind_like_the_generated_adapters() {
    let mut writer = current();
    library::insert_or_ignore_galleries(&mut writer, &[gallery(1), gallery(2), gallery(3)])
        .unwrap();
    downloads::insert_downloads(
        &mut writer,
        &[download(1, 1, 10, None), download(2, 2, 20, None)],
    )
    .unwrap();
    assert_eq!(
        downloads::insert_downloads(
            &mut writer,
            &[download(3, 0, 30, None), download(1, 0, 40, None)]
        ),
        Err(Error::Constraint)
    );
    assert_eq!(
        downloads::insert_downloads(&mut writer, &[download(9, 0, 30, None)]),
        Err(Error::Constraint)
    );
    assert_eq!(
        downloads::upsert_download(&mut writer, &download(9, 0, 30, None)),
        Err(Error::Constraint)
    );
    downloads::update_downloads(
        &mut writer,
        &[
            Download {
                legacy: 7,
                ..download(2, 4, 5, None)
            },
            download(8, 0, 0, None),
        ],
    )
    .unwrap();
    let stored = downloads::downloads(&writer).unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|d| (d.gid, d.state, d.legacy, d.time))
            .collect::<Vec<_>>(),
        [(2, 4, 7, 5), (1, 1, 0, 10)]
    );
    downloads::insert_downloads(&mut writer, &[download(3, 0, 30, None)]).unwrap();
    downloads::insert_or_ignore_artists(
        &mut writer,
        &[
            artist(1, "a"),
            artist(1, "b"),
            artist(1, "a"),
            artist(3, "c"),
        ],
    )
    .unwrap();
    assert_eq!(
        downloads::insert_or_ignore_artists(&mut writer, &[artist(9, "x")]),
        Err(Error::Constraint)
    );
    downloads::delete_downloads(
        &mut writer,
        &[download(1, 0, 0, None), download(7, 0, 0, None)],
    )
    .unwrap();
    downloads::delete_download(&mut writer, &download(2, 0, 0, None)).unwrap();
    // Artists cascade with their download; galleries stay for the DAO calls.
    assert_eq!(artists(&writer), [(3, vec!["c".to_owned()])]);
    assert_eq!(library::galleries(&writer).unwrap().len(), 3);
}

#[test]
fn ehdb_download_operations_keep_their_call_sequence() {
    let mut writer = current();
    for gid in 1..=3 {
        downloads::put_download_info(&mut writer, &info(gid, 0, gid, None)).unwrap();
    }
    downloads::put_download_artists(&mut writer, 1, &[artist(1, "old")]).unwrap();
    downloads::put_download_artists(&mut writer, 1, &[artist(1, "x"), artist(2, "y")]).unwrap();
    downloads::put_download_artists(&mut writer, 1, &[]).unwrap();
    assert_eq!(
        artists(&writer),
        [
            (3, Vec::new()),
            (2, vec!["y".to_owned()]),
            (1, vec!["x".to_owned()])
        ]
    );
    // A failed insert keeps the delete before it.
    assert_eq!(
        downloads::put_download_artists(&mut writer, 2, &[artist(9, "z")]),
        Err(Error::Constraint)
    );
    downloads::delete_artists_by_gid(&mut writer, 1).unwrap();
    assert!(artists(&writer).iter().all(|(_, names)| names.is_empty()));

    library::put_history(&mut writer, &gallery(2), 1).unwrap();
    downloads::remove_download_info(&mut writer, &info(1, 0, 0, None)).unwrap();
    downloads::remove_download_infos(&mut writer, &[info(2, 0, 0, None), info(3, 0, 0, None)])
        .unwrap();
    assert!(rows(&writer).is_empty());
    // Gallery 2 is still in history, so deleteGalleryInfo keeps it.
    let galleries: Vec<_> = library::galleries(&writer)
        .unwrap()
        .into_iter()
        .map(|g| g.gid)
        .collect();
    assert_eq!(galleries, [2]);

    downloads::put_dirname(
        &mut writer,
        &Dirname {
            gid: 5,
            dirname: "a".to_owned(),
        },
    )
    .unwrap();
    downloads::put_dirname(
        &mut writer,
        &Dirname {
            gid: 5,
            dirname: "b".to_owned(),
        },
    )
    .unwrap();
    downloads::insert_or_ignore_dirnames(
        &mut writer,
        &[
            Dirname {
                gid: 5,
                dirname: "ignored".to_owned(),
            },
            Dirname {
                gid: 6,
                dirname: "c".to_owned(),
            },
        ],
    )
    .unwrap();
    let names = |writer: &Writer| -> Vec<(i64, String)> {
        downloads::dirnames(writer)
            .unwrap()
            .into_iter()
            .map(|d| (d.gid, d.dirname))
            .collect()
    };
    assert_eq!(names(&writer), [(5, "b".to_owned()), (6, "c".to_owned())]);
    downloads::remove_dirname(&mut writer, 5).unwrap();
    assert_eq!(names(&writer), [(6, "c".to_owned())]);
    assert_eq!(format!("{:?}", artist(1, "private")), "Artist([redacted])");
}

#[test]
fn download_writes_require_the_current_eh_database() {
    let mut writer = open(Database::Search, 2);
    let unsupported = Err(Error::UnsupportedSchema);
    assert_eq!(
        downloads::put_download_info(&mut writer, &info(1, 0, 0, None)),
        unsupported
    );
    assert_eq!(
        downloads::remove_download_info(&mut writer, &info(1, 0, 0, None)),
        unsupported
    );
    assert_eq!(
        downloads::put_download_artists(&mut writer, 1, &[artist(1, "a")]),
        unsupported
    );
    assert_eq!(
        downloads::put_dirname(
            &mut writer,
            &Dirname {
                gid: 1,
                dirname: "a".to_owned()
            }
        ),
        unsupported
    );
    assert_eq!(downloads::remove_dirname(&mut writer, 1), unsupported);
}
