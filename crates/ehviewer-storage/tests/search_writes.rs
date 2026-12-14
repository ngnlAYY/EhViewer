//! Room `SearchDao` writes over synthetic copies of the current `SearchDatabase`.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    query::Error,
    suggestions::{self, Search},
    writer::{self, JournalMode, Platform, Writer},
};
use rusqlite::Connection;
use std::{
    fs,
    path::Path,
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
        "ehviewer-storage-search-writes-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("copy.db");
    let connection = Connection::open(&path).unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    drop(connection);
    writer::open(&path, database, &platform(JournalMode::Truncate)).unwrap()
}

fn recent(writer: &Writer) -> Vec<String> {
    suggestions::recent(writer, -1)
        .unwrap()
        .into_iter()
        .map(|suggestion| suggestion.query)
        .collect()
}

#[test]
fn search_history_writes_follow_search_dao_and_the_search_bar() {
    let mut writer = open(Database::Search, 2);
    let search = |date: i64, query: &str, id: Option<i32>| Search {
        date,
        query: query.to_owned(),
        id,
    };
    suggestions::insert_search(&mut writer, &search(1, "alpha", Some(7))).unwrap();
    suggestions::insert_search(&mut writer, &search(2, "beta", None)).unwrap();
    suggestions::insert_search(&mut writer, &search(3, "alpha", None)).unwrap();
    assert_eq!(
        suggestions::insert_search(&mut writer, &search(4, "gamma", Some(7))),
        Err(Error::Constraint)
    );
    // DISTINCT with ORDER BY on an unselected column orders duplicates by an
    // unspecified row's date; the search bar never stores duplicates.
    let mut distinct = recent(&writer);
    distinct.sort_unstable();
    assert_eq!(distinct, ["alpha", "beta"]);
    // Re-applying a query replaces every older row of it with one new row.
    suggestions::record_search(&mut writer, "beta", 5).unwrap();
    suggestions::record_search(&mut writer, "", 6).unwrap();
    assert_eq!(recent(&writer), ["beta", "alpha"]);
    suggestions::delete_query(&mut writer, "alpha").unwrap();
    suggestions::delete_query(&mut writer, "ALPHA").unwrap();
    assert_eq!(recent(&writer), ["beta"]);
    suggestions::clear_searches(&mut writer).unwrap();
    assert!(recent(&writer).is_empty());
    assert_eq!(
        format!("{:?}", search(1, "private", None)),
        "Search([redacted])"
    );
}

#[test]
fn search_writes_require_the_current_search_database() {
    let mut writer = open(Database::Eh, 25);
    let unsupported = Err(Error::UnsupportedSchema);
    assert_eq!(suggestions::record_search(&mut writer, "x", 1), unsupported);
    assert_eq!(suggestions::clear_searches(&mut writer), unsupported);
}
