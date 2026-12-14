//! Room DAO and `EhDB` list writes over synthetic copies of the current `EhDatabase`.

use ehviewer_database::schema::{Database, schema, schemas};
use ehviewer_storage::{
    inspection,
    lists::{self, DownloadLabel, Filter, FilterMode, QuickSearch},
    query::Error,
    writer::{self, JournalMode, OpenError, Platform, Writer},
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
        "ehviewer-storage-list-writes-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// Original DDL of `version` plus caller rows.
fn copy_with(database: Database, version: u32, rows: &str) -> PathBuf {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(rows).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn current(rows: &str) -> Writer {
    let path = copy_with(Database::Eh, 25, rows);
    writer::open(
        &path,
        Database::Eh,
        &platform(JournalMode::WriteAheadLogging),
    )
    .unwrap()
}

fn quick(id: Option<i64>, name: &str, position: i32) -> QuickSearch {
    QuickSearch {
        id,
        name: name.to_owned(),
        mode: 1,
        category: 2,
        keyword: Some(format!("{name}-keyword")),
        advance_search: 3,
        min_rating: 4,
        page_from: 5,
        page_to: 6,
        position,
    }
}

fn filter(id: Option<i64>, mode: FilterMode, text: &str, enable: bool) -> Filter {
    Filter {
        mode,
        text: text.to_owned(),
        enable,
        id,
    }
}

fn label(id: Option<i64>, name: &str, position: i32) -> DownloadLabel {
    DownloadLabel {
        label: name.to_owned(),
        position,
        id,
    }
}

fn names(writer: &Writer) -> Vec<(Option<i64>, String, i32)> {
    lists::quick_searches(writer)
        .unwrap()
        .into_iter()
        .map(|search| (search.id, search.name, search.position))
        .collect()
}

fn labels(writer: &Writer) -> Vec<(Option<i64>, String, i32)> {
    lists::download_labels(writer)
        .unwrap()
        .into_iter()
        .map(|label| (label.id, label.label, label.position))
        .collect()
}

fn owned(rows: &[(i64, &str, i32)]) -> Vec<(Option<i64>, String, i32)> {
    rows.iter()
        .map(|&(id, name, position)| (Some(id), name.to_owned(), position))
        .collect()
}

#[test]
fn open_accepts_only_writable_current_copies() {
    let writer = current("");
    assert_eq!(writer.schema().version, 25);
    assert_eq!(format!("{writer:?}"), "Writer([redacted])");
    let search = copy_with(Database::Search, 2, "");
    assert!(writer::open(&search, Database::Search, &platform(JournalMode::Truncate)).is_ok());
    let missing = database_path();
    assert_eq!(
        writer::open(&missing, Database::Eh, &platform(JournalMode::Truncate)).unwrap_err(),
        OpenError::Open
    );
    assert!(!missing.exists());
    let garbage = database_path();
    fs::write(&garbage, vec![0x5a; 4096]).unwrap();
    assert_eq!(
        writer::open(&garbage, Database::Eh, &platform(JournalMode::Truncate)).unwrap_err(),
        OpenError::Inspection(inspection::Error::Unreadable)
    );
    // Room finds no migration from SearchDatabase's version 2 to 25.
    assert_eq!(
        writer::open(&search, Database::Eh, &platform(JournalMode::Truncate)).unwrap_err(),
        OpenError::NoMigrationPath
    );
    let previous = schemas(Database::Eh).iter().rev().nth(1).unwrap().version;
    let older = copy_with(Database::Eh, previous, "");
    let migrated = writer::open(&older, Database::Eh, &platform(JournalMode::Truncate)).unwrap();
    assert!(std::ptr::eq(
        migrated.schema(),
        schemas(Database::Eh).last().unwrap()
    ));
    let locked = copy_with(Database::Eh, 25, "");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions).unwrap();
    assert_eq!(
        writer::open(&locked, Database::Eh, &platform(JournalMode::Truncate)).unwrap_err(),
        OpenError::ReadOnly
    );
    let messages: Vec<_> = [
        OpenError::Open,
        OpenError::Inspection(inspection::Error::Unreadable),
        OpenError::NoMigrationPath,
        OpenError::ReadOnly,
        OpenError::Configure,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert!(messages.iter().all(|message| !message.contains('/')));
    assert_eq!(messages[1], inspection::Error::Unreadable.to_string());
    let source: &dyn std::error::Error = &OpenError::Configure;
    assert!(source.source().is_none());
}

#[test]
fn journal_switch_waits_for_other_writers_then_fails_to_configure() {
    let path = copy_with(Database::Eh, 25, "");
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        writer::open(
            &path,
            Database::Eh,
            &platform(JournalMode::WriteAheadLogging)
        )
        .unwrap_err(),
        OpenError::Configure
    );
    other.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn quick_search_writes_bind_like_the_generated_adapters() {
    let mut writer = current("");
    let first = quick(None, "first", 0);
    assert_eq!(lists::insert_quick_search(&mut writer, &first), Ok(1));
    assert_eq!(
        lists::insert_quick_search(&mut writer, &quick(Some(9), "ninth", 1)),
        Ok(9)
    );
    assert_eq!(
        lists::insert_quick_search(&mut writer, &quick(Some(9), "again", 2)),
        Err(Error::Constraint)
    );
    // A list insert is one transaction: the colliding second row undoes the first.
    assert_eq!(
        lists::insert_quick_searches(
            &mut writer,
            &[quick(Some(20), "twenty", 2), quick(Some(1), "collides", 3)]
        ),
        Err(Error::Constraint)
    );
    lists::insert_quick_searches(
        &mut writer,
        &[quick(Some(20), "twenty", 2), quick(None, "next", 3)],
    )
    .unwrap();
    assert_eq!(
        names(&writer),
        owned(&[
            (1, "first", 0),
            (9, "ninth", 1),
            (20, "twenty", 2),
            (21, "next", 3)
        ])
    );
    let stored = lists::quick_searches(&writer).unwrap();
    assert_eq!(
        stored[0],
        QuickSearch {
            id: Some(1),
            ..first
        }
    );
    lists::update_quick_searches(
        &mut writer,
        &[
            quick(Some(9), "renamed", 3),
            quick(Some(21), "moved", 1),
            quick(None, "ghost", 0),
        ],
    )
    .unwrap();
    assert_eq!(
        names(&writer),
        owned(&[
            (1, "first", 0),
            (21, "moved", 1),
            (20, "twenty", 2),
            (9, "renamed", 3)
        ])
    );
    lists::delete_quick_search(&mut writer, &quick(None, "first", 0)).unwrap();
    lists::remove_quick_search(&mut writer, &quick(Some(21), "moved", 1)).unwrap();
    assert_eq!(
        names(&writer),
        owned(&[(1, "first", 0), (20, "twenty", 1), (9, "renamed", 2)])
    );
    lists::fill_quick_search_positions(&mut writer, -1).unwrap();
    assert_eq!(
        names(&writer),
        owned(&[(1, "first", -1), (20, "twenty", 0), (9, "renamed", 1)])
    );
}

#[test]
fn filter_writes_and_add_filter_follow_ehdb() {
    let mut writer = current("INSERT INTO FILTER (MODE,TEXT,ENABLE,_id) VALUES (2,'tag',1,5);");
    assert_eq!(
        lists::add_filter(&mut writer, &filter(Some(1), FilterMode::Tag, "tag", false)),
        Ok(None)
    );
    let added = lists::add_filter(
        &mut writer,
        &filter(Some(5), FilterMode::Uploader, "tag", true),
    )
    .unwrap()
    .unwrap();
    assert_eq!(added, filter(Some(6), FilterMode::Uploader, "tag", true));
    assert_eq!(
        lists::insert_filter(&mut writer, &filter(Some(5), FilterMode::Title, "x", true)),
        Err(Error::Constraint)
    );
    lists::insert_filters(
        &mut writer,
        &[
            filter(None, FilterMode::Comment, "comment", true),
            filter(Some(40), FilterMode::Commenter, "someone", false),
        ],
    )
    .unwrap();
    assert_eq!(
        lists::insert_filter(
            &mut writer,
            &filter(None, FilterMode::TagNamespace, "ns", true)
        ),
        Ok(41)
    );
    lists::update_filter(
        &mut writer,
        &filter(Some(7), FilterMode::Title, "renamed", false),
    )
    .unwrap();
    lists::delete_filter(&mut writer, &filter(Some(40), FilterMode::Title, "", true)).unwrap();
    lists::delete_filter(&mut writer, &filter(None, FilterMode::Title, "", true)).unwrap();
    let rows: Vec<_> = lists::filters(&writer)
        .unwrap()
        .into_iter()
        .map(|filter| (filter.id, filter.mode, filter.text, filter.enable))
        .collect();
    assert_eq!(
        rows,
        [
            (Some(5), FilterMode::Tag, "tag", true),
            (Some(6), FilterMode::Uploader, "tag", true),
            (Some(7), FilterMode::Title, "renamed", false),
            (Some(41), FilterMode::TagNamespace, "ns", true),
        ]
        .map(|(id, mode, text, enable)| (id, mode, text.to_owned(), enable))
    );
    // A stored row Room cannot map makes `load` throw; `runCatching` inserts anyway.
    let mut corrupt = current("INSERT INTO FILTER (MODE,TEXT,ENABLE,_id) VALUES (9,'odd',1,3);");
    assert_eq!(
        lists::add_filter(&mut corrupt, &filter(None, FilterMode::Title, "odd", true)),
        Ok(Some(filter(Some(4), FilterMode::Title, "odd", true)))
    );
}

#[test]
fn download_label_writes_keep_the_unique_label_index() {
    let mut writer = current("");
    let first = lists::add_download_label(&mut writer, &label(Some(30), "first", 0)).unwrap();
    assert_eq!(first, label(Some(1), "first", 0));
    assert_eq!(
        lists::insert_download_label(&mut writer, &label(None, "first", 1)),
        Err(Error::Constraint)
    );
    assert_eq!(
        lists::add_download_label(&mut writer, &label(None, "first", 1)),
        Err(Error::Constraint)
    );
    assert_eq!(
        lists::insert_download_labels(
            &mut writer,
            &[label(None, "second", 1), label(None, "second", 2)]
        ),
        Err(Error::Constraint)
    );
    lists::insert_download_labels(
        &mut writer,
        &[label(None, "second", 1), label(Some(10), "third", 2)],
    )
    .unwrap();
    assert_eq!(
        lists::insert_download_label(&mut writer, &label(None, "fourth", 3)),
        Ok(11)
    );
    assert_eq!(
        lists::update_download_labels(
            &mut writer,
            &[label(Some(10), "renamed", 2), label(Some(11), "first", 3)]
        ),
        Err(Error::Constraint)
    );
    lists::update_download_labels(
        &mut writer,
        &[
            label(Some(10), "renamed", 2),
            label(Some(2), "second", 3),
            label(Some(11), "fourth", 1),
        ],
    )
    .unwrap();
    assert_eq!(
        labels(&writer),
        owned(&[
            (1, "first", 0),
            (11, "fourth", 1),
            (10, "renamed", 2),
            (2, "second", 3)
        ])
    );
    lists::delete_download_label(&mut writer, &label(None, "first", 0)).unwrap();
    lists::remove_download_label(&mut writer, &label(Some(11), "fourth", 1)).unwrap();
    lists::fill_download_label_positions(&mut writer, 0).unwrap();
    assert_eq!(
        labels(&writer),
        owned(&[(1, "first", 0), (10, "renamed", 0), (2, "second", 1)])
    );
}

#[test]
fn list_writes_require_the_current_eh_database() {
    let search = copy_with(Database::Search, 2, "");
    let mut writer =
        writer::open(&search, Database::Search, &platform(JournalMode::Truncate)).unwrap();
    let unsupported = Err(Error::UnsupportedSchema);
    assert_eq!(
        lists::insert_quick_search(&mut writer, &quick(None, "x", 0)),
        unsupported
    );
    assert_eq!(
        lists::remove_quick_search(&mut writer, &quick(Some(1), "x", 0)),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::add_filter(&mut writer, &filter(None, FilterMode::Title, "x", true)),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::add_download_label(&mut writer, &label(None, "x", 0)),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::remove_download_label(&mut writer, &label(Some(1), "x", 0)),
        Err(Error::UnsupportedSchema)
    );
}
