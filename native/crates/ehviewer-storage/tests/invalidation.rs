//! Room's invalidation tracker driven by DAO and `EhDB` writes on synthetic copies.

use ehviewer_database::schema::{Database, schema, schemas};
use ehviewer_storage::{
    downloads::{self, Download},
    invalidation::{self, Invalidation, SubscribeError, Subscription, observed},
    library::{self, Gallery, Progress, TimeRecord},
    lists::{self, DownloadLabel},
    query::Error,
    suggestions,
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
        "ehviewer-storage-invalidation-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

fn create(database: Database, extra: &str) -> PathBuf {
    let path = database_path();
    let version = schemas(database).last().unwrap().version;
    let connection = Connection::open(&path).unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(extra).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn open(database: Database) -> Writer {
    let path = create(database, "");
    writer::open(&path, database, &platform(JournalMode::WriteAheadLogging)).unwrap()
}

fn gallery(gid: i64, title: &str) -> Gallery {
    Gallery {
        gid,
        token: format!("token{gid}"),
        title: Some(title.to_owned()),
        title_jpn: None,
        thumb_key: None,
        category: 2,
        posted: None,
        uploader: None,
        rating: 4.0,
        simple_tags: None,
        pages: 3,
        simple_language: None,
        favorite_slot: -1,
    }
}

fn hit(subscription: Subscription, tables: &[&str]) -> Invalidation {
    Invalidation {
        subscription,
        tables: tables.iter().map(|table| (*table).to_owned()).collect(),
    }
}

#[test]
fn history_writes_notify_each_subscription_of_its_tables() {
    let mut writer = open(Database::Eh);
    let pages = invalidation::subscribe(&mut writer, observed::HISTORY_PAGES).unwrap();
    let titles = invalidation::subscribe(&mut writer, observed::HISTORY_TITLE_PAGES).unwrap();
    let progress = invalidation::subscribe(&mut writer, observed::PROGRESS_PAGE).unwrap();
    assert!(invalidation::take(&mut writer).is_empty());
    library::put_history(&mut writer, &gallery(1, "a"), 10).unwrap();
    let history = [
        hit(pages, &["HISTORY", "GALLERIES"]),
        hit(titles, &["HISTORY", "GALLERIES", "GALLERIES_FTS"]),
    ];
    assert_eq!(invalidation::take(&mut writer), history);
    assert!(invalidation::take(&mut writer).is_empty());
    library::put_read_progress(&mut writer, &Progress { gid: 1, page: 3 }).unwrap();
    assert_eq!(
        invalidation::take(&mut writer),
        [hit(progress, &["PROGRESS"])]
    );
    // The gallery delete after the history delete cascades into PROGRESS.
    library::clear_history(&mut writer).unwrap();
    let mut cleared = history.to_vec();
    cleared.push(hit(progress, &["PROGRESS"]));
    assert_eq!(invalidation::take(&mut writer), cleared);
}

#[test]
fn unchanged_and_rolled_back_writes_notify_nobody() {
    let mut writer = open(Database::Eh);
    invalidation::subscribe(&mut writer, observed::LOCAL_FAVORITE_PAGES).unwrap();
    library::delete_local_favorite_by_key(&mut writer, 9).unwrap();
    assert_eq!(
        library::upsert_local_favorite(&mut writer, &TimeRecord { gid: 9, time: 1 }),
        Err(Error::Constraint)
    );
    assert!(invalidation::take(&mut writer).is_empty());
}

#[test]
fn label_renames_cascade_to_download_subscribers() {
    let mut writer = open(Database::Eh);
    let label = |name: &str, id| DownloadLabel {
        label: name.to_owned(),
        position: 0,
        id,
    };
    let id = lists::insert_download_label(&mut writer, &label("old", None)).unwrap();
    library::put_gallery(&mut writer, &gallery(2, "b")).unwrap();
    let download = Download {
        gid: 2,
        state: 0,
        legacy: 0,
        time: 1,
        label: Some("old".to_owned()),
    };
    downloads::upsert_download(&mut writer, &download).unwrap();
    let by_label = invalidation::subscribe(&mut writer, observed::DOWNLOADS_BY_LABEL).unwrap();
    let by_artist = invalidation::subscribe(&mut writer, observed::DOWNLOADS_BY_ARTIST).unwrap();
    invalidation::subscribe(&mut writer, observed::LOCAL_FAVORITE_COUNT).unwrap();
    lists::update_download_labels(&mut writer, &[label("new", Some(id))]).unwrap();
    assert_eq!(
        invalidation::take(&mut writer),
        [
            hit(by_label, &["DOWNLOADS", "DOWNLOAD_LABELS"]),
            hit(by_artist, &["DOWNLOADS"]),
        ]
    );
}

#[test]
fn names_resolve_case_insensitively_and_unknown_tables_fail() {
    let mut writer = open(Database::Eh);
    let galleries = invalidation::subscribe(
        &mut writer,
        &["galleries_fts", "Galleries", "galleries_fts"],
    )
    .unwrap();
    assert_eq!(
        invalidation::subscribe(&mut writer, &["FILTER", "NOPE"]),
        Err(SubscribeError::UnknownTable)
    );
    assert_eq!(
        invalidation::subscribe(&mut writer, &["suggestions"]),
        Err(SubscribeError::UnknownTable)
    );
    library::put_gallery(&mut writer, &gallery(3, "c")).unwrap();
    assert_eq!(
        invalidation::take(&mut writer),
        [hit(galleries, &["galleries_fts", "Galleries"])]
    );
    assert_eq!(
        SubscribeError::UnknownTable.to_string(),
        "subscription names a table the database does not have"
    );
    assert_eq!(
        SubscribeError::Unwritable.to_string(),
        "subscription triggers cannot be written"
    );

    let mut search = open(Database::Search);
    let suggestions = invalidation::subscribe(&mut search, &["SUGGESTIONS"]).unwrap();
    assert_eq!(
        invalidation::subscribe(&mut search, &["GALLERIES"]),
        Err(SubscribeError::UnknownTable)
    );
    suggestions::record_search(&mut search, "", 1).unwrap();
    assert!(invalidation::take(&mut search).is_empty());
    suggestions::record_search(&mut search, "query", 1).unwrap();
    assert_eq!(
        invalidation::take(&mut search),
        [hit(suggestions, &["SUGGESTIONS"])]
    );
}

#[test]
fn unsubscribed_observers_drop_pending_changes() {
    let mut writer = open(Database::Eh);
    let gone = invalidation::subscribe(&mut writer, observed::LOCAL_FAVORITE_COUNT).unwrap();
    let kept = invalidation::subscribe(&mut writer, observed::LOCAL_FAVORITE_COUNT).unwrap();
    assert_ne!(gone, kept);
    library::put_local_favorite(&mut writer, &gallery(4, "d"), 5).unwrap();
    invalidation::unsubscribe(&mut writer, gone);
    assert_eq!(
        invalidation::take(&mut writer),
        [hit(kept, &["LOCAL_FAVORITES"])]
    );
}

#[test]
fn opening_drops_a_main_table_named_like_the_modification_log() {
    let path = create(
        Database::Eh,
        "CREATE TABLE room_table_modification_log (table_id INTEGER PRIMARY KEY)",
    );
    let writer = writer::open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap();
    let other = Connection::open(&path).unwrap();
    let main: i64 = other
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'room_table_modification_log'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(main, 0);
    drop(writer);
}
