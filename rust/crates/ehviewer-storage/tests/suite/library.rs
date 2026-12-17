//! Gallery library records over synthetic current copies.

use super::support::{
    copy_with as eh_copy_with, current_ro as current, forged_eh_ro as forged, open_ro as open,
};
use ehviewer_storage::{
    library::{self, Gallery, Progress, TimeRecord},
    query::Error,
};
use std::path::PathBuf;

/// DDL of `version` plus caller rows; foreign keys are not enforced so
/// rows `ON DELETE NO ACTION` could leave behind can be built.
fn copy_with(version: u32, rows: &str) -> PathBuf {
    eh_copy_with(
        ehviewer_database::schema::Database::Eh,
        version,
        rows,
        false,
    )
}

const GALLERY_COLUMNS: &str = "(GID,TOKEN,TITLE,TITLE_JPN,THUMB,CATEGORY,POSTED,UPLOADER,RATING,SIMPLE_TAGS,PAGES,SIMPLE_LANGUAGE,FAVORITE_SLOT)";

fn plain(gid: i64) -> Gallery {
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

fn plain_rows(gids: &[i64]) -> String {
    let values: Vec<_> = gids
        .iter()
        .map(|gid| format!("({gid},'t{gid}',NULL,NULL,NULL,0,NULL,NULL,0,NULL,0,NULL,0)"))
        .collect();
    format!(
        "INSERT INTO GALLERIES {GALLERY_COLUMNS} VALUES {};",
        values.join(",")
    )
}

fn tags(parts: &[&str]) -> Vec<String> {
    parts.iter().copied().map(str::to_owned).collect()
}

#[test]
fn galleries_map_entity_columns() {
    let copy = current(&format!(
        "INSERT INTO GALLERIES {GALLERY_COLUMNS} VALUES
            (7,'tok','Title','タイトル','thumb/key',4294967298,'2020-01-02 03:04','uploader',4.5,'a, b, c',30,'japanese',-1),
            (3,'t3',NULL,NULL,NULL,0,NULL,NULL,3,'',0,NULL,0),
            (5,'t5',NULL,NULL,NULL,0,NULL,NULL,0.1,'a,b, ',0,NULL,0);
         INSERT INTO GALLERIES (GID,TOKEN,CATEGORY,RATING,FAVORITE_SLOT) VALUES (9,'t9',1,2.25,2);"
    ));
    let full = Gallery {
        gid: 7,
        token: "tok".to_owned(),
        title: Some("Title".to_owned()),
        title_jpn: Some("タイトル".to_owned()),
        thumb_key: Some("thumb/key".to_owned()),
        category: 2,
        posted: Some("2020-01-02 03:04".to_owned()),
        uploader: Some("uploader".to_owned()),
        rating: 4.5,
        simple_tags: Some(tags(&["a", "b", "c"])),
        pages: 30,
        simple_language: Some("japanese".to_owned()),
        favorite_slot: -1,
    };
    // An integral RATING reads back as REAL and narrows to the nearest f32.
    let integral = Gallery {
        rating: 3.0,
        simple_tags: Some(tags(&[""])),
        ..plain(3)
    };
    let rounded = Gallery {
        rating: 0.1,
        simple_tags: Some(tags(&["a,b", ""])),
        ..plain(5)
    };
    // PAGES defaults to 0 in the DDL.
    let defaulted = Gallery {
        token: "t9".to_owned(),
        category: 1,
        rating: 2.25,
        favorite_slot: 2,
        ..plain(9)
    };
    assert_eq!(
        library::galleries(&copy).unwrap(),
        [integral.clone(), rounded, full.clone(), defaulted]
    );
    assert_eq!(library::gallery(&copy, 7).unwrap(), Some(full));
    assert_eq!(library::gallery(&copy, 3).unwrap(), Some(integral));
    assert_eq!(library::gallery(&copy, 4).unwrap(), None);
    assert_eq!(library::galleries(&current("")).unwrap(), [] as [_; 0]);
}

#[test]
fn history_and_favorites_follow_the_joins() {
    let copy = current(&format!(
        "{}
         INSERT INTO HISTORY (GID,TIME) VALUES (1,30),(2,10),(99,20),(3,-5);
         INSERT INTO LOCAL_FAVORITES (GID,TIME) VALUES (2,7),(98,1),(1,3);",
        plain_rows(&[1, 2, 3])
    ));
    let record = |gid, time| TimeRecord { gid, time };
    // Rows without a gallery are dropped by the JOIN; TIME orders the rest.
    assert_eq!(
        library::history(&copy).unwrap(),
        [record(3, -5), record(2, 10), record(1, 30)]
    );
    assert_eq!(
        library::local_favorites(&copy).unwrap(),
        [record(1, 3), record(2, 7)]
    );
    // COUNT(*) and EXISTS read the table alone, as the queries do.
    assert_eq!(library::local_favorite_count(&copy).unwrap(), 3);
    assert!(library::is_local_favorite(&copy, 98).unwrap());
    assert!(library::is_local_favorite(&copy, 2).unwrap());
    assert!(!library::is_local_favorite(&copy, 3).unwrap());
    let empty = current("");
    assert_eq!(library::history(&empty).unwrap(), [] as [_; 0]);
    assert_eq!(library::local_favorites(&empty).unwrap(), [] as [_; 0]);
    assert_eq!(library::local_favorite_count(&empty).unwrap(), 0);
}

#[test]
fn random_favorite_is_always_a_joined_gallery() {
    assert_eq!(library::random_local_favorite(&current("")).unwrap(), None);
    let orphan = current("INSERT INTO LOCAL_FAVORITES (GID,TIME) VALUES (5,1);");
    assert_eq!(library::random_local_favorite(&orphan).unwrap(), None);
    let copy = current(&format!(
        "{} INSERT INTO LOCAL_FAVORITES (GID,TIME) VALUES (1,1),(2,2),(9,3);",
        plain_rows(&[1, 2, 3])
    ));
    let mut seen = Vec::new();
    for _ in 0..64 {
        let gallery = library::random_local_favorite(&copy).unwrap().unwrap();
        assert!(gallery == plain(1) || gallery == plain(2));
        seen.push(gallery.gid);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, [1, 2]);
}

#[test]
fn progress_defaults_to_zero_and_wraps_to_32_bits() {
    let copy = current(&format!(
        "{} INSERT INTO PROGRESS (GID,PAGE) VALUES (2,4294967297),(1,12);",
        plain_rows(&[1, 2])
    ));
    assert_eq!(library::progress_page(&copy, 1).unwrap(), 12);
    assert_eq!(library::progress_page(&copy, 2).unwrap(), 1);
    assert_eq!(library::progress_page(&copy, 3).unwrap(), 0);
    let progress = |gid, page| Progress { gid, page };
    assert_eq!(
        library::progress(&copy).unwrap(),
        [progress(1, 12), progress(2, 1)]
    );
    // IFNULL covers a NULL page that DDL would refuse.
    let nullable = forged(
        "CREATE TABLE PROGRESS (GID INTEGER PRIMARY KEY, PAGE INTEGER);
         INSERT INTO PROGRESS VALUES (1, NULL);",
    );
    assert_eq!(library::progress_page(&nullable, 1).unwrap(), 0);
    assert_eq!(library::progress(&nullable), Err(Error::Corrupt));
}

#[test]
fn queries_run_only_on_the_current_eh_schema() {
    let previous = open(&copy_with(24, &plain_rows(&[1])));
    assert_eq!(library::galleries(&previous), Err(Error::UnsupportedSchema));
    assert_eq!(
        library::gallery(&previous, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(library::history(&previous), Err(Error::UnsupportedSchema));
    assert_eq!(
        library::local_favorites(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        library::local_favorite_count(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        library::is_local_favorite(&previous, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        library::random_local_favorite(&previous),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        library::progress_page(&previous, 1),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(library::progress(&previous), Err(Error::UnsupportedSchema));
}

#[test]
fn storage_classes_the_application_never_writes_fail_closed() {
    for values in [
        "(1,'t',NULL,NULL,NULL,0,NULL,NULL,'high',NULL,0,NULL,0)",
        "(1,'t',NULL,NULL,NULL,0,NULL,NULL,0,X'61',0,NULL,0)",
        "(1,'t',CAST(X'ff' AS TEXT),NULL,NULL,0,NULL,NULL,0,NULL,0,NULL,0)",
        "(1,'t',NULL,NULL,NULL,'x',NULL,NULL,0,NULL,0,NULL,0)",
        "(1,X'74',NULL,NULL,NULL,0,NULL,NULL,0,NULL,0,NULL,0)",
    ] {
        let copy = current(&format!(
            "INSERT INTO GALLERIES {GALLERY_COLUMNS} VALUES {values};"
        ));
        assert_eq!(library::galleries(&copy), Err(Error::Corrupt));
        assert_eq!(library::gallery(&copy, 1), Err(Error::Corrupt));
    }
    let time = current(&format!(
        "{} INSERT INTO HISTORY (GID,TIME) VALUES (1,'late');
         INSERT INTO LOCAL_FAVORITES (GID,TIME) VALUES (1,1.5);",
        plain_rows(&[1])
    ));
    assert_eq!(library::history(&time), Err(Error::Corrupt));
    assert_eq!(library::local_favorites(&time), Err(Error::Corrupt));
    let page = current(&format!(
        "{} INSERT INTO PROGRESS (GID,PAGE) VALUES (1,'one');",
        plain_rows(&[1])
    ));
    assert_eq!(library::progress_page(&page, 1), Err(Error::Corrupt));
    assert_eq!(library::progress(&page), Err(Error::Corrupt));
}

#[test]
fn forged_tables_under_a_valid_identity_fail_closed() {
    let missing = forged("CREATE TABLE other (x INTEGER);");
    assert_eq!(library::galleries(&missing), Err(Error::Unreadable));
    assert_eq!(library::gallery(&missing, 1), Err(Error::Unreadable));
    assert_eq!(library::history(&missing), Err(Error::Unreadable));
    assert_eq!(
        library::local_favorite_count(&missing),
        Err(Error::Unreadable)
    );
    assert_eq!(
        library::is_local_favorite(&missing, 1),
        Err(Error::Unreadable)
    );
    assert_eq!(library::progress_page(&missing, 1), Err(Error::Unreadable));
    // A missing mapped column fails the read.
    let narrow = forged(
        "CREATE TABLE GALLERIES (GID INTEGER PRIMARY KEY, TOKEN TEXT);
         INSERT INTO GALLERIES VALUES (1, 't');",
    );
    assert_eq!(library::galleries(&narrow), Err(Error::Corrupt));
    assert_eq!(library::gallery(&narrow, 1), Err(Error::Corrupt));
    assert_eq!(library::gallery(&narrow, 2), Ok(None));
}

#[test]
fn records_are_redacted() {
    let copy = current(&format!(
        "INSERT INTO GALLERIES {GALLERY_COLUMNS} VALUES
            (1,'private-marker','private-marker',NULL,NULL,0,NULL,NULL,0,'private-marker',0,NULL,0);
         INSERT INTO HISTORY (GID,TIME) VALUES (1,123456789);
         INSERT INTO PROGRESS (GID,PAGE) VALUES (1,987654);"
    ));
    let debug = format!(
        "{:?} {:?} {:?}",
        library::galleries(&copy).unwrap(),
        library::history(&copy).unwrap(),
        library::progress(&copy).unwrap()
    );
    for secret in ["private-marker", "123456789", "987654"] {
        assert!(!debug.contains(secret));
    }
    assert_eq!(
        debug,
        "[Gallery([redacted])] [TimeRecord([redacted])] [Progress([redacted])]"
    );
}

#[test]
fn batched_local_favorite_ids_and_read_pages_handle_empty_large_and_error_inputs() {
    let empty = current("");
    assert!(library::local_favorite_ids(&empty, &[]).unwrap().is_empty());
    assert!(library::read_pages(&empty, &[]).unwrap().is_empty());

    let total = 2_100_i64;
    let copy = current(&format!(
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO GALLERIES (GID,TOKEN,CATEGORY,RATING,FAVORITE_SLOT) SELECT x, 't' || x, 0, 0, 0 FROM n;
         WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO LOCAL_FAVORITES (GID,TIME) SELECT x, x FROM n WHERE x % 3 = 0;
         WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {total})
         INSERT INTO PROGRESS (GID,PAGE) SELECT x, x * 2 FROM n WHERE x % 5 = 0;"
    ));
    let query_gids: Vec<i64> = (1..=total + 50).collect();
    let fav_ids = library::local_favorite_ids(&copy, &query_gids).unwrap();
    let expected_favs: std::collections::HashSet<i64> =
        (1..=total).filter(|g| g % 3 == 0).collect();
    assert_eq!(fav_ids, expected_favs);

    let pages = library::read_pages(&copy, &query_gids).unwrap();
    let expected_pages: std::collections::HashMap<i64, i32> = (1..=total)
        .filter(|g| g % 5 == 0)
        .map(|g| (g, i32::try_from(g * 2).unwrap()))
        .collect();
    assert_eq!(pages, expected_pages);

    let nullable = forged(
        "CREATE TABLE PROGRESS (GID INTEGER PRIMARY KEY, PAGE INTEGER);
         INSERT INTO PROGRESS VALUES (1, NULL), (2, 7);",
    );
    let pages = library::read_pages(&nullable, &[1, 2, 3]).unwrap();
    assert_eq!(pages, std::collections::HashMap::from([(1, 0), (2, 7)]));

    let previous = open(&copy_with(24, &plain_rows(&[1])));
    assert_eq!(
        library::local_favorite_ids(&previous, &[1]),
        Err(Error::UnsupportedSchema)
    );
    assert_eq!(
        library::read_pages(&previous, &[1]),
        Err(Error::UnsupportedSchema)
    );

    let missing = forged("CREATE TABLE other (x INTEGER);");
    assert_eq!(
        library::local_favorite_ids(&missing, &[1]),
        Err(Error::Unreadable)
    );
    assert_eq!(library::read_pages(&missing, &[1]), Err(Error::Unreadable));

    let corrupt = current(&format!(
        "{} INSERT INTO PROGRESS (GID,PAGE) VALUES (1,'bad');",
        plain_rows(&[1])
    ));
    assert_eq!(library::read_pages(&corrupt, &[1]), Err(Error::Corrupt));
}
