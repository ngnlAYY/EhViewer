//! Replays the room-paging lane fixture through real `SQLite`.

use super::{Error, GalleryList, Load, Page, count, page, refresh_key, window};
use crate::room_values;
use rusqlite::Connection;

/// Produced by `parity/room-paging/verify.py` from the pinned jars.
const CASES: &str = include_str!("cases.txt");
/// The oracle answers as if this ran over ids 0..64.
const SOURCE: &str = "SELECT id FROM source_rows WHERE id < ? ORDER BY id";

fn rows() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE source_rows (id INTEGER PRIMARY KEY);
             WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 63)
             INSERT INTO source_rows SELECT i FROM n;",
        )
        .unwrap();
    connection
}

fn nullable(text: &str) -> Option<i32> {
    (text != "-").then(|| text.parse().unwrap())
}

fn text(value: Option<i32>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn load(kind: &str, key: &str, load_size: i32) -> Load {
    match kind {
        "R" => Load::Refresh {
            key: nullable(key),
            load_size,
        },
        "P" => Load::Prepend {
            key: key.parse().unwrap(),
            load_size,
        },
        "A" => Load::Append {
            key: key.parse().unwrap(),
            load_size,
        },
        _ => panic!("unknown load kind"),
    }
}

fn replay_load(connection: &Connection, field: &[&str]) -> String {
    let load = load(field[1], field[2], field[3].parse().unwrap());
    let item_count: i32 = field[4].parse().unwrap();
    let total: i64 = field[5].parse().unwrap();
    let result = page(connection, SOURCE, &[&total], load, item_count, |row| {
        room_values::long(row, 0)
    });
    let page = match result {
        Err(Error::NegativeItemsBefore) => return "error".to_owned(),
        Err(Error::Read(error)) => panic!("{error}"),
        Ok(page) => page,
    };
    let (limit, offset) = window(load, item_count);
    // SQLite starts a negative offset at the first row.
    let start = i64::from(offset.max(0));
    let end = start + i64::try_from(page.data.len()).unwrap();
    assert!(page.data.iter().copied().eq(start..end));
    format!(
        "{limit} {offset} {} {} {} {} {}",
        page.data.len(),
        text(page.prev_key),
        text(page.next_key),
        page.items_before,
        page.items_after
    )
}

#[test]
fn windows_counts_and_refresh_keys_match_the_room_paging_lane() {
    let connection = rows();
    let (mut loads, mut keys, mut rejected) = (0, 0, 0);
    for line in CASES.lines().filter(|line| !line.starts_with('#')) {
        let (case, expected) = line.split_once('\t').unwrap();
        let field: Vec<&str> = case.split(' ').collect();
        let actual = match field[0] {
            "L" => {
                loads += 1;
                replay_load(&connection, &field)
            }
            "K" => {
                keys += 1;
                text(refresh_key(nullable(field[1]), field[2].parse().unwrap()))
            }
            _ => panic!("unknown case kind"),
        };
        rejected += usize::from(actual == "error");
        assert_eq!(actual, expected, "{case}");
    }
    assert_eq!((loads, keys, rejected), (3040, 210, 214));
}

#[test]
fn count_reads_get_int_of_the_wrapped_source() {
    let connection = rows();
    assert_eq!(count(&connection, SOURCE, [10]), Ok(10));
    assert_eq!(count(&connection, SOURCE, [0]), Ok(0));
    assert_eq!(
        count(&connection, "SELECT missing FROM source_rows", []),
        Err(Error::Read(crate::query::Error::Unreadable))
    );
}

#[test]
fn sources_are_the_gallery_list_queries() {
    let indent = "\n        JOIN GALLERIES_FTS ON GALLERIES.rowid = docid WHERE GALLERIES_FTS MATCH ? ORDER BY TIME DESC";
    for (list, table) in [
        (GalleryList::History, "HISTORY"),
        (GalleryList::LocalFavorites, "LOCAL_FAVORITES"),
    ] {
        let join = format!("SELECT GALLERIES.* FROM {table} JOIN GALLERIES USING(GID)");
        assert_eq!(list.source(false), format!("{join} ORDER BY TIME DESC"));
        assert_eq!(list.source(true), format!("{join}{indent}"));
    }
}

#[test]
fn debug_shows_paging_state_but_not_rows() {
    let page = Page {
        data: vec!["private-marker"],
        prev_key: None,
        next_key: Some(1),
        items_before: 0,
        items_after: 4,
    };
    let debug = format!("{page:?}");
    assert!(!debug.contains("private-marker"));
    assert_eq!(
        debug,
        "Page { len: 1, prev_key: None, next_key: Some(1), items_before: 0, items_after: 4 }"
    );
}
