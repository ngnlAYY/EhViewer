use super::{MAX_PATTERN_BYTES, compare, folding, register};
use rusqlite::{Connection, types::Value};

fn connection() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    register(&connection).unwrap();
    connection
}

fn like(sql: &str) -> Value {
    connection()
        .query_row(&format!("SELECT {sql}"), [], |row| row.get(0))
        .unwrap()
}

fn matches(string: &str, pattern: &str) -> bool {
    connection()
        .query_row("SELECT ?1 LIKE ?2", [string, pattern], |row| row.get(0))
        .unwrap()
}

fn error(sql: &str) -> String {
    connection()
        .query_row(&format!("SELECT {sql}"), [], |row| row.get::<_, Value>(0))
        .unwrap_err()
        .to_string()
}

#[test]
fn unicode_simple_case_folding_replaces_the_ascii_builtin() {
    let builtin = Connection::open_in_memory().unwrap();
    let ascii: bool = builtin
        .query_row("SELECT 'ÄÖÜ' LIKE 'äöü'", [], |row| row.get(0))
        .unwrap();
    assert!(!ascii);
    assert!(matches("ÄÖÜ", "äöü"));
    assert!(matches("abc", "ABC"));
    assert!(matches("Σίσυφος", "ΣΊΣΥΦΟΣ"));
    assert!(matches("\u{212A}", "k"));
    assert!(matches("\u{17F}", "S"));
    assert!(matches("\u{13A0}", "\u{AB70}"));
    assert!(matches("ß", "\u{1E9E}"));
    // Simple folding only: no multi-character or Turkic mappings.
    assert!(!matches("straße", "STRASSE"));
    assert!(!matches("\u{130}", "i"));
    assert!(!matches("\u{131}", "I"));
}

#[test]
fn wildcards_follow_icu_like_compare() {
    assert!(matches("abc", "a%"));
    assert!(matches("abc", "%C"));
    assert!(matches("abc", "a_c"));
    assert!(matches("日本", "_本"));
    assert!(!matches("ab", "a__"));
    assert!(matches("aXbXc", "%x%x%"));
    assert!(!matches("abc", "%b%d"));
    assert!(matches("aaaaab", "%a%a%b"));
    assert!(matches("abc", "%%_%"));
    assert!(!matches("", "%_"));
    assert!(matches("", "%"));
    assert!(!matches("a", ""));
    assert!(matches("a%c", "a%c"));
    // A '_' after '%' needs a character even at the end of the string.
    assert!(!matches("abc", "abc%_"));
}

#[test]
fn null_blob_integer_and_nul_operands_match_sqlite_value_text() {
    assert_eq!(like("NULL LIKE 'a'"), Value::Null);
    assert_eq!(like("'a' LIKE NULL"), Value::Null);
    assert_eq!(like("X'414243' LIKE 'abc'"), Value::Integer(1));
    assert_eq!(like("123 LIKE '12%'"), Value::Integer(1));
    assert_eq!(like("'abc' LIKE 12"), Value::Integer(0));
    // C strings end at the first NUL.
    assert_eq!(like("CAST(X'610062' AS TEXT) LIKE 'a'"), Value::Integer(1));
    assert_eq!(like("'a' LIKE CAST(X'610062' AS TEXT)"), Value::Integer(1));
    assert!(error("1.5 LIKE '1%'").contains("REAL"));
    assert!(error("'1' LIKE 1.5").contains("REAL"));
}

#[test]
fn utf8_is_read_like_sqlite_icu_read_utf8() {
    // Overlong, surrogate and noncharacter results become U+FFFD.
    for bytes in ["C080", "EDA080", "EFBFBE", "EFBFBF"] {
        assert_eq!(
            like(&format!(
                "CAST(X'EFBFBD' AS TEXT) LIKE CAST(X'{bytes}' AS TEXT)"
            )),
            Value::Integer(1),
            "{bytes}"
        );
    }
    // Values above U+10FFFF are kept, not replaced.
    assert_eq!(
        like("CAST(X'F7BFBFBF' AS TEXT) LIKE CAST(X'F7BFBFBF' AS TEXT)"),
        Value::Integer(1)
    );
    assert_eq!(
        like("CAST(X'EFBFBD' AS TEXT) LIKE CAST(X'F7BFBFBF' AS TEXT)"),
        Value::Integer(0)
    );
    // A stray continuation byte is its own value; lead bytes absorb every
    // continuation byte that follows.
    assert_eq!(
        like("CAST(X'80' AS TEXT) LIKE CAST(X'C280' AS TEXT)"),
        Value::Integer(1)
    );
    assert_eq!(
        like("CAST(X'C3A4' AS TEXT) LIKE CAST(X'C3A480' AS TEXT)"),
        Value::Integer(0)
    );
    assert_eq!(
        like("CAST(X'E697A5E69CAC' AS TEXT) LIKE '_本'"),
        Value::Integer(1)
    );
    assert_eq!(like("CAST(X'FF80' AS TEXT) LIKE '_'"), Value::Integer(1));
}

#[test]
fn escape_follows_icu_like_func() {
    assert_eq!(like("'a%c' LIKE 'a\\%c' ESCAPE '\\'"), Value::Integer(1));
    assert_eq!(like("'abc' LIKE 'a\\%c' ESCAPE '\\'"), Value::Integer(0));
    assert_eq!(like("'a_c' LIKE 'a!_c' ESCAPE '!'"), Value::Integer(1));
    assert_eq!(like("'abc' LIKE 'a!_c' ESCAPE '!'"), Value::Integer(0));
    assert_eq!(like("'a!c' LIKE 'a!!c' ESCAPE '!'"), Value::Integer(1));
    assert_eq!(like("'AÄ' LIKE 'aä' ESCAPE 'ä'"), Value::Integer(0));
    assert_eq!(like("'Aä' LIKE 'aää' ESCAPE 'ä'"), Value::Integer(1));
    // After '%', runs of '%' and '_' are read as wildcards even when escaping.
    assert_eq!(like("'ax' LIKE '%_x' ESCAPE '_'"), Value::Integer(1));
    assert_eq!(like("'a' LIKE 'a' ESCAPE NULL"), Value::Null);
    // An integer escape is its text; a trailing escape leaves the string unmatched.
    assert_eq!(like("'5' LIKE '55' ESCAPE 5"), Value::Integer(1));
    assert_eq!(like("'5' LIKE '5' ESCAPE 5"), Value::Integer(0));
    for escape in ["''", "'ab'", "X'FF'"] {
        assert!(
            error(&format!("'a' LIKE 'a' ESCAPE {escape}")).contains("single character"),
            "{escape}"
        );
    }
}

#[test]
fn long_patterns_are_bounded_and_never_recurse_natively() {
    let limit = "a".repeat(50_000);
    assert!(matches(&limit, &limit));
    let over = "a".repeat(50_001);
    let message = connection()
        .query_row("SELECT 'a' LIKE ?1", [over.as_str()], |row| {
            row.get::<_, bool>(0)
        })
        .unwrap_err()
        .to_string();
    assert!(message.contains("pattern too complex"));
    // 20,000 nested '%' loops: an explicit stack, not 20,000 native frames.
    let pattern = "%a".repeat(20_000);
    assert!(matches(&"a".repeat(20_000), &pattern));
    assert!(matches(&"ba".repeat(20_000), &pattern));
}

#[test]
fn folding_table_is_sorted_and_never_identity() {
    assert_eq!(folding::SIMPLE.len(), 1_484);
    for pair in folding::SIMPLE.windows(2) {
        assert!(pair[0].0 < pair[1].0);
    }
    for (source, target) in folding::SIMPLE {
        assert_ne!(source, target);
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

/// Cases produced by `tools/parity/icu-like/verify.py` from `SQLite` 3.55.0's
/// own `icuLikeCompare` linked against ICU 76.
#[test]
fn matches_the_c_icu_like_compare() {
    let mut count = 0;
    for line in include_str!("cases.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [pattern, string, escape, expected] = fields[..] else {
            panic!("malformed case {line}");
        };
        let escape = u32::from_str_radix(escape, 16).unwrap();
        assert_eq!(
            compare(&hex(pattern), &hex(string), escape),
            expected == "1",
            "{line}"
        );
        count += 1;
    }
    assert_eq!(count, 1_510);
}

#[test]
fn the_public_matcher_answers_like_the_registered_function() {
    for (pattern, string) in [
        ("%ctio%", "Fiction"),
        ("%ÄÖ%", "xäöy"),
        ("%a_c%", "abc"),
        ("%a_c%", "ac"),
        ("%100%%", "100 %"),
        ("%x%", "abc"),
    ] {
        assert_eq!(
            super::matches(pattern, string),
            matches(string, pattern),
            "{pattern} {string}"
        );
    }
    let long = "%".repeat(MAX_PATTERN_BYTES + 1);
    assert!(!super::matches(&long, "a"));
    assert!(super::matches(&long[1..], "a"));
}
