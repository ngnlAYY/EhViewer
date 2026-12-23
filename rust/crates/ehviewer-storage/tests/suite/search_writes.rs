//! Search history writes over synthetic copies of the current `SearchDatabase`.

use super::support::open_writer;
use ehviewer_database::schema::Database;
use ehviewer_storage::{
    query::Error,
    suggestions::{self, Search},
    writer::{JournalMode, Writer},
};

fn open(database: Database, version: u32) -> Writer {
    open_writer(database, version, JournalMode::Truncate)
}

fn recent(writer: &Writer) -> Vec<String> {
    suggestions::recent(writer, -1)
        .unwrap()
        .into_iter()
        .map(|suggestion| suggestion.query)
        .collect()
}

#[test]
fn search_history_writes_and_the_search_bar_sequence() {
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
    // unspecified row's date; `record_search` never stores duplicates.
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
    assert_eq!(recent(&writer), Vec::<String>::new());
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
