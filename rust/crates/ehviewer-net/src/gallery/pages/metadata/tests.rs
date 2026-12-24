use crate::Error;
use ehviewer_domain::contracts::{GalleryMetadataBatch, GalleryMetadataItem};
use ehviewer_domain::gallery_versions::{CurrentVersion, VersionAnswers, VersionFact, VersionKey};

use super::{INVALID_RESPONSE, parse, parse_versions};
use crate::text::unescape_site_entities;

const RESPONSE: &str = include_str!("../../../../test_data/gallery_metadata.json");
#[test]
fn parses_and_normalizes_the_offline_fixture() {
    let batch = parse(RESPONSE).expect("checked-in gallery metadata should parse");
    assert_eq!(batch.items.len(), 2);
    assert_eq!(
        batch.items[0],
        GalleryMetadataItem {
            gallery_id: 101,
            title: "Rock & Roll &unknown; &lt;".to_owned(),
            title_japanese: "日本 <特集> \"一\"".to_owned(),
            category: 0x8,
            thumbnail_key: "ab/c.jpg".to_owned(),
            uploader: Some("Alice 'A' × &mystery;".to_owned()),
            posted: 1_700_000_000,
            rating: 4.75,
            tags: vec!["language:english".to_owned(), "artist:sample".to_owned()],
            page_count: 12,
            current: CurrentVersion::Absent,
        }
    );
    let second = &batch.items[1];
    assert_eq!(second.gallery_id, -7);
    assert_eq!(second.category, 0x800);
    assert_eq!(second.thumbnail_key, "key.jpg");
    assert_eq!(second.uploader, None);
    assert_eq!(second.rating.to_bits(), (-0.0_f32).to_bits());
    assert_eq!(second.page_count, i32::MIN);
}

#[test]
fn accepts_empty_batches_unknown_fields_and_preserves_item_order_and_duplicates() {
    assert_eq!(
        parse(r#"{"gmetadata":[],"ignored":true}"#)
            .expect("empty metadata should remain a success"),
        GalleryMetadataBatch { items: Vec::new() }
    );
    let input = format!(
        r#"{{"gmetadata":[{},{}]}}"#,
        raw_item(9, "first", "misc", "first.jpg", "null", "0", 1),
        raw_item(9, "second", "MISC", "second.jpg", "null", "5", 2),
    );
    let batch = parse(&input).expect("duplicates should remain source ordered");
    assert_eq!(
        batch
            .items
            .iter()
            .map(|item| item.gallery_id)
            .collect::<Vec<_>>(),
        [9, 9]
    );
    assert_eq!(
        batch
            .items
            .iter()
            .map(|item| item.title.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert_eq!(batch.items[1].rating.to_bits(), 5.0_f32.to_bits());
}

#[test]
fn duplicate_json_fields_use_the_last_value() {
    let input = r#"{"gmetadata":[{"gid":1,"gid":2,"title":"old","title":"new","title_jpn":"","category":"misc","thumb":"old","thumb":"https://ehgt.org/new","uploader":null,"posted":1,"posted":2,"filecount":3,"filecount":4,"rating":1,"rating":2,"tags":[],"tags":["last"]}]}"#;
    let item = parse(input)
        .expect("last duplicate fields should win")
        .items
        .remove(0);
    assert_eq!(item.gallery_id, 2);
    assert_eq!(item.title, "new");
    assert_eq!(item.thumbnail_key, "new");
    assert_eq!(item.posted, 2);
    assert_eq!(item.page_count, 4);
    assert_eq!(item.rating.to_bits(), 2.0_f32.to_bits());
    assert_eq!(item.tags, ["last"]);
}

#[test]
fn preserves_the_exact_known_entity_category_and_thumbnail_rules() {
    assert_eq!(
        unescape_site_entities("&amp;&lt;&gt;&quot;&#039;&nbsp;&times;&unknown;&amp;lt; plain"),
        "&<>\"' ×&unknown;&lt; plain"
    );
    let cases = [
        ("misc", 0x1),
        ("Doujinshi", 0x2),
        ("MANGA", 0x4),
        ("ArtistCG", 0x8),
        ("Artist CG Sets", 0x8),
        ("Game CG", 0x10),
        ("Image Sets", 0x20),
        ("Cosplay", 0x40),
        ("Asian Porn", 0x80),
        ("Non-H", 0x100),
        ("Western", 0x200),
        ("Private", 0x400),
        (" misc ", 0x800),
        ("unknown", 0x800),
    ];
    for (index, (category, expected)) in cases.into_iter().enumerate() {
        let input = format!(
            r#"{{"gmetadata":[{}]}}"#,
            raw_item(
                i64::try_from(index).expect("small case index should fit i64"),
                "",
                category,
                "relative.jpg",
                "null",
                "0",
                0,
            ),
        );
        assert_eq!(
            parse(&input).expect("category alias should parse").items[0].category,
            expected
        );
    }
    for (source, expected) in [
        ("https://ehgt.org/a.jpg", "a.jpg"),
        ("https://ehgt.org/t/a.jpg", "t/a.jpg"),
        ("https://s.exhentai.org/t/b.jpg", "b.jpg"),
        ("https://s.exhentai.org/c.jpg", "c.jpg"),
        ("t/relative.jpg", "t/relative.jpg"),
        ("relative.jpg", "relative.jpg"),
    ] {
        let input = format!(
            r#"{{"gmetadata":[{}]}}"#,
            raw_item(1, "", "misc", source, "null", "0", 0),
        );
        assert_eq!(
            parse(&input).expect("thumbnail variant should parse").items[0].thumbnail_key,
            expected
        );
    }
}

#[test]
fn rejects_every_invalid_shape_with_one_body_free_error() {
    let secret = "sensitive-gallery-token";
    let valid = raw_item(1, "title", "misc", "thumb", "null", "4.5", 1);
    let wrap = |item: String| format!(r#"{{"gmetadata":[{item}]}}"#);
    let inputs = [
        String::new(),
        "null".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        r#"{"gmetadata":null}"#.to_owned(),
        r#"{"gmetadata":{}}"#.to_owned(),
        r#"{"gmetadata":[null]}"#.to_owned(),
        r#"{"gmetadata":[{}]}"#.to_owned(),
        wrap(valid.replace(r#""gid":1"#, r#""gid":9223372036854775808"#)),
        wrap(valid.replace(r#""filecount":1"#, r#""filecount":2147483648"#)),
        wrap(valid.replace(r#""rating":4.5"#, r#""rating":1e39"#)),
        wrap(valid.replace(r#""tags":[]"#, r#""tags":[1]"#)),
        wrap(valid.replace(r#""uploader":null"#, r#""uploader":1"#)),
        format!(r#"{{"error":"{secret}"}}"#),
    ];
    for input in inputs {
        let error = parse(&input).expect_err("invalid gallery metadata should fail");
        assert_eq!(error, Error::Other(INVALID_RESPONSE.to_owned()));
        assert!(!error.to_string().contains(secret));
    }
}

#[test]
fn accepts_quoted_numeric_ratings() {
    let input = format!(
        r#"{{"gmetadata":[{}]}}"#,
        raw_item(1, "title", "misc", "thumb", "null", r#""4.5""#, 1),
    );
    let item = parse(&input)
        .expect("quoted API numeric ratings should parse")
        .items
        .remove(0);
    assert_eq!(item.rating.to_bits(), 4.5_f32.to_bits());

    let lenient = r#"{"extra":1,"gmetadata":[{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"thumb","uploader":null,"posted":"12","filecount":-3,"rating":-1,"tags":[],"ignored":{"k":1}}]}"#;
    let parsed = parse(lenient).expect("lenient numbers and unknown fields should parse");
    assert_eq!(parsed.items[0].posted, 12);
    assert_eq!(parsed.items[0].page_count, -3);
    assert_eq!(parsed.items[0].rating.to_bits(), (-1.0_f32).to_bits());

    let valid = raw_item(1, "title", "misc", "thumb", "null", "4.5", 1);
    let wrap = |item: String| format!(r#"{{"gmetadata":[{item}]}}"#);
    for bad in [
            wrap(valid.replace(r#""posted":0"#, r#""posted":true"#)),
            wrap(valid.replace(r#""posted":0"#, r#""posted":"bad""#)),
            wrap(valid.replace(r#""posted":0"#, r#""posted":18446744073709551615"#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":true"#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":"NaN""#)),
            wrap(valid.replace(r#""rating":4.5"#, r#""rating":"not_a_float""#)),
            wrap(r#"{"gid":1,"title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","thumb":"t","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","posted":0,"filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","filecount":1,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"rating":4.5,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"tags":[]}"#.to_owned()),
            wrap(r#"{"gid":1,"title":"t","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":4.5}"#.to_owned()),
            r#"{"gmetadata":[123]}"#.to_owned(),
            r#"{"gmetadata":"x"}"#.to_owned(),
        ] {
            let err = parse(&bad).expect_err("invalid lenient/shape should fail");
            assert_eq!(err, Error::Other(INVALID_RESPONSE.to_owned()));
        }
}

fn newest() -> VersionKey {
    VersionKey {
        gallery_id: 2_924_387,
        token: "aa28f4a72a".to_owned(),
    }
}

/// The `current_*` members of an item and what they say.
fn current_cases() -> Vec<(&'static str, CurrentVersion)> {
    let newer = CurrentVersion::Newer(newest());
    let unreadable = CurrentVersion::Unreadable;
    vec![
        ("", CurrentVersion::Absent),
        (
            r#","current_gid":"2924387","current_key":"aa28f4a72a""#,
            newer.clone(),
        ),
        (
            r#","current_gid":2924387,"current_key":"aa28f4a72a""#,
            newer.clone(),
        ),
        (
            r#","current_gid":0,"current_gid":2924387,"current_key":"aa28f4a72a""#,
            newer,
        ),
        (r#","current_gid":"2924387""#, unreadable.clone()),
        (r#","current_key":"aa28f4a72a""#, unreadable.clone()),
        (
            r#","current_gid":null,"current_key":null"#,
            unreadable.clone(),
        ),
        (
            r#","current_gid":"next","current_key":"aa""#,
            unreadable.clone(),
        ),
        (
            r#","current_gid":[[1]],"current_key":"aa""#,
            unreadable.clone(),
        ),
        (
            r#","current_gid":2.5,"current_key":"aa""#,
            unreadable.clone(),
        ),
        (
            r#","current_gid":18446744073709551615,"current_key":"aa""#,
            unreadable.clone(),
        ),
        (r#","current_gid":3,"current_key":7"#, unreadable.clone()),
        (r#","current_gid":3,"current_key":"""#, unreadable.clone()),
        (
            r#","current_gid":-3,"current_key":"aa""#,
            unreadable.clone(),
        ),
        // The item's own identifier.
        (r#","current_gid":1,"current_key":"aa""#, unreadable),
    ]
}

#[test]
fn a_record_names_the_newest_version_without_ever_failing_the_batch() {
    // Valid JSON that no [`serde_json::Value`] can hold.
    let nested = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let unrepresentable = [
        r#","current_gid":1e400,"current_key":"aa""#.to_owned(),
        r#","current_gid":3,"current_key":"\ud800""#.to_owned(),
        format!(r#","current_gid":{nested},"current_key":"aa""#),
    ];
    let cases = current_cases()
        .into_iter()
        .map(|(members, expected)| (members.to_owned(), expected))
        .chain(unrepresentable.map(|members| (members, CurrentVersion::Unreadable)));
    for (members, expected) in cases {
        let item = raw_item(1, "title", "misc", "thumb", "null", "4.5", 1)
            .replace(r#""tags":[]"#, &format!(r#""tags":[]{members}"#));
        let batch = parse(&format!(r#"{{"gmetadata":[{item}]}}"#)).expect(&members);
        assert_eq!(batch.items[0].current, expected, "{members}");
    }
}

#[test]
fn version_answers_need_only_the_identifier_of_each_item() {
    for (members, current) in current_cases() {
        let answers =
            parse_versions(&format!(r#"{{"gmetadata":[{{"gid":1{members}}}]}}"#)).expect(members);
        let expected = match current {
            CurrentVersion::Absent => vec![VersionFact::Latest { gallery_id: 1 }],
            CurrentVersion::Newer(newest) => vec![VersionFact::Replaced {
                gallery_id: 1,
                newest,
            }],
            CurrentVersion::Unreadable => Vec::new(),
        };
        assert_eq!(answers.facts, expected, "{members}");
        assert_eq!(answers.refused, [] as [i64; 0], "{members}");
    }
}

#[test]
fn a_refused_item_does_not_spoil_the_others() {
    let input = r#"{"gmetadata":[
        {"gid":618395,"title":"t","current_gid":"2924387","current_key":"aa28f4a72a"},
        {"gid":2231376,"error":"Key missing, or incorrect key provided."},
        {"gid":2924387,"title":"t"}
    ]}"#;
    assert_eq!(
        parse_versions(input),
        Ok(VersionAnswers {
            facts: vec![
                VersionFact::Replaced {
                    gallery_id: 618_395,
                    newest: newest(),
                },
                VersionFact::Latest {
                    gallery_id: 2_924_387
                },
            ],
            refused: vec![2_231_376],
        })
    );
    assert_eq!(
        parse_versions(r#"{"gmetadata":[]}"#),
        Ok(VersionAnswers::default())
    );
}

#[test]
fn version_answers_of_an_invalid_shape_are_one_body_free_error() {
    let secret = "sensitive-gallery-token";
    for input in [
        String::new(),
        "null".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        r#"[[{"gid":1}]]"#.to_owned(),
        r#"{"gmetadata":null}"#.to_owned(),
        r#"{"gmetadata":{}}"#.to_owned(),
        r#"{"gmetadata":[null]}"#.to_owned(),
        r#"{"gmetadata":[{"gid":1},{}]}"#.to_owned(),
        r#"{"gmetadata":[{"gid":"1"}]}"#.to_owned(),
        r#"{"gmetadata":[{"error":"x"}]}"#.to_owned(),
        format!(r#"{{"error":"{secret}"}}"#),
        "<html></html>".to_owned(),
    ] {
        let error = parse_versions(&input).expect_err(&input);
        assert_eq!(error, Error::Other(INVALID_RESPONSE.to_owned()));
        assert!(!error.to_string().contains(secret));
    }
}

fn raw_item(
    gid: i64,
    title: &str,
    category: &str,
    thumb: &str,
    uploader: &str,
    rating: &str,
    filecount: i32,
) -> String {
    format!(
        r#"{{"gid":{gid},"title":"{title}","title_jpn":"","category":"{category}","thumb":"{thumb}","uploader":{uploader},"posted":0,"filecount":{filecount},"rating":{rating},"tags":[]}}"#
    )
}
