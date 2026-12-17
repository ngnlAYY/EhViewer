use super::*;

#[test]
fn a_title_tag_marks_the_language() {
    assert_eq!(infer_language(Some("[ENG]"), None), Some("EN".into()));
}

#[test]
fn tags_and_all_title_rules_preserve_order_and_unicode_case() {
    for (index, name) in TAGS.iter().enumerate() {
        assert_eq!(
            infer_language(None, Some(&[format!("language:{name}")])),
            Some(CODES[index].to_owned())
        );
    }
    let cases = [
        "[ENG]",
        "（CHINESE）",
        "[ESPAÑOL]",
        "[KOREA]",
        "[RUS]",
        "[FR]",
        "[PORTUGUESE",
        "[THAI ภาษาไทย]",
        "[GERMAN]",
        "[ITALIANO]",
        "[VIETNAMESE Tiếng Việt]",
        "[POLISH]",
        "[HUN]",
        "[DUTCH]",
    ];
    for (index, title) in cases.iter().enumerate() {
        assert_eq!(
            infer_language(Some(title), None),
            Some(CODES[index].to_owned()),
            "{title}"
        );
    }
    for (index, title) in [
        "英訳",
        "中国翻訳",
        "スペイン翻訳",
        "韓国翻訳",
        "ロシア翻訳",
        "フランス翻訳",
        "ポルトガル翻訳",
        "タイ翻訳",
        "ドイツ翻訳",
        "イタリア翻訳",
        "ベトナム翻訳",
        "ポーランド翻訳",
        "ハンガリー翻訳",
        "オランダ翻訳",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            infer_language(Some(title), None),
            Some(CODES[index].to_owned())
        );
    }
    assert_eq!(
        infer_language(Some("[ENG] [CHINESE]"), None),
        Some("EN".to_owned())
    );
    assert_eq!(
        infer_language(
            Some("[ENG]"),
            Some(&[
                "language:unknown".into(),
                "language:chinese".into(),
                "language:english".into()
            ])
        ),
        Some("ZH".into())
    );
    assert_eq!(
        infer_language(Some("[ENG]"), Some(&["Language:chinese".into()])),
        Some("EN".into())
    );
    assert_eq!(infer_language(Some("[ENG]"), Some(&[])), Some("EN".into()));
    assert_eq!(infer_language(None, None), None);
    assert_eq!(infer_language(Some("unrecognized"), None), None);
    assert_eq!(infer_language(Some("[ſPANISH]"), None), Some("ES".into()));
    assert_eq!(infer_language(Some("[İTALIAN]"), None), Some("IT".into()));
}
#[test]
fn eligibility_exhausts_all_boolean_combinations() {
    for flags in 0..64 {
        let facts = MetadataFacts {
            filter: flags & 1 != 0,
            needs_tags: flags & 2 != 0,
            has_tags: flags & 4 != 0,
            show_pages: flags & 8 != 0,
            has_pages: flags & 16 != 0,
            has_rated: flags & 32 != 0,
        };
        let expected = (facts.filter && facts.needs_tags && !facts.has_tags)
            || (facts.show_pages && !facts.has_pages)
            || facts.has_rated;
        assert_eq!(facts.needs_metadata(), expected);
    }
}

#[test]
fn detail_language_labels_are_the_exact_capitalized_names() {
    assert_eq!(detail_language_code("English"), Some("EN"));
    assert_eq!(detail_language_code("Dutch"), Some("NL"));
    assert_eq!(detail_language_code("Vietnamese"), Some("VI"));
    assert_eq!(detail_language_code("english"), None);
    assert_eq!(detail_language_code("ENGLISH"), None);
    assert_eq!(detail_language_code("Klingon"), None);
    assert_eq!(detail_language_code(""), None);
}

#[test]
fn the_language_filter_names_its_tags_in_order() {
    assert_eq!(LANGUAGE_COUNT, 14);
    assert_eq!(language_tag(0).as_deref(), Some("language:english"));
    assert_eq!(language_tag(1).as_deref(), Some("language:chinese"));
    assert_eq!(language_tag(13).as_deref(), Some("language:dutch"));
    assert_eq!(language_tag(14), None);
    assert_eq!(language_tag(-1), None);
}
