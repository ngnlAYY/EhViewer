//! Schema comparison rules on hand-made values and on real `PRAGMA` output.

use super::{
    Affinity, IndexInfo, Mismatch, affinity, default_value_equals, fts_options, same_set,
    surrounded, text_whitespace, validate,
};
use ehviewer_database::schema::{Database, schemas};
use rusqlite::Connection;

fn current(database: Database, extra: &str) -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    for statement in schemas(database).last().unwrap().ddl {
        connection.execute_batch(statement).unwrap();
    }
    connection.execute_batch(extra).unwrap();
    connection
}

fn index(name: &str, columns: &[&str]) -> IndexInfo {
    IndexInfo {
        name: name.to_owned(),
        unique: false,
        columns: columns.iter().map(|&c| c.to_owned()).collect(),
        orders: columns.iter().map(|_| "ASC".to_owned()).collect(),
    }
}

#[test]
fn affinity_follows_the_declared_type_rules_not_sqlite() {
    for (column_type, expected) in [
        ("INTEGER", Affinity::Integer),
        ("bigint", Affinity::Integer),
        ("POINT", Affinity::Integer),
        ("CHARINT", Affinity::Integer),
        ("\u{131}nt", Affinity::Integer),
        ("VARCHAR(10)", Affinity::Text),
        ("clob", Affinity::Text),
        ("BLOB", Affinity::Blob),
        ("double precision", Affinity::Real),
        ("FLOAT", Affinity::Real),
        ("", Affinity::Numeric),
        ("DECIMAL", Affinity::Numeric),
    ] {
        assert_eq!(affinity(column_type), expected, "{column_type}");
    }
}

#[test]
fn defaults_lose_one_layer_of_parentheses_on_the_entity_side_only() {
    assert!(surrounded("()") && surrounded("(0)") && surrounded("((0))"));
    for value in ["", "(", "(a)(b)", "a(0)", "(')')"] {
        assert!(!surrounded(value), "{value}");
    }
    assert!(default_value_equals("0", Some("0")));
    assert!(default_value_equals("(0)", Some("0")));
    assert!(default_value_equals("( 0 )", Some("0")));
    assert!(default_value_equals("((0))", Some("(0)")));
    assert!(default_value_equals("(\u{a0}0)", Some("0")));
    assert!(default_value_equals("(\u{85}0)", Some("\u{85}0")));
    assert!(!default_value_equals("0", Some("(0)")));
    assert!(!default_value_equals("((0))", Some("0")));
    assert!(!default_value_equals("(0)", None));
    assert!(text_whitespace('\u{1c}') && text_whitespace('\u{3000}'));
    assert!(!text_whitespace('\u{85}') && !text_whitespace('a'));
}

#[test]
fn fts_options_are_parsed_from_the_create_statement() {
    let options = |statement: &str| {
        fts_options(statement).map(|parsed| {
            parsed
                .iter()
                .map(String::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        options("CREATE VIRTUAL TABLE `T` USING FTS4(`A` TEXT, content=`GALLERIES`)"),
        Some(vec!["content=`GALLERIES`".to_owned()])
    );
    assert_eq!(
        options(
            "fts4(a, tokenize=porter, content=\"x,y\", prefix='2,4', notindexed=[a,b], \
             order=DESC, compress=zip, uncompress=unzip, matchinfo=fts3, languageid=l, TOKENIZE=x)"
        ),
        Some(
            [
                "tokenize=porter",
                "content=\"x,y\"",
                "prefix='2,4'",
                "notindexed=[a,b]",
                "order=DESC",
                "compress=zip",
                "uncompress=unzip",
                "matchinfo=fts3",
                "languageid=l",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
    assert_eq!(
        options("fts4(tokenize=a, tokenize=a)"),
        Some(vec!["tokenize=a".to_owned()])
    );
    assert_eq!(
        options("fts4(\u{1}tokenize=a\u{1}, x)"),
        Some(vec!["tokenize=a".to_owned()])
    );
    assert_eq!(options("fts4(x, \u{1}tokenize=a)"), Some(Vec::new()));
    assert_eq!(
        options("fts4(x,\u{a0}tokenize=a)"),
        Some(vec!["tokenize=a".to_owned()])
    );
    assert_eq!(options("fts4(\u{a0}tokenize=a, x)"), Some(Vec::new()));
    assert_eq!(options("fts4(\"a\"\"b,` tokenize=a)"), Some(Vec::new()));
    assert_eq!(options("tokenize=a)"), Some(vec!["tokenize=a".to_owned()]));
    assert_eq!(options(""), Some(Vec::new()));
    assert_eq!(options("abc"), None);
    assert_eq!(options("x)("), None);
}

#[test]
fn index_names_starting_with_the_default_prefix_are_interchangeable() {
    let label = index("index_DOWNLOADS_LABEL", &["LABEL"]);
    assert!(label.same(&index("index_other", &["LABEL"])));
    assert!(!label.same(&index("custom", &["LABEL"])));
    assert!(!index("custom", &["LABEL"]).same(&label));
    assert!(index("custom", &["LABEL"]).same(&index("custom", &["LABEL"])));
    assert!(!label.same(&index("index_x", &["TIME"])));
    let found = [index("index_a", &["LABEL"]), index("index_b", &["LABEL"])];
    assert!(same_set(
        std::slice::from_ref(&label),
        &found,
        IndexInfo::same
    ));
    assert!(!same_set(
        &found[..1],
        &[index("custom", &["LABEL"])],
        IndexInfo::same
    ));
}

#[test]
fn current_schemas_validate_and_the_first_difference_is_named() {
    for database in [Database::Eh, Database::Search] {
        assert_eq!(validate(&current(database, ""), database).unwrap(), Ok(()));
    }
    let mismatch = |extra: &str| validate(&current(Database::Eh, extra), Database::Eh).unwrap();
    // Accepted: another declared type of the same affinity, a renamed
    // default-prefixed index, extra non-`CREATE INDEX` indices and triggers.
    assert_eq!(
        mismatch(
            "DROP INDEX index_DOWNLOADS_LABEL;
             CREATE INDEX index_renamed ON DOWNLOADS (LABEL);
             CREATE TRIGGER t AFTER INSERT ON FILTER BEGIN SELECT 1; END;"
        ),
        Ok(())
    );
    let galleries = Mismatch {
        table: "GALLERIES",
        entity: "com.ehviewer.core.database.model.GalleryEntity",
    };
    assert_eq!(
        mismatch("ALTER TABLE GALLERIES ADD COLUMN EXTRA TEXT"),
        Err(galleries)
    );
    assert_eq!(
        mismatch("CREATE INDEX extra ON DOWNLOADS (STATE)"),
        Err(Mismatch {
            table: "DOWNLOADS",
            entity: "com.ehviewer.core.database.model.DownloadEntity",
        })
    );
    assert_eq!(
        mismatch(
            "DROP TABLE GALLERIES_FTS;
             CREATE VIRTUAL TABLE GALLERIES_FTS USING FTS4(TITLE, TITLE_JPN, SIMPLE_TAGS, content=`GALLERIES`, tokenize=porter)"
        ),
        Err(Mismatch {
            table: "GALLERIES_FTS",
            entity: "com.ehviewer.core.database.model.GalleryFtsEntity",
        })
    );
    assert_eq!(
        galleries.to_string(),
        "database table GALLERIES does not match com.ehviewer.core.database.model.GalleryEntity"
    );
}
