//! Room `LimitOffsetPagingSource` parity for the lazy gallery lists over
//! synthetic current copies.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    inspection::{self, ReadOnlyCopy},
    library::Gallery,
    paging::{self, Error, GalleryList, InitialPage, Load, Page},
    query,
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn database_path() -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "ehviewer-storage-paging-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// Original DDL (with Room's FTS content triggers) of `version` plus caller rows.
fn copy_with(version: u32, rows: &str) -> PathBuf {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    connection
        .pragma_update(None, "foreign_keys", "OFF")
        .unwrap();
    for statement in schema(Database::Eh, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(rows).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

fn open(path: &Path) -> ReadOnlyCopy {
    inspection::open(path, Database::Eh).unwrap()
}

/// Tables that are not the original ones, under a valid current identity.
fn forged(tables: &str) -> ReadOnlyCopy {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(tables).unwrap();
    for statement in schema(Database::Eh, 25).unwrap().setup_queries {
        connection.execute_batch(statement).unwrap();
    }
    connection.pragma_update(None, "user_version", 25).unwrap();
    drop(connection);
    open(&path)
}

/// Five galleries; history and favorites order them by `TIME DESC`.
const LIBRARY: &str =
    "INSERT INTO GALLERIES (GID,TOKEN,TITLE,TITLE_JPN,CATEGORY,RATING,FAVORITE_SLOT) VALUES
        (1,'t1','Alpha Beta',NULL,0,0,0),
        (2,'t2','alpha gamma',NULL,0,0,0),
        (3,'t3','Alpha and Beta',NULL,0,0,0),
        (4,'t4','delta','アルファ',0,0,0),
        (5,'t5','Beta only',NULL,0,0,0);
    INSERT INTO HISTORY (GID,TIME) VALUES (1,10),(2,50),(3,30),(4,40),(5,20),(99,60);
    INSERT INTO LOCAL_FAVORITES (GID,TIME) VALUES (1,5),(4,9),(3,1),(98,7);";

fn library() -> ReadOnlyCopy {
    open(&copy_with(25, LIBRARY))
}

fn gids(page: &Page<Gallery>) -> Vec<i64> {
    page.data.iter().map(|gallery| gallery.gid).collect()
}

/// `(gids, prevKey, nextKey, itemsBefore, itemsAfter)`.
type Shape = (Vec<i64>, Option<i32>, Option<i32>, i32, i32);

fn shape(page: &Page<Gallery>) -> Shape {
    (
        gids(page),
        page.prev_key,
        page.next_key,
        page.items_before,
        page.items_after,
    )
}

fn later(copy: &ReadOnlyCopy, title: Option<&str>, load: Load, item_count: i32) -> Shape {
    shape(&paging::non_initial_load(copy, GalleryList::History, title, load, item_count).unwrap())
}

fn titled(copy: &ReadOnlyCopy, list: GalleryList, title: &str) -> Vec<i64> {
    let load = Load::Refresh {
        key: None,
        load_size: 30,
    };
    let initial = paging::initial_load(copy, list, Some(title), load).unwrap();
    assert_eq!(
        usize::try_from(initial.item_count).unwrap(),
        initial.page.data.len()
    );
    gids(&initial.page)
}

#[test]
fn history_pages_like_limit_offset_paging_source() {
    let copy = library();
    let refresh = |key| Load::Refresh { key, load_size: 2 };
    let InitialPage { item_count, page } =
        paging::initial_load(&copy, GalleryList::History, None, refresh(None)).unwrap();
    // The orphan history row (gid 99) is dropped by the JOIN, as in the count.
    assert_eq!(item_count, 5);
    assert_eq!(shape(&page), (vec![2, 4], None, Some(2), 0, 3));
    let append = |key| Load::Append { key, load_size: 2 };
    assert_eq!(
        later(&copy, None, append(2), 5),
        (vec![3, 5], Some(2), Some(4), 2, 1)
    );
    // A short page ends the list.
    assert_eq!(
        later(&copy, None, append(4), 5),
        (vec![1], Some(4), None, 4, 0)
    );
    let prepend = Load::Prepend {
        key: 2,
        load_size: 2,
    };
    assert_eq!(
        later(&copy, None, prepend, 5),
        (vec![2, 4], None, Some(2), 0, 3)
    );
    // A refresh key past the last full page is pulled back to it.
    assert_eq!(
        later(&copy, None, refresh(Some(4)), 5),
        (vec![5, 1], Some(3), None, 3, 0)
    );
    // A stale count still bounds nextKey and itemsAfter like Room.
    assert_eq!(
        later(&copy, None, append(2), 3),
        (vec![3, 5], Some(2), None, 2, 0)
    );
    assert_eq!(
        paging::non_initial_load(&copy, GalleryList::History, None, append(-1), 5),
        Err(Error::NegativeItemsBefore)
    );
    assert_eq!(paging::refresh_key(Some(3), 2), Some(2));
    assert_eq!(paging::refresh_key(None, 2), None);
}

#[test]
fn local_favorites_page_their_own_join() {
    let copy = library();
    let load = Load::Refresh {
        key: None,
        load_size: 10,
    };
    let initial = paging::initial_load(&copy, GalleryList::LocalFavorites, None, load).unwrap();
    assert_eq!(initial.item_count, 3);
    assert_eq!(shape(&initial.page), (vec![4, 1, 3], None, None, 0, 0));
    assert_eq!(initial.page.data[0].title_jpn.as_deref(), Some("アルファ"));
    let empty = open(&copy_with(25, ""));
    let initial = paging::initial_load(&empty, GalleryList::LocalFavorites, None, load).unwrap();
    assert_eq!(initial.item_count, 0);
    assert_eq!(shape(&initial.page), (vec![], None, None, 0, 0));
}

#[test]
fn titles_match_with_android_standard_fts_syntax() {
    // Android's platform SQLite parses MATCH without SQLITE_ENABLE_FTS3_PARENTHESIS.
    let used: bool = Connection::open_in_memory()
        .unwrap()
        .query_row(
            "SELECT sqlite_compileoption_used('ENABLE_FTS3_PARENTHESIS')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!used);
    let copy = library();
    let history = |title| titled(&copy, GalleryList::History, title);
    // The original wraps the keyword as "*keyword*": a prefix query, ASCII folded.
    assert_eq!(history("*alpha*"), [2, 3, 1]);
    assert_eq!(history("*アル*"), [4]);
    assert_eq!(history("*alpha OR delta*"), [2, 4, 3, 1]);
    // Standard syntax: unary '-' excludes, AND is an ordinary term. The enhanced
    // syntax the bundled engine defaults to would answer [3, 1] for both.
    assert_eq!(history("*alpha -beta*"), [2]);
    assert_eq!(history("*alpha AND beta*"), [3]);
    assert_eq!(titled(&copy, GalleryList::LocalFavorites, "*beta*"), [1, 3]);
    let append = Load::Append {
        key: 1,
        load_size: 1,
    };
    assert_eq!(
        later(&copy, Some("*alpha*"), append, 3),
        (vec![3], Some(1), Some(2), 1, 1)
    );
}

#[test]
fn reads_fail_closed_like_other_dao_queries() {
    let load = Load::Refresh {
        key: None,
        load_size: 2,
    };
    let previous = open(&copy_with(24, ""));
    let unsupported = Error::Read(query::Error::UnsupportedSchema);
    assert_eq!(
        paging::initial_load(&previous, GalleryList::History, None, load),
        Err(unsupported)
    );
    assert_eq!(
        paging::non_initial_load(&previous, GalleryList::History, None, load, 1),
        Err(unsupported)
    );
    let corrupt = forged(
        "CREATE TABLE GALLERIES (GID INTEGER PRIMARY KEY, TOKEN TEXT);
         CREATE TABLE HISTORY (GID INTEGER PRIMARY KEY, TIME INTEGER);
         INSERT INTO GALLERIES VALUES (1, NULL);
         INSERT INTO HISTORY VALUES (1, 1);",
    );
    assert_eq!(
        paging::initial_load(&corrupt, GalleryList::History, None, load),
        Err(Error::Read(query::Error::Corrupt))
    );
    // No GALLERIES_FTS: the count already fails to prepare.
    assert_eq!(
        paging::initial_load(&corrupt, GalleryList::History, Some("*a*"), load),
        Err(Error::Read(query::Error::Unreadable))
    );
}

#[test]
fn errors_and_pages_are_redacted() {
    let all = [
        Error::NegativeItemsBefore,
        Error::Read(query::Error::UnsupportedSchema),
        Error::Read(query::Error::Unreadable),
        Error::Read(query::Error::Corrupt),
    ];
    let mut messages: Vec<_> = all.iter().map(ToString::to_string).collect();
    for error in &all {
        let source: &dyn std::error::Error = error;
        assert!(source.source().is_none());
    }
    messages.sort();
    messages.dedup();
    assert_eq!(messages.len(), all.len());
    assert_eq!(
        Error::from(query::Error::Corrupt),
        Error::Read(query::Error::Corrupt)
    );
    let copy = library();
    let load = Load::Refresh {
        key: None,
        load_size: 5,
    };
    let initial = paging::initial_load(&copy, GalleryList::History, Some("*gamma*"), load).unwrap();
    let debug = format!("{initial:?}");
    assert!(!debug.contains("gamma"));
    assert!(debug.contains("item_count: 1"));
}
