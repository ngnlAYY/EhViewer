//! List queries over synthetic copies of the current `EhDatabase`.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    inspection::{self, ReadOnlyCopy},
    lists::{self, DownloadLabel, Filter, FilterMode, LabelMatch, QuickSearch},
    query::Error,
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
        "ehviewer-storage-lists-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// DDL of `version` plus caller rows.
fn copy_with(database: Database, version: u32, rows: &str) -> PathBuf {
    let path = database_path();
    let connection = Connection::open(&path).unwrap();
    connection
        .pragma_update(None, "synchronous", "OFF")
        .unwrap();
    for statement in schema(database, version).unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(rows).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
    path
}

/// Tables that are not the schema's own, under a valid current identity.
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

fn open(path: &Path) -> ReadOnlyCopy {
    inspection::open(path, Database::Eh).unwrap()
}

fn current(rows: &str) -> ReadOnlyCopy {
    open(&copy_with(Database::Eh, 25, rows))
}

fn quick(id: i64, name: &str, keyword: Option<&str>, values: [i32; 7]) -> QuickSearch {
    let [
        mode,
        category,
        advance_search,
        min_rating,
        page_from,
        page_to,
        position,
    ] = values;
    QuickSearch {
        id: Some(id),
        name: name.to_owned(),
        mode,
        category,
        keyword: keyword.map(str::to_owned),
        advance_search,
        min_rating,
        page_from,
        page_to,
        position,
    }
}

#[test]
fn quick_searches_follow_table_order_and_int_mapping() {
    let path = copy_with(
        Database::Eh,
        25,
        "INSERT INTO QUICK_SEARCH (_id,NAME,MODE,CATEGORY,KEYWORD,ADVANCE_SEARCH,MIN_RATING,PAGE_FROM,PAGE_TO,POSITION) VALUES
            (10,'third',1,2,NULL,3,4,5,6,2),
            (11,'first',0,0,'tag:x',0,0,0,0,0),
            (12,'tie-a',0,0,'',0,0,4294967297,-4294967297,1),
            (13,'tie-b',0,0,NULL,0,0,0,0,1),
            (14,'wrapped',0,0,NULL,0,0,0,0,2147483648);",
    );
    let before = fs::read(&path).unwrap();
    let copy = open(&path);
    assert_eq!(
        lists::quick_searches(&copy).unwrap(),
        [
            quick(11, "first", Some("tag:x"), [0, 0, 0, 0, 0, 0, 0]),
            quick(12, "tie-a", Some(""), [0, 0, 0, 0, 1, -1, 1]),
            quick(13, "tie-b", None, [0, 0, 0, 0, 0, 0, 1]),
            quick(10, "third", None, [1, 2, 3, 4, 5, 6, 2]),
            // ORDER BY sees the stored value; the 32-bit mapping wraps it afterwards.
            quick(14, "wrapped", None, [0, 0, 0, 0, 0, 0, i32::MIN]),
        ]
    );
    drop(copy);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(lists::quick_searches(&current("")).unwrap().is_empty());
}

#[test]
fn filters_map_mode_ordinals_and_enable() {
    let copy = current(
        "INSERT INTO FILTER (MODE,TEXT,ENABLE,_id) VALUES
            (0,'title',1,1),
            (5,'comment',0,2),
            (4294967298,'wrapped',4294967296,3),
            (3,'namespace',2,4),
            (1,'uploader',1,5),
            (4,'commenter',-1,6);",
    );
    let filter = |mode, text: &str, enable, id| Filter {
        mode,
        text: text.to_owned(),
        enable,
        id: Some(id),
    };
    assert_eq!(
        lists::filters(&copy).unwrap(),
        [
            filter(FilterMode::Title, "title", true, 1),
            filter(FilterMode::Comment, "comment", false, 2),
            filter(FilterMode::Tag, "wrapped", false, 3),
            filter(FilterMode::TagNamespace, "namespace", true, 4),
            filter(FilterMode::Uploader, "uploader", true, 5),
            filter(FilterMode::Commenter, "commenter", true, 6),
        ]
    );
    // An unknown mode ordinal is corrupt; no partial list is returned.
    for mode in ["6", "-1", "4294967302"] {
        let copy = current(&format!(
            "INSERT INTO FILTER (MODE,TEXT,ENABLE) VALUES (0,'ok',1),({mode},'bad',1);"
        ));
        assert_eq!(lists::filters(&copy), Err(Error::Corrupt));
    }
}

#[test]
fn offset_pages_bind_limit_then_offset() {
    let copy = current(
        "INSERT INTO QUICK_SEARCH (_id,NAME,MODE,CATEGORY,KEYWORD,ADVANCE_SEARCH,MIN_RATING,PAGE_FROM,PAGE_TO,POSITION) VALUES
            (1,'a',0,0,NULL,0,0,0,0,0),(2,'b',0,0,NULL,0,0,0,0,1),
            (3,'c',0,0,NULL,0,0,0,0,2),(4,'d',0,0,NULL,0,0,0,0,3);
         INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION,_id) VALUES ('x',0,1),('y',1,2),('z',2,3);",
    );
    let names = |offset, limit| -> Vec<String> {
        lists::quick_searches_page(&copy, offset, limit)
            .unwrap()
            .into_iter()
            .map(|search| search.name)
            .collect()
    };
    assert_eq!(names(1, 2), ["b", "c"]);
    assert_eq!(names(3, 5), ["d"]);
    assert!(names(9, 2).is_empty());
    assert!(names(0, 0).is_empty());
    // SQLite: a negative limit is unbounded, a negative offset starts at row one.
    assert_eq!(names(1, -1), ["b", "c", "d"]);
    assert_eq!(names(-2, 1), ["a"]);
    assert_eq!(
        lists::quick_searches_page(&copy, 0, 1).unwrap(),
        [quick(1, "a", None, [0; 7])]
    );
    let labels = |offset, limit| -> Vec<String> {
        lists::download_labels_page(&copy, offset, limit)
            .unwrap()
            .into_iter()
            .map(|label| label.label)
            .collect()
    };
    assert_eq!(labels(1, 1), ["y"]);
    assert_eq!(labels(0, i32::MAX), ["x", "y", "z"]);
    assert_eq!(labels(i32::MIN, 2), ["x", "y"]);
}

#[test]
fn filter_load_matches_text_and_raw_mode_exactly() {
    let copy = current(
        "INSERT INTO FILTER (MODE,TEXT,ENABLE,_id) VALUES
            (2,'tag:x',1,1),(2,'tag:x',0,2),(0,'Tag:X',1,3),(4294967298,'wrapped',1,4),(9,'bad',1,5);",
    );
    let filter = |mode, text: &str, id| {
        Some(Filter {
            mode,
            text: text.to_owned(),
            enable: true,
            id: Some(id),
        })
    };
    // The first row in table-scan order wins.
    assert_eq!(
        lists::filter(&copy, "tag:x", 2).unwrap(),
        filter(FilterMode::Tag, "tag:x", 1)
    );
    // TEXT = ? compares with BINARY collation; MODE compares the stored integer.
    assert_eq!(lists::filter(&copy, "tag:x", 0).unwrap(), None);
    assert_eq!(lists::filter(&copy, "TAG:X", 0).unwrap(), None);
    assert_eq!(
        lists::filter(&copy, "Tag:X", 0).unwrap(),
        filter(FilterMode::Title, "Tag:X", 3)
    );
    // A stored 2^32+2 is not the bound 2, although a 32-bit read would see Tag.
    assert_eq!(lists::filter(&copy, "wrapped", 2).unwrap(), None);
    assert_eq!(lists::filter(&copy, "bad", 9), Err(Error::Corrupt));
}

#[test]
fn download_labels_follow_table_order() {
    let copy = current(
        "INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION,_id) VALUES ('b',1,5),('a',0,7),('c',2,1);",
    );
    let label = |label: &str, position, id| DownloadLabel {
        label: label.to_owned(),
        position,
        id: Some(id),
    };
    assert_eq!(
        lists::download_labels(&copy).unwrap(),
        [label("a", 0, 7), label("b", 1, 5), label("c", 2, 1)]
    );
}

#[test]
fn download_label_search_uses_android_icu_like() {
    let copy = current(
        "INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION,_id) VALUES ('Ärger',2,1),('ärmel',0,2),('Arm',1,3),('x_y',3,4);",
    );
    let labels = |found: Vec<LabelMatch>| -> Vec<String> {
        found.into_iter().map(|label| label.label).collect()
    };
    assert_eq!(
        labels(lists::search_download_labels(&copy, "är%", 10).unwrap()),
        ["ärmel", "Ärger"]
    );
    assert_eq!(
        labels(lists::search_download_labels(&copy, "%R%", 2).unwrap()),
        ["ärmel", "Arm"]
    );
    assert_eq!(
        labels(lists::search_download_labels(&copy, "x_y", -1).unwrap()),
        ["x_y"]
    );
    assert!(
        lists::search_download_labels(&copy, "ar", 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        format!(
            "{:?}",
            lists::search_download_labels(&copy, "x%", 1).unwrap()
        ),
        "[LabelMatch([redacted])]"
    );
    let previous = open(&copy_with(Database::Eh, 24, ""));
    assert_eq!(
        lists::search_download_labels(&previous, "%", 1),
        Err(Error::UnsupportedSchema)
    );
}

#[test]
fn containing_search_wraps_the_keyword_in_wildcards() {
    let copy = current(
        "INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION,_id) VALUES ('Ärger',2,1),('ärmel',0,2),('Arm',1,3);",
    );
    let labels = |found: Vec<LabelMatch>| -> Vec<String> {
        found.into_iter().map(|label| label.label).collect()
    };
    assert_eq!(
        labels(lists::search_download_labels_containing(&copy, "r", 10).unwrap()),
        ["ärmel", "Arm", "Ärger"]
    );
    assert_eq!(
        labels(lists::search_download_labels_containing(&copy, "rm", -1).unwrap()),
        ["ärmel", "Arm"]
    );
    assert!(
        lists::search_download_labels_containing(&copy, "zz", 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn queries_run_only_on_the_current_eh_schema() {
    let previous = open(&copy_with(Database::Eh, 24, ""));
    assert_eq!(
        lists::quick_searches(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(lists::filters(&previous), Err(Error::UnsupportedSchema));
    assert_eq!(
        lists::download_labels(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::quick_searches_page(&previous, 0, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::download_labels_page(&previous, 0, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        lists::filter(&previous, "x", 0),
        Err(Error::UnsupportedSchema)
    );
    let search = inspection::open(&copy_with(Database::Search, 2, ""), Database::Search).unwrap();
    assert_eq!(
        lists::quick_searches(&search),
        Err(Error::UnsupportedSchema)
    );
    // Version 23 declarations labelled 25 are the current schema.
    let relabelled = copy_with(Database::Eh, 23, "");
    let connection = Connection::open(&relabelled).unwrap();
    connection.pragma_update(None, "user_version", 25).unwrap();
    drop(connection);
    assert!(lists::filters(&open(&relabelled)).unwrap().is_empty());
}

#[test]
fn storage_classes_the_application_never_writes_fail_closed() {
    let columns =
        "(_id,NAME,MODE,CATEGORY,KEYWORD,ADVANCE_SEARCH,MIN_RATING,PAGE_FROM,PAGE_TO,POSITION)";
    for values in [
        "(1,'ok',0,0,NULL,0,0,0,0,0),(2,'mode','abc',0,NULL,0,0,0,0,1)",
        "(1,X'6e616d65',0,0,NULL,0,0,0,0,0)",
        "(1,CAST(X'ff' AS TEXT),0,0,NULL,0,0,0,0,0)",
        "(1,'keyword',0,0,X'00',0,0,0,0,0)",
        "(1,'real',0,0,NULL,0,0,1.5,0,0)",
    ] {
        let copy = current(&format!(
            "INSERT INTO QUICK_SEARCH {columns} VALUES {values};"
        ));
        assert_eq!(lists::quick_searches(&copy), Err(Error::Corrupt));
    }
    let label =
        current("INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION) VALUES (CAST(X'ff' AS TEXT), 0);");
    assert_eq!(lists::download_labels(&label), Err(Error::Corrupt));
}

#[test]
fn forged_tables_under_a_valid_identity_fail_closed() {
    assert_eq!(
        lists::download_labels(&forged("CREATE TABLE other (x INTEGER);")),
        Err(Error::Unreadable)
    );
    // A missing ORDER BY column fails at prepare.
    assert_eq!(
        lists::download_labels(&forged(
            "CREATE TABLE DOWNLOAD_LABELS (LABEL TEXT, _id INTEGER PRIMARY KEY);"
        )),
        Err(Error::Unreadable)
    );
    // A missing mapped column fails the read.
    assert_eq!(
        lists::download_labels(&forged(
            "CREATE TABLE DOWNLOAD_LABELS (POSITION INTEGER, _id INTEGER PRIMARY KEY);
             INSERT INTO DOWNLOAD_LABELS VALUES (0, 1);"
        )),
        Err(Error::Corrupt)
    );
    assert_eq!(
        lists::filters(&forged(
            "CREATE TABLE FILTER (MODE INTEGER, TEXT TEXT, ENABLE INTEGER, _id TEXT);
             INSERT INTO FILTER VALUES (0, 'text-id', 1, 'x');"
        )),
        Err(Error::Corrupt)
    );
    assert_eq!(
        lists::filters(&forged(
            "CREATE TABLE FILTER (MODE INTEGER, TEXT TEXT, ENABLE INTEGER, _id INTEGER);
             INSERT INTO FILTER VALUES (0, 'null-id', 1, NULL);"
        ))
        .unwrap()[0]
            .id,
        None
    );
}

#[test]
fn errors_and_rows_are_redacted() {
    let all = [
        Error::UnsupportedSchema,
        Error::Unreadable,
        Error::Corrupt,
        Error::Constraint,
        Error::Unwritable,
    ];
    let mut messages: Vec<_> = all.iter().map(ToString::to_string).collect();
    for (error, message) in all.iter().zip(&messages) {
        assert!(!message.contains('/'));
        let source: &dyn std::error::Error = error;
        assert!(source.source().is_none());
    }
    messages.sort();
    messages.dedup();
    assert_eq!(messages.len(), all.len());
    let copy = current(
        "INSERT INTO QUICK_SEARCH (NAME,MODE,CATEGORY,ADVANCE_SEARCH,MIN_RATING,PAGE_FROM,PAGE_TO,POSITION) VALUES ('private-marker',0,0,0,0,0,0,0);
         INSERT INTO FILTER (MODE,TEXT,ENABLE) VALUES (0,'private-marker',1);
         INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION) VALUES ('private-marker',0);",
    );
    let debug = format!(
        "{:?} {:?} {:?} {copy:?}",
        lists::quick_searches(&copy).unwrap(),
        lists::filters(&copy).unwrap(),
        lists::download_labels(&copy).unwrap()
    );
    assert!(!debug.contains("private-marker"));
    assert_eq!(format!("{:?}", *copy), "Store([redacted])");
    assert_eq!(copy.schema().version, 25);
}
