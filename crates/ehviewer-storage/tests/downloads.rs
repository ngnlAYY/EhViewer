//! Room DAO parity for download records over synthetic current copies.

use ehviewer_database::schema::{Database, schema};
use ehviewer_storage::{
    downloads::{self, Dirname, Download, DownloadInfo, GroupCount},
    inspection::{self, ReadOnlyCopy},
    library::Gallery,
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
        "ehviewer-storage-downloads-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory.join("copy.db")
}

/// Original DDL of `version` plus caller rows, foreign keys not enforced.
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

fn current(rows: &str) -> ReadOnlyCopy {
    open(&copy_with(25, rows))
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

fn galleries(gids: &[i64]) -> String {
    let values: Vec<_> = gids
        .iter()
        .map(|gid| format!("({gid},'t{gid}',0,0,0)"))
        .collect();
    format!(
        "INSERT INTO GALLERIES (GID,TOKEN,CATEGORY,RATING,FAVORITE_SLOT) VALUES {};",
        values.join(",")
    )
}

fn gallery(gid: i64) -> Gallery {
    Gallery {
        gid,
        token: format!("t{gid}"),
        title: None,
        title_jpn: None,
        thumb_key: None,
        category: 0,
        posted: None,
        uploader: None,
        rating: 0.0,
        simple_tags: None,
        pages: 0,
        simple_language: None,
        favorite_slot: 0,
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

fn count(key: Option<&str>, count: i32) -> GroupCount {
    GroupCount {
        key: key.map(str::to_owned),
        count,
    }
}

const SAMPLE: &str = "INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION) VALUES ('art',0),('done',1);
    INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME,LABEL) VALUES
        (1,3,0,100,'art'),(2,4294967298,0,300,NULL),(3,1,0,200,'art'),(4,0,0,50,'gone');
    INSERT INTO DOWNLOAD_DIRNAME (GID,DIRNAME) VALUES (1,'1-first'),(3,'3-third'),(9,'9-orphan');
    INSERT INTO DOWNLOAD_ARTISTS (GID,ARTIST) VALUES (1,'zed'),(1,'amy'),(3,'amy'),(9,'nobody');";

#[test]
fn downloads_follow_dao_order_and_mapping() {
    let copy = current(SAMPLE);
    assert_eq!(
        downloads::downloads(&copy).unwrap(),
        [
            download(4, 0, 50, Some("gone")),
            download(1, 3, 100, Some("art")),
            download(3, 1, 200, Some("art")),
            download(2, 2, 300, None),
        ]
    );
    assert!(downloads::downloads(&current("")).unwrap().is_empty());
}

#[test]
fn join_list_loads_relations_like_room() {
    let copy = current(&format!("{}{SAMPLE}", galleries(&[1, 2, 3, 4])));
    let info = |gid, dirname: Option<&str>, artists: &[&str], download| DownloadInfo {
        gallery: gallery(gid),
        dirname: dirname.map(str::to_owned),
        artists: artists.iter().copied().map(str::to_owned).collect(),
        download,
    };
    assert_eq!(
        downloads::download_infos(&copy).unwrap(),
        [
            info(2, None, &[], download(2, 2, 300, None)),
            info(
                3,
                Some("3-third"),
                &["amy"],
                download(3, 1, 200, Some("art"))
            ),
            // The relation query reads the (GID, ARTIST) key index.
            info(
                1,
                Some("1-first"),
                &["amy", "zed"],
                download(1, 3, 100, Some("art"))
            ),
            info(4, None, &[], download(4, 0, 50, Some("gone"))),
        ]
    );
    assert!(downloads::download_infos(&current("")).unwrap().is_empty());
}

#[test]
fn join_list_batches_relations_by_999_sorted_keys() {
    let total = 2_100;
    let copy = current(&format!(
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO GALLERIES (GID,TOKEN,CATEGORY,RATING,FAVORITE_SLOT) SELECT -x, 't' || -x, 0, 0, 0 FROM n;
         WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME) SELECT -x, 0, 0, x FROM n;
         WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO DOWNLOAD_ARTISTS (GID,ARTIST) SELECT -x, 'a' || x FROM n WHERE x % 7 = 0;"
    ));
    let infos = downloads::download_infos(&copy).unwrap();
    assert_eq!(infos.len(), 2_100);
    for (index, info) in infos.iter().enumerate() {
        let x = 2_100 - i64::try_from(index).unwrap();
        assert_eq!(info.download.gid, -x);
        assert_eq!(info.gallery, gallery(-x));
        let expected: Vec<String> = if x % 7 == 0 {
            vec![format!("a{x}")]
        } else {
            Vec::new()
        };
        assert_eq!(info.artists, expected);
    }
}

#[test]
fn a_download_without_its_gallery_fails_like_room() {
    let copy = current(&format!("{}{SAMPLE}", galleries(&[1, 2, 3])));
    assert_eq!(downloads::download_infos(&copy), Err(Error::Corrupt));
    // The plain list has no relation and still reads.
    assert_eq!(downloads::downloads(&copy).unwrap().len(), 4);
}

#[test]
fn counts_follow_the_map_queries() {
    let copy = current(SAMPLE);
    // GROUP BY order: NULL first, then labels; unknown labels still count.
    assert_eq!(
        downloads::count_by_label(&copy).unwrap(),
        [
            count(None, 1),
            count(Some("art"), 2),
            count(Some("gone"), 1)
        ]
    );
    // COUNT DESC, then ARTIST; downloads without artists form the NULL group.
    assert_eq!(
        downloads::count_by_artist(&copy).unwrap(),
        [count(None, 2), count(Some("amy"), 2), count(Some("zed"), 1)]
    );
    let empty = current("");
    assert!(downloads::count_by_label(&empty).unwrap().is_empty());
    assert!(downloads::count_by_artist(&empty).unwrap().is_empty());
}

#[test]
fn untyped_label_groups_fail_closed_instead_of_merging() {
    // Without TEXT affinity GROUP BY keeps 1 and '1' apart; CursorWindow would
    // coerce both to "1" and LinkedHashMap would keep the first. Integer keys
    // are corrupt here, so no merged map is produced.
    let copy = forged(
        "CREATE TABLE DOWNLOADS (GID INTEGER PRIMARY KEY, LABEL);
         CREATE TABLE DOWNLOAD_LABELS (LABEL);
         INSERT INTO DOWNLOADS VALUES (1, 1), (2, '1');",
    );
    assert_eq!(downloads::count_by_label(&copy), Err(Error::Corrupt));
}

#[test]
fn dirnames_follow_the_dao() {
    let copy = current(SAMPLE);
    let dirname = |gid, dirname: &str| Dirname {
        gid,
        dirname: dirname.to_owned(),
    };
    assert_eq!(
        downloads::dirname(&copy, 3).unwrap(),
        Some(dirname(3, "3-third"))
    );
    assert_eq!(downloads::dirname(&copy, 2).unwrap(), None);
    assert_eq!(
        downloads::dirnames(&copy).unwrap(),
        [
            dirname(1, "1-first"),
            dirname(3, "3-third"),
            dirname(9, "9-orphan")
        ]
    );
}

#[test]
fn queries_run_only_on_the_current_eh_schema() {
    let previous = open(&copy_with(24, ""));
    assert_eq!(
        downloads::downloads(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        downloads::download_infos(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        downloads::count_by_label(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        downloads::count_by_artist(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        downloads::dirname(&previous, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        downloads::dirnames(&previous),
        Err(Error::UnsupportedSchema)
    );
}

#[test]
fn storage_classes_room_never_writes_fail_closed() {
    for rows in [
        "INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME) VALUES (1,'x',0,0);",
        "INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME,LABEL) VALUES (1,0,0,0,X'00');",
        "INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME) VALUES (1,0,0,1.5);",
    ] {
        let copy = current(&format!("{}{rows}", galleries(&[1])));
        assert_eq!(downloads::downloads(&copy), Err(Error::Corrupt));
        assert_eq!(downloads::download_infos(&copy), Err(Error::Corrupt));
    }
    let artist = current(&format!(
        "{} INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME) VALUES (1,0,0,0);
         INSERT INTO DOWNLOAD_ARTISTS (GID,ARTIST) VALUES (1,X'61');",
        galleries(&[1])
    ));
    assert_eq!(downloads::download_infos(&artist), Err(Error::Corrupt));
    assert_eq!(downloads::count_by_artist(&artist), Err(Error::Corrupt));
    let gallery = current(
        "INSERT INTO GALLERIES (GID,TOKEN,CATEGORY,RATING,FAVORITE_SLOT) VALUES (1,'t',0,'bad',0);
         INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME) VALUES (1,0,0,0);",
    );
    assert_eq!(downloads::download_infos(&gallery), Err(Error::Corrupt));
    let dirname = current("INSERT INTO DOWNLOAD_DIRNAME (GID,DIRNAME) VALUES (1,X'61');");
    assert_eq!(downloads::dirname(&dirname, 1), Err(Error::Corrupt));
    assert_eq!(downloads::dirnames(&dirname), Err(Error::Corrupt));
    let label = current(
        "INSERT INTO DOWNLOAD_LABELS (LABEL,POSITION) VALUES (CAST(X'ff' AS TEXT),0);
         INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME,LABEL) VALUES (1,0,0,0,CAST(X'ff' AS TEXT));",
    );
    assert_eq!(downloads::count_by_label(&label), Err(Error::Corrupt));
}

#[test]
fn forged_tables_under_a_valid_identity_fail_closed() {
    let missing = forged("CREATE TABLE other (x INTEGER);");
    assert_eq!(downloads::downloads(&missing), Err(Error::Unreadable));
    assert_eq!(downloads::download_infos(&missing), Err(Error::Unreadable));
    assert_eq!(downloads::count_by_label(&missing), Err(Error::Unreadable));
    assert_eq!(downloads::dirname(&missing, 1), Err(Error::Unreadable));
    // Relation tables missing: the relation query fails at prepare.
    let no_relations = forged(
        "CREATE TABLE DOWNLOADS (GID INTEGER PRIMARY KEY, STATE INTEGER, LEGACY INTEGER, TIME INTEGER, LABEL TEXT);
         CREATE TABLE DOWNLOAD_DIRNAME (GID INTEGER PRIMARY KEY, DIRNAME TEXT);
         INSERT INTO DOWNLOADS VALUES (1, 0, 0, 0, NULL);",
    );
    assert_eq!(
        downloads::download_infos(&no_relations),
        Err(Error::Unreadable)
    );
}

#[test]
fn records_are_redacted() {
    let copy = current(&format!(
        "{} INSERT INTO DOWNLOADS (GID,STATE,LEGACY,TIME,LABEL) VALUES (1,0,0,0,'private-marker');
         INSERT INTO DOWNLOAD_DIRNAME (GID,DIRNAME) VALUES (1,'private-marker');
         INSERT INTO DOWNLOAD_ARTISTS (GID,ARTIST) VALUES (1,'private-marker');",
        galleries(&[1])
    ));
    let debug = format!(
        "{:?} {:?} {:?} {:?} {:?}",
        downloads::downloads(&copy).unwrap(),
        downloads::download_infos(&copy).unwrap(),
        downloads::dirnames(&copy).unwrap(),
        downloads::count_by_label(&copy).unwrap(),
        downloads::count_by_artist(&copy).unwrap()
    );
    assert!(!debug.contains("private-marker"));
}
