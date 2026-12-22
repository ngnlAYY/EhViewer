use super::*;
use crate::contracts::{GalleryTag, GalleryTagVote};

fn gallery() -> GalleryInfo {
    GalleryInfo {
        title: Some("Series & <title>".to_owned()),
        title_jpn: Some("   ".to_owned()),
        web: "https://e-hentai.org/g/1/0123456789/".to_owned(),
        rating: 4.5,
        pages: -1,
        simple_language: Some("EN".to_owned()),
        simple_tags: None,
        tag_groups: Some(vec![
            GalleryTagGroup {
                namespace: "group".to_owned(),
                tags: vec![
                    tag("group one", GalleryTagPower::Solid),
                    tag("group, two", GalleryTagPower::Active),
                ],
            },
            GalleryTagGroup {
                namespace: "female".to_owned(),
                tags: vec![tag("tag", GalleryTagPower::Solid)],
            },
            GalleryTagGroup {
                namespace: "parody".to_owned(),
                tags: vec![
                    tag("original", GalleryTagPower::Solid),
                    tag("parody", GalleryTagPower::Active),
                ],
            },
            GalleryTagGroup {
                namespace: "artist".to_owned(),
                tags: vec![tag("weak artist", GalleryTagPower::Weak)],
            },
        ]),
    }
}

fn tag(text: &str, power: GalleryTagPower) -> GalleryTag {
    GalleryTag {
        text: text.to_owned(),
        power,
        vote: GalleryTagVote::None,
    }
}

#[test]
fn detailed_projection_filters_weak_tags_keeps_order_and_formats_the_rating() {
    let info = from_gallery(gallery());
    assert_eq!(info.series.as_deref(), Some("Series & <title>"));
    assert_eq!(info.alternate_series, None);
    assert_eq!(
        info.writer,
        Some(vec!["group one".into(), "group, two".into()])
    );
    assert_eq!(info.penciller, None);
    assert_eq!(info.genre, Some(vec!["f:tag".into()]));
    assert_eq!(info.teams, Some(vec!["parody".into()]));
    assert_eq!(info.language_iso.as_deref(), Some("en"));
    assert_eq!(info.community_rating.as_deref(), Some("4.5"));
    assert_eq!(
        info.simple_tags,
        Some(vec![
            "group one".into(),
            "group, two".into(),
            "f:tag".into(),
            "parody".into(),
        ])
    );
}

#[test]
fn simple_projection_applies_the_namespace_rules() {
    let mut value = gallery();
    value.tag_groups = None;
    value.simple_tags = Some(vec![
        "artist:original".into(),
        "parody:original".into(),
        "male:".into(),
        "temp:ignored".into(),
        "without namespace".into(),
    ]);
    let info = from_gallery(value);
    assert_eq!(info.penciller, Some(vec!["original".into()]));
    assert_eq!(info.teams, None);
    assert_eq!(info.genre, Some(vec!["m:".into()]));
}

#[test]
fn encoder_writes_the_exact_xml_bytes() {
    let xml = String::from_utf8(encode_xml(&from_gallery(gallery())).expect("valid XML"))
        .expect("encoder emits UTF-8");
    assert_eq!(
        xml,
        concat!(
            "<?xml version='1.0' encoding='UTF-8' ?>\n",
            "<ComicInfo xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" ",
            "xsi:noNamespaceSchemaLocation=\"https://raw.githubusercontent.com/",
            "anansi-project/comicinfo/main/schema/v2.0/ComicInfo.xsd\">\n",
            "  <Series>Series &amp; &lt;title&gt;</Series>\n",
            "  <Writer>group one, group, two</Writer>\n",
            "  <Genre>f:tag</Genre>\n",
            "  <Web>https://e-hentai.org/g/1/0123456789/</Web>\n",
            "  <PageCount>-1</PageCount>\n",
            "  <LanguageISO>en</LanguageISO>\n",
            "  <Teams>parody</Teams>\n",
            "  <CommunityRating>4.5</CommunityRating>\n",
            "</ComicInfo>",
        )
    );
}

#[test]
fn decoder_keeps_missing_fields_absent_and_skips_unknown_children() {
    let xml = br#"<?xml version="1.0"?><ComicInfo other="accepted">
      <Writer />
      <Series>A &amp; B</Series>
      <Unknown><Series>must not replace</Series></Unknown>
      <PageCount>12</PageCount>
    </ComicInfo>"#;
    let info = decode_xml(xml).expect("valid XML should decode");
    assert_eq!(info.series.as_deref(), Some("A & B"));
    assert_eq!(info.writer, Some(vec![String::new()]));
    assert_eq!(info.alternate_series, None);
    assert_eq!(info.page_count, 12);
    assert_eq!(info.simple_tags, Some(vec![String::new()]));

    let minimal = decode_xml(b"<ComicInfo />").expect("empty root should decode");
    assert_eq!(minimal.page_count, 0);
    assert_eq!(minimal.series, None);
    assert_eq!(minimal.simple_tags, None);
}

#[test]
fn malformed_invalid_scalar_and_oversized_xml_are_fixed_errors() {
    for bytes in [
        b"".as_slice(),
        b"<Other />",
        b"<ComicInfo><PageCount>x</PageCount></ComicInfo>",
    ] {
        assert_eq!(decode_xml(bytes), Err(InvalidXml));
    }
    assert_eq!(
        decode_xml(&vec![b'x'; MAX_COMIC_INFO_BYTES + 1]),
        Err(InvalidXml)
    );
    let mut info = from_gallery(gallery());
    info.series = Some("bad\0value".to_owned());
    assert_eq!(encode_xml(&info), Err(InvalidXml));
}

#[test]
fn projects_every_namespace_and_flattens_all_fields_in_order() {
    let mut value = gallery();
    value.tag_groups = Some(vec![
        group("artist", "artist"),
        group("cosplayer", "cosplayer"),
        group("group", "group"),
        group("character", "character"),
        group("parody", "parody"),
        group("location", "location"),
        group("other", "other"),
        group("female", "female"),
        group("male", "male"),
        group("mixed", "mixed"),
        group("unknown", "ignored"),
    ]);

    let info = from_gallery(value);
    assert_eq!(
        info.penciller,
        Some(vec!["artist".to_owned(), "cosplayer".to_owned()])
    );
    assert_eq!(info.writer, Some(vec!["group".to_owned()]));
    assert_eq!(info.characters, Some(vec!["character".to_owned()]));
    assert_eq!(info.teams, Some(vec!["parody".to_owned()]));
    assert_eq!(
        info.genre,
        Some(vec![
            "location".to_owned(),
            "other".to_owned(),
            "f:female".to_owned(),
            "m:male".to_owned(),
            "x:mixed".to_owned(),
        ])
    );
    assert!(
        !info
            .simple_tags
            .as_ref()
            .expect("flattened tags")
            .iter()
            .any(|tag| tag == "ignored")
    );

    let empty = ComicInfo {
        series: None,
        alternate_series: None,
        writer: None,
        penciller: None,
        genre: None,
        web: None,
        page_count: 0,
        language_iso: None,
        characters: None,
        teams: None,
        community_rating: None,
        simple_tags: None,
    };
    assert_eq!(to_simple_tags(&empty), None);
}

#[test]
fn xml_round_trip_covers_all_fields_empty_tags_entities_and_misc_events() {
    let info = ComicInfo {
        series: Some("A & <B>".to_owned()),
        alternate_series: Some(String::new()),
        writer: Some(vec![String::new()]),
        penciller: Some(vec!["p1".to_owned(), "p2".to_owned()]),
        genre: Some(vec!["genre".to_owned()]),
        web: Some("https://example.invalid/?a=1&b=2".to_owned()),
        page_count: 12,
        language_iso: Some("en".to_owned()),
        characters: Some(vec!["character".to_owned()]),
        teams: Some(vec!["team".to_owned()]),
        community_rating: Some("5.0".to_owned()),
        simple_tags: None,
    };
    let xml = String::from_utf8(encode_xml(&info).expect("valid XML")).expect("UTF-8");
    assert!(xml.contains("<AlternateSeries />"));
    assert!(xml.contains("<Writer />"));
    assert!(xml.contains("A &amp; &lt;B&gt;"));
    let decoded = decode_xml(xml.as_bytes()).expect("encoded XML should decode");
    assert_eq!(decoded.series, info.series);
    assert_eq!(decoded.penciller, info.penciller);
    assert_eq!(decoded.genre, info.genre);
    assert_eq!(decoded.web, info.web);
    assert_eq!(decoded.page_count, 12);
    assert_eq!(decoded.language_iso, info.language_iso);
    assert_eq!(decoded.characters, info.characters);
    assert_eq!(decoded.teams, info.teams);
    assert_eq!(decoded.community_rating, info.community_rating);

    let event_xml = br#"<?xml version="1.0"?><?owner rust?><!--comment--><ComicInfo>
      <Series><![CDATA[A]]>&#66;&apos;&quot;&lt;&gt;&amp;</Series>
      <AlternateSeries />
      <Writer />
      <Penciller>one, two</Penciller>
      <Genre>genre</Genre>
      <Web>web</Web>
      <PageCount>3</PageCount>
      <LanguageISO>en</LanguageISO>
      <Characters>character</Characters>
      <Teams>team</Teams>
      <CommunityRating>4.0</CommunityRating>
    </ComicInfo>"#;
    let decoded = decode_xml(event_xml).expect("supported XML events should decode");
    assert_eq!(decoded.series.as_deref(), Some("AB'\"<>&"));
    assert_eq!(decoded.alternate_series.as_deref(), Some(""));
    assert_eq!(decoded.writer, Some(vec![String::new()]));
    assert_eq!(decoded.penciller, Some(vec!["one".into(), "two".into()]));
    assert_eq!(decoded.genre, Some(vec!["genre".into()]));
    assert_eq!(decoded.web.as_deref(), Some("web"));
    assert_eq!(decoded.language_iso.as_deref(), Some("en"));
    assert_eq!(decoded.characters, Some(vec!["character".into()]));
    assert_eq!(decoded.teams, Some(vec!["team".into()]));
    assert_eq!(decoded.community_rating.as_deref(), Some("4.0"));
}

#[test]
fn decoder_rejects_structural_reference_and_utf8_errors() {
    let invalid: &[&[u8]] = &[
        b"text<ComicInfo />",
        b"<ComicInfo /><ComicInfo />",
        b"</ComicInfo>",
        b"<Other></Other>",
        b"<!DOCTYPE ComicInfo><ComicInfo />",
        b"<ComicInfo><Series>&unknown;</Series></ComicInfo>",
        b"<ComicInfo><Series>&#0;</Series></ComicInfo>",
        b"<ComicInfo><Series>x</Writer></ComicInfo>",
        b"<ComicInfo><Series><![CDATA[\xff]]></Series></ComicInfo>",
        b"<ComicInfo><Series>\xff</Series></ComicInfo>",
        b"<ComicInfo></ComicInfo><Series>x</Series>",
        b"<ComicInfo><PageCount /></ComicInfo>",
        b"<ComicInfo />text",
        b"<ComicInfo><Series>&#xD800;</Series></ComicInfo>",
        b"<ComicInfo><Series>&#1;</Series></ComicInfo>",
        b"<ComicInfo><Series>x</Series>",
        b"<?xml version=\"1.0\"?>",
    ];
    for bytes in invalid {
        assert_eq!(decode_xml(bytes), Err(InvalidXml), "{bytes:?}");
    }
}

fn group(namespace: &str, text: &str) -> GalleryTagGroup {
    GalleryTagGroup {
        namespace: namespace.to_owned(),
        tags: vec![tag(text, GalleryTagPower::Solid)],
    }
}

#[test]
fn rating_special_values_use_fixed_spellings() {
    assert_eq!(format_rating(-0.0), "-0.0");
    assert_eq!(format_rating(f32::NAN), "NaN");
    assert_eq!(format_rating(f32::INFINITY), "Infinity");
    assert_eq!(format_rating(f32::NEG_INFINITY), "-Infinity");
}

#[test]
fn encoded_gallery_xml_decodes_back_with_split_tags() {
    let info = from_gallery(gallery());
    let decoded = decode_xml(&encode_xml(&info).expect("valid XML")).expect("encoded XML decodes");
    let mut expected = info;
    expected.writer = Some(vec!["group one".into(), "group".into(), "two".into()]);
    expected.simple_tags = to_simple_tags(&expected);
    assert_eq!(decoded, expected);
}

#[test]
fn the_error_names_the_invalid_xml() {
    assert_eq!(InvalidXml.to_string(), "invalid ComicInfo XML");
}
