//! Download writes over synthetic copies of the current `EhDatabase`.

use super::support::{self, open_writer};
use ehviewer_database::schema::Database;
use ehviewer_storage::{
    downloads::{self, Artist, Dirname, Download, DownloadInfo},
    library::{self, Gallery},
    lists::{self, DownloadLabel},
    query::Error,
    writer::{JournalMode, Writer},
};

fn open(database: Database, version: u32) -> Writer {
    open_writer(database, version, JournalMode::WriteAheadLogging)
}

fn current() -> Writer {
    open(Database::Eh, 25)
}

fn gallery(gid: i64) -> Gallery {
    Gallery {
        token: format!("token{gid}"),
        title: Some(format!("title{gid}")),
        category: 1,
        rating: 2.5,
        pages: 3,
        favorite_slot: -2,
        ..support::gallery(gid)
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
fn only_the_writes_of_a_download_change_its_page_count() {
    let mut writer = current();
    let shown = |gid, pages| Gallery {
        pages,
        ..gallery(gid)
    };
    let stored = |writer: &Writer, gid| library::gallery(writer, gid).unwrap().unwrap().pages;
    // Gallery 1 is downloaded, gallery 2 is not, and the download of gallery 3
    // does not know its count.
    downloads::put_download_info_keeping_favorite(&mut writer, &info(1, 3, 10, None)).unwrap();
    library::put_gallery(&mut writer, &gallery(2)).unwrap();
    let unknown = DownloadInfo {
        gallery: shown(3, 0),
        ..info(3, 0, 30, None)
    };
    downloads::put_download_info_keeping_favorite(&mut writer, &unknown).unwrap();

    for gid in [1, 2, 3] {
        library::put_history(&mut writer, &shown(gid, 5), gid).unwrap();
    }
    assert_eq!([1, 2, 3].map(|gid| stored(&writer, gid)), [3, 5, 5]);
    library::put_local_favorite(&mut writer, &shown(1, 6), 1).unwrap();
    library::put_gallery(&mut writer, &shown(1, 7)).unwrap();
    library::update_gallery(&mut writer, &shown(1, 8)).unwrap();
    library::update_galleries(&mut writer, &[shown(1, 9)]).unwrap();
    assert_eq!(stored(&writer, 1), 3);

    library::update_galleries_keeping_favorite(&mut writer, &[shown(1, 10)]).unwrap();
    assert_eq!(stored(&writer, 1), 10);
    library::put_gallery_keeping_favorite(&mut writer, &shown(1, 11)).unwrap();
    assert_eq!(stored(&writer, 1), 11);
}

#[test]
fn put_download_info_keeping_favorite_upserts_and_follows_the_label_foreign_key() {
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
    downloads::put_download_info_keeping_favorite(&mut writer, &info(1, 1, 10, Some("work")))
        .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &info(1, 3, 10, Some("work")))
        .unwrap();
    downloads::put_download_info_keeping_favorite(&mut writer, &info(2, 0, 20, None)).unwrap();
    assert_eq!(
        rows(&writer),
        [(1, 3, Some("work".to_owned())), (2, 0, None)]
    );
    // An unknown label fails the download after the gallery was already written.
    assert_eq!(
        downloads::put_download_info_keeping_favorite(
            &mut writer,
            &info(3, 0, 30, Some("missing"))
        ),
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
fn download_writes_bind_every_column() {
    let mut writer = current();
    library::insert_or_ignore_galleries(&mut writer, &[gallery(1), gallery(2), gallery(3)])
        .unwrap();
    for row in [download(1, 1, 10, None), download(2, 2, 20, None)] {
        downloads::upsert_download(&mut writer, &row).unwrap();
    }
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
    downloads::upsert_download(&mut writer, &download(3, 0, 30, None)).unwrap();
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
    downloads::remove_download_infos(
        &mut writer,
        &[
            info(1, 0, 0, None),
            info(2, 0, 0, None),
            info(7, 0, 0, None),
        ],
    )
    .unwrap();
    // Artists cascade with their download; unreferenced galleries go too.
    assert_eq!(artists(&writer), [(3, vec!["c".to_owned()])]);
    assert_eq!(library::galleries(&writer).unwrap().len(), 1);
}

#[test]
fn download_operations_keep_their_step_sequence() {
    let mut writer = current();
    for gid in 1..=3 {
        downloads::put_download_info_keeping_favorite(&mut writer, &info(gid, 0, gid, None))
            .unwrap();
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
    downloads::remove_download_infos(
        &mut writer,
        &[
            info(1, 0, 0, None),
            info(2, 0, 0, None),
            info(3, 0, 0, None),
        ],
    )
    .unwrap();
    assert_eq!(rows(&writer), [] as [_; 0]);
    // Gallery 2 is still in history, so the gallery delete keeps it.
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
        downloads::put_download_info_keeping_favorite(&mut writer, &info(1, 0, 0, None)),
        unsupported
    );
    assert_eq!(
        downloads::remove_download_infos(&mut writer, &[info(1, 0, 0, None)]),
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
