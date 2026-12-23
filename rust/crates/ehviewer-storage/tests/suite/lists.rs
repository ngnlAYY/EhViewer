//! List queries over synthetic copies of the current `EhDatabase`.

use super::support::{
    copy_with as db_copy_with, current_unchecked as current, forged_eh as forged, open_eh as open,
    search_store,
};
use ehviewer_database::schema::Database;
use ehviewer_domain::gallery_filter::Mode;
use ehviewer_storage::{
    lists::{self, DownloadLabel, Filter, QuickSearch},
    query::Error,
};
use rusqlite::Connection;
use std::path::PathBuf;

/// DDL of `version` plus caller rows.
fn copy_with(database: Database, version: u32, rows: &str) -> PathBuf {
    db_copy_with(database, version, rows, true)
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
    assert_eq!(lists::quick_searches(&current("")).unwrap(), Vec::new());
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
            filter(Mode::Title, "title", true, 1),
            filter(Mode::Comment, "comment", false, 2),
            filter(Mode::Tag, "wrapped", false, 3),
            filter(Mode::TagNamespace, "namespace", true, 4),
            filter(Mode::Uploader, "uploader", true, 5),
            filter(Mode::Commenter, "commenter", true, 6),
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
        filter(Mode::Tag, "tag:x", 1)
    );
    // TEXT = ? compares with BINARY collation; MODE compares the stored integer.
    assert_eq!(lists::filter(&copy, "tag:x", 0).unwrap(), None);
    assert_eq!(lists::filter(&copy, "TAG:X", 0).unwrap(), None);
    assert_eq!(
        lists::filter(&copy, "Tag:X", 0).unwrap(),
        filter(Mode::Title, "Tag:X", 3)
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
fn queries_run_only_on_the_current_eh_schema() {
    let previous = search_store();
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
        lists::filter(&previous, "x", 0),
        Err(Error::UnsupportedSchema)
    );
    // Version 23 declarations labelled 25 are the current schema.
    let relabelled = copy_with(Database::Eh, 23, "");
    let connection = Connection::open(&relabelled).unwrap();
    connection.pragma_update(None, "user_version", 25).unwrap();
    drop(connection);
    assert_eq!(lists::filters(&open(&relabelled)).unwrap(), Vec::new());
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
}
