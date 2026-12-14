//! Room DAO and `EhDB` library writes over synthetic copies of the current `EhDatabase`.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    library::{self, Gallery, Progress, TimeRecord},
    paging::{self, GalleryList, Load},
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

fn database_path() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-library-writes-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

fn open(database: Database, version: u32) -> Writer {
    let path = database_path();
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

fn gallery(gid: i64, title: &str) -> Gallery {
    Gallery {
        gid,
        token: format!("token{gid}"),
        title: Some(title.to_owned()),
        title_jpn: None,
        thumb_key: Some(format!("thumb{gid}")),
        category: 4,
        posted: Some("2026-12-12 00:00".to_owned()),
        uploader: None,
        rating: 4.3,
        simple_tags: Some(vec!["f:a".to_owned(), String::new(), "m:b".to_owned()]),
        pages: 12,
        simple_language: None,
        favorite_slot: -1,
    }
}

fn record(gid: i64, time: i64) -> TimeRecord {
    TimeRecord { gid, time }
}

fn pairs(records: Vec<TimeRecord>) -> Vec<(i64, i64)> {
    records
        .into_iter()
        .map(|record| (record.gid, record.time))
        .collect()
}

fn gids(writer: &Writer) -> Vec<i64> {
    let mut gids: Vec<_> = library::galleries(writer)
        .unwrap()
        .into_iter()
        .map(|gallery| gallery.gid)
        .collect();
    gids.sort_unstable();
    gids
}

fn titled_history(writer: &Writer, title: &str) -> Vec<i64> {
    let load = Load::Refresh {
        key: None,
        load_size: 10,
    };
    paging::initial_load(writer, GalleryList::History, Some(title), load)
        .unwrap()
        .page
        .data
        .into_iter()
        .map(|gallery| gallery.gid)
        .collect()
}

#[test]
fn gallery_upsert_binds_like_room_and_keeps_full_text_in_sync() {
    let mut writer = current();
    let first = gallery(1, "alpha");
    library::put_gallery(&mut writer, &first).unwrap();
    assert_eq!(library::gallery(&writer, 1).unwrap().unwrap(), first);
    library::put_history(&mut writer, &first, 10).unwrap();
    assert_eq!(titled_history(&writer, "alpha"), [1]);
    // The existing GID takes Room's update path, which the FTS triggers follow.
    let renamed = Gallery {
        title: Some("beta".to_owned()),
        simple_tags: None,
        rating: f32::MIN_POSITIVE,
        ..first
    };
    library::put_gallery(&mut writer, &renamed).unwrap();
    assert_eq!(library::gallery(&writer, 1).unwrap().unwrap(), renamed);
    assert_eq!(titled_history(&writer, "alpha"), [0_i64; 0]);
    assert_eq!(titled_history(&writer, "beta"), [1]);
    // NaN binds as NULL, which RATING's NOT NULL rejects.
    let invalid = Gallery {
        rating: f32::NAN,
        ..gallery(2, "nan")
    };
    assert_eq!(
        library::put_gallery(&mut writer, &invalid),
        Err(Error::Constraint)
    );
    assert_eq!(gids(&writer), [1]);
}

#[test]
fn gallery_inserts_updates_and_deletes_follow_the_generated_statements() {
    let mut writer = current();
    library::insert_or_ignore_galleries(&mut writer, &[gallery(1, "one"), gallery(2, "two")])
        .unwrap();
    library::insert_or_ignore_galleries(&mut writer, &[gallery(2, "ignored"), gallery(3, "three")])
        .unwrap();
    assert_eq!(gids(&writer), [1, 2, 3]);
    assert_eq!(
        library::gallery(&writer, 2)
            .unwrap()
            .unwrap()
            .title
            .as_deref(),
        Some("two")
    );
    library::update_galleries(&mut writer, &[gallery(2, "second"), gallery(9, "missing")]).unwrap();
    library::update_gallery(&mut writer, &gallery(3, "third")).unwrap();
    assert_eq!(
        library::gallery(&writer, 2)
            .unwrap()
            .unwrap()
            .title
            .as_deref(),
        Some("second")
    );
    assert_eq!(gids(&writer), [1, 2, 3]);
    library::update_favorite_slot(&mut writer, 3, 7).unwrap();
    library::update_favorite_slot(&mut writer, 9, 7).unwrap();
    let third = library::gallery(&writer, 3).unwrap().unwrap();
    assert_eq!(
        (third.favorite_slot, third.title.as_deref()),
        (7, Some("third"))
    );
    library::upsert_history(&mut writer, &record(1, 5)).unwrap();
    assert_eq!(
        library::delete_gallery(&mut writer, &gallery(1, "")),
        Err(Error::Constraint)
    );
    assert_eq!(
        library::delete_gallery_by_key(&mut writer, 1),
        Err(Error::Constraint)
    );
    library::delete_gallery(&mut writer, &gallery(2, "")).unwrap();
    library::delete_gallery_by_key(&mut writer, 3).unwrap();
    assert_eq!(gids(&writer), [1]);
}

#[test]
fn history_operations_keep_referenced_galleries_like_ehdb() {
    let mut writer = current();
    assert_eq!(
        library::upsert_history(&mut writer, &record(1, 1)),
        Err(Error::Constraint)
    );
    for gid in 1..=3 {
        library::put_history(&mut writer, &gallery(gid, "g"), gid * 10).unwrap();
    }
    library::put_history(&mut writer, &gallery(1, "g"), 40).unwrap();
    library::insert_or_ignore_history(&mut writer, &[record(2, 99)]).unwrap();
    assert_eq!(
        library::insert_or_ignore_history(&mut writer, &[record(9, 99)]),
        Err(Error::Constraint)
    );
    assert_eq!(
        pairs(library::history(&writer).unwrap()),
        [(2, 20), (3, 30), (1, 40)]
    );
    // Gallery 2 is also a local favorite, so deleteGalleryInfo keeps it.
    library::upsert_local_favorite(&mut writer, &record(2, 1)).unwrap();
    library::put_read_progress(&mut writer, &Progress { gid: 3, page: 5 }).unwrap();
    library::delete_history(&mut writer, 2).unwrap();
    assert_eq!(gids(&writer), [1, 2, 3]);
    library::delete_history_by_key(&mut writer, 1).unwrap();
    library::insert_or_ignore_history(&mut writer, &[record(2, 50)]).unwrap();
    library::clear_history(&mut writer).unwrap();
    assert!(library::history(&writer).unwrap().is_empty());
    // Gallery 3 and its cascading progress go; 1 had no history left, 2 stays a favorite.
    assert_eq!(gids(&writer), [1, 2]);
    assert!(library::progress(&writer).unwrap().is_empty());
    library::put_history(&mut writer, &gallery(4, "g"), 1).unwrap();
    library::delete_all_history(&mut writer).unwrap();
    assert_eq!(gids(&writer), [1, 2, 4]);
}

#[test]
fn local_favorites_and_progress_follow_ehdb() {
    let mut writer = current();
    let mut clock = 100;
    library::put_local_favorites(&mut writer, &[gallery(1, "a"), gallery(2, "b")], || {
        clock += 1;
        clock
    })
    .unwrap();
    library::put_local_favorite(&mut writer, &gallery(3, "c"), 50).unwrap();
    library::put_local_favorite(&mut writer, &gallery(1, "a"), 200).unwrap();
    library::insert_or_ignore_local_favorites(&mut writer, &[record(2, 0)]).unwrap();
    assert_eq!(
        pairs(library::local_favorites(&writer).unwrap()),
        [(3, 50), (2, 102), (1, 200)]
    );
    assert_eq!(
        library::put_local_favorites(
            &mut writer,
            &[
                gallery(4, "d"),
                Gallery {
                    rating: f32::NAN,
                    ..gallery(5, "e")
                }
            ],
            || 0
        ),
        Err(Error::Constraint)
    );
    assert!(library::is_local_favorite(&writer, 4).unwrap());
    library::put_history(&mut writer, &gallery(2, "b"), 1).unwrap();
    library::remove_local_favorites(&mut writer, &[1, 2]).unwrap();
    library::delete_local_favorite_by_key(&mut writer, 3).unwrap();
    assert_eq!(pairs(library::local_favorites(&writer).unwrap()), [(4, 0)]);
    assert_eq!(gids(&writer), [2, 3, 4]);
    library::remove_local_favorite(&mut writer, 4).unwrap();
    assert_eq!(gids(&writer), [2, 3]);

    library::put_read_progress(&mut writer, &Progress { gid: 2, page: 1 }).unwrap();
    library::put_read_progress(&mut writer, &Progress { gid: 2, page: 8 }).unwrap();
    assert_eq!(
        library::put_read_progress(&mut writer, &Progress { gid: 9, page: 1 }),
        Err(Error::Constraint)
    );
    library::insert_or_ignore_progress(
        &mut writer,
        &[Progress { gid: 2, page: 0 }, Progress { gid: 3, page: 4 }],
    )
    .unwrap();
    assert_eq!(library::progress_page(&writer, 2), Ok(8));
    assert_eq!(library::progress_page(&writer, 3), Ok(4));
    library::clear_progress(&mut writer).unwrap();
    assert!(library::progress(&writer).unwrap().is_empty());
}

#[test]
fn library_writes_require_the_current_eh_database() {
    let mut writer = open(Database::Search, 2);
    let unsupported = Err(Error::UnsupportedSchema);
    assert_eq!(
        library::put_gallery(&mut writer, &gallery(1, "x")),
        unsupported
    );
    assert_eq!(
        library::update_favorite_slot(&mut writer, 1, 0),
        unsupported
    );
    assert_eq!(
        library::put_history(&mut writer, &gallery(1, "x"), 0),
        unsupported
    );
    assert_eq!(library::delete_history(&mut writer, 1), unsupported);
    assert_eq!(library::clear_history(&mut writer), unsupported);
    assert_eq!(
        library::put_local_favorite(&mut writer, &gallery(1, "x"), 0),
        unsupported
    );
    assert_eq!(library::remove_local_favorite(&mut writer, 1), unsupported);
    assert_eq!(library::clear_progress(&mut writer), unsupported);
}
