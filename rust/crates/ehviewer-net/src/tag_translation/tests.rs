use super::*;

const CACHED: &str = r#"{"n":{"female":"女性","male":"男性"},"f":{"zz":"同","aa":"同","big aa":"别名","other":"aa 提示","empty":"  "},"m":{"aa":"男性"},"a":{"artist":"作者"}}"#;
fn index() -> TagIndex {
    TagIndex::parse(CACHED.as_bytes(), false).unwrap()
}
fn query(keyword: &str, translate: bool, limit: usize) -> Query {
    Query {
        keyword: keyword.to_owned(),
        translate,
        limit,
    }
}
#[test]
fn parses_remote_and_cached_dictionaries_and_looks_up_trimmed_names() {
    let raw = r#"{"ignored":true,"data":[{"namespace":"rows","data":{"female":{"name":" 女 ","intro":"ignored"}}},{"namespace":"female","data":{"aa":{"name":"  提示  "}}}]}"#;
    let raw = TagIndex::parse(raw.as_bytes(), true).unwrap();
    assert_eq!(raw.translation("n", "female"), Some("女"));
    assert_eq!(raw.translation("f", "aa"), Some("提示"));
    assert_eq!(index().translation("f", "empty"), None);
    assert_eq!(index().translation("absent", "aa"), None);
    assert_eq!(index().translation("f", "absent"), None);
    let whitespace = TagIndex::parse(
        "{\"f\":{\"x\":\"\\u001c x \\u00a0\",\"y\":\"\\u0085\"}}".as_bytes(),
        false,
    )
    .unwrap();
    assert_eq!(whitespace.translation("f", "x"), Some("x"));
    assert_eq!(whitespace.translation("f", "y"), Some("\u{0085}"));
}
#[test]
#[allow(clippy::float_cmp, reason = "scores are exact single-precision values")]
fn preserves_prefix_order_specific_order_word_and_translated_matches() {
    let index = index();
    let rows = index.suggest(&query("-~tag:weak:f:aa", true, 50));
    assert_eq!(
        rows.iter().map(|row| row.tag.as_str()).collect::<Vec<_>>(),
        [
            "-~tag:weak:f:aa",
            "-~tag:weak:f:other",
            "-~tag:weak:f:big aa"
        ]
    );
    assert_eq!(
        rows.iter().map(|row| row.score).collect::<Vec<_>>(),
        [2.0, 5.0, 12.0]
    );
    assert_eq!(rows[0].hint.as_deref(), Some("同"));
    let rows = index.suggest(&query("female:aa", false, 50));
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.hint.is_none()));
    assert_eq!(index.suggest(&query("tag:weak:", true, 50)), []);
    assert_eq!(index.suggest(&query("aa", false, 0)), []);
}
#[test]
#[allow(clippy::float_cmp, reason = "scores are exact single-precision values")]
fn weights_global_rows_and_preserves_ties_and_last_value_duplicates() {
    let rows = index().suggest(&query("aa", false, 50));
    assert_eq!(
        rows.iter().map(|row| row.tag.as_str()).collect::<Vec<_>>(),
        ["f:aa", "m:aa", "f:big aa"]
    );
    assert_eq!(rows[0].score, 2.0 / 9.0);
    assert_eq!(index().suggest(&query("fe", true, 50))[0].tag, "female:");
    let duplicate =
        r#"{"f":{"bb":"first","aa":"x","bb":"last"},"m":{"bb":"m"},"f":{"dd":"d","cc":"c"}}"#;
    let index = TagIndex::parse(duplicate.as_bytes(), false).unwrap();
    assert_eq!(index.translation("f", "bb"), None);
    assert_eq!(index.suggest(&query("", false, 50)), []);
    let same = TagIndex::parse(
        r#"{"f":{"zz":"hint","aa":"hint","zz":"last"}}"#.as_bytes(),
        false,
    )
    .unwrap();
    assert_eq!(same.translation("f", "zz"), Some("last"));
    assert_eq!(same.suggest(&query("f:h", true, 50))[0].tag, "f:aa");
    let tied = TagIndex::parse(r#"{"f":{"zz":"hint","aa":"hint"}}"#.as_bytes(), false).unwrap();
    assert_eq!(tied.suggest(&query("f:h", true, 1))[0].tag, "f:zz");
}
#[test]
#[allow(clippy::float_cmp, reason = "scores are exact single-precision values")]
fn handles_case_utf16_lengths_unknown_namespaces_and_all_weights() {
    let names = [
        "rows",
        "artist",
        "cosplayer",
        "character",
        "female",
        "group",
        "language",
        "location",
        "male",
        "mixed",
        "other",
        "parody",
        "reclass",
    ];
    let data = names
        .iter()
        .map(|name| {
            format!("{{\"namespace\":\"{name}\",\"data\":{{\"Aa😀\":{{\"name\":\"hint\"}}}}}}")
        })
        .collect::<Vec<_>>()
        .join(",");
    let index = TagIndex::parse(format!("{{\"data\":[{data}]}}").as_bytes(), true).unwrap();
    let rows = index.suggest(&query("AA", false, 50));
    assert_eq!(rows.len(), names.len());
    assert_eq!(rows[0].tag, "Aa😀:");
    assert_eq!(index.suggest(&query("artist:aa", false, 50))[0].score, 4.0);
    assert_eq!(index.suggest(&query("absent:AA", false, 50)), [] as [_; 0]);
    assert_eq!(index.suggest(&query("n:AA", false, 50)), [] as [_; 0]);
    assert_eq!(simple_fold('ß'), 'ß');
    let folded = |query: &str| query.chars().map(simple_fold).collect::<Vec<_>>();
    assert!(starts_folded("İST", &folded("ist")));
    assert!(starts_folded("Σ", &folded("ς")));
    assert!(!starts_folded("a", &folded("aa")));
}
#[test]
fn namespaces_name_their_dictionary_prefix() {
    assert_eq!(super::namespace("female"), Some("f"));
    assert_eq!(super::namespace("rows"), Some("n"));
    assert_eq!(super::namespace("nothing"), None);
}

#[test]
fn empty_and_malformed_inputs_are_fixed_body_free_failures() {
    assert_eq!(
        TagIndex::parse(b"{}".as_slice(), false)
            .unwrap()
            .suggest(&query("x", true, 50)),
        [] as [_; 0]
    );
    for input in ["", "[]", "null", "{", "{\"f\":null}", "{\"f\":{\"x\":[]}}"] {
        assert_eq!(
            TagIndex::parse(input.as_bytes(), false).unwrap_err(),
            invalid()
        );
    }
    for input in [
        "{}",
        "{\"data\":[{\"namespace\":\"secret-unknown\",\"data\":{}}]}",
        "{\"data\":[{\"namespace\":\"female\",\"data\":{\"x\":{}}}]}",
    ] {
        assert_eq!(
            TagIndex::parse(input.as_bytes(), true).unwrap_err(),
            invalid()
        );
    }
}
#[test]
fn remote_duplicates_and_field_budgets_keep_the_last_duplicate() {
    let raw = r#"{"data":[{"namespace":"female","data":{"aa":{"name":"old"}}},{"namespace":"female","data":{"bb":{"name":"new"}}}]}"#;
    let index = TagIndex::parse(raw.as_bytes(), true).unwrap();
    assert_eq!(index.translation("f", "aa"), None);
    assert_eq!(index.translation("f", "bb"), Some("new"));
    for source in [
        format!("{{\"{}\":{{}}}}", "x".repeat(129)),
        format!("{{\"f\":{{\"{}\":\"hint\"}}}}", "x".repeat(4097)),
        format!("{{\"f\":{{\"x\":\"{}\"}}}}", "x".repeat(64 * 1024 + 1)),
    ] {
        assert_eq!(
            TagIndex::parse(source.as_bytes(), false).unwrap_err(),
            invalid()
        );
    }
}
#[test]
fn suggests_from_the_checked_in_dictionary() {
    let index = TagIndex::parse(
        include_bytes!("../../test_data/tag_translation.json").as_slice(),
        false,
    )
    .unwrap();
    let rows = index.suggest(&query("f:aa", true, 15));
    assert_eq!(
        rows,
        vec![TagSuggestion {
            tag: "f:aa".to_owned(),
            hint: Some("同".to_owned()),
            score: 2.0,
        }]
    );
}

/// Counts the reads that reach the source.
struct Counted<'a> {
    input: &'a [u8],
    reads: &'a mut usize,
}

impl std::io::Read for Counted<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        *self.reads += 1;
        self.input.read(buffer)
    }
}

#[test]
fn the_source_is_read_in_blocks() {
    let input = format!(r#"{{"f":{{"a":"{}"}}}}"#, "x".repeat(4000));
    let mut reads = 0;
    let source = Counted {
        input: input.as_bytes(),
        reads: &mut reads,
    };
    TagIndex::parse(source, false).unwrap();
    assert!(reads < 16, "{reads} reads");
}

#[test]
fn input_bounds_are_enforced() {
    let cached = CACHED.as_bytes();
    let length = cached.len() as u64;
    assert!(TagIndex::parse_within(cached, false, length).is_ok());
    assert_eq!(
        TagIndex::parse_within(cached, false, length - 1).unwrap_err(),
        invalid()
    );
    let endless = std::io::repeat(b' ');
    assert_eq!(
        TagIndex::parse_within(endless, false, 1024).unwrap_err(),
        invalid()
    );
}

#[test]
fn the_range_folded_without_a_case_mapping_has_none() {
    for value in '\u{3000}'..='\u{9fff}' {
        assert_eq!(simple_fold(value), value);
        assert!(value.to_uppercase().eq([value]), "{value:?}");
        assert!(value.to_lowercase().eq([value]), "{value:?}");
    }
}
