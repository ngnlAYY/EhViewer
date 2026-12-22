use super::*;

#[test]
fn category_bits_labels_and_aliases_are_canonical() {
    let categories = [
        (CATEGORY_MISC, "misc", &["misc"][..]),
        (CATEGORY_DOUJINSHI, "doujinshi", &["doujinshi"][..]),
        (CATEGORY_MANGA, "manga", &["manga"][..]),
        (
            CATEGORY_ARTIST_CG,
            "artistcg",
            &["artistcg", "Artist CG Sets", "Artist CG"][..],
        ),
        (
            CATEGORY_GAME_CG,
            "gamecg",
            &["gamecg", "Game CG Sets", "Game CG"][..],
        ),
        (
            CATEGORY_IMAGE_SET,
            "imageset",
            &["imageset", "Image Sets", "Image Set"][..],
        ),
        (CATEGORY_COSPLAY, "cosplay", &["cosplay"][..]),
        (
            CATEGORY_ASIAN_PORN,
            "asianporn",
            &["asianporn", "Asian Porn"][..],
        ),
        (CATEGORY_NON_H, "non-h", &["non-h"][..]),
        (CATEGORY_WESTERN, "western", &["western"][..]),
        (CATEGORY_PRIVATE, "private", &["private"][..]),
        (CATEGORY_UNKNOWN, "unknown", &["unknown"][..]),
    ];

    assert_eq!(ALL_CATEGORIES, 0x3ff);
    for (value, canonical, aliases) in categories {
        assert_eq!(category_name(value), canonical);
        for alias in aliases {
            assert_eq!(category_from_alias(alias), Some(value));
            assert_eq!(
                category_from_alias(&alias.to_ascii_uppercase()),
                Some(value)
            );
            assert_eq!(category_value(alias), value);
        }
    }
    assert_eq!(category_from_alias(" misc "), None);
    assert_eq!(category_value(" misc "), CATEGORY_UNKNOWN);
    assert_eq!(category_from_alias("missing"), None);
    assert_eq!(category_name(-1), "unknown");
}

#[test]
fn category_inversion_masks_every_non_selectable_bit() {
    assert_eq!(invert_category(0), ALL_CATEGORIES);
    assert_eq!(invert_category(ALL_CATEGORIES), 0);
    assert_eq!(invert_category(CATEGORY_MISC), 0x3fe);
    assert_eq!(invert_category(-1), 0);
    assert_eq!(invert_category(CATEGORY_PRIVATE), ALL_CATEGORIES);
}

#[test]
fn title_cleanup_preserves_delimiter_chapter_pipe_and_empty_rules() {
    let cases = [
        (None, None),
        (Some(""), None),
        (Some(" \t\n "), None),
        (Some("Plain title"), Some("Plain title")),
        (Some("[Group] (Event) {Edition} ~Raw~ Title"), Some("Title")),
        (Some("Title CHx 1-23 [Digital] (Complete)"), Some("Title")),
        (Some("Title ch😀 1-2"), Some("Title")),
        (Some("Title ch\r 1-2"), Some("Title ch\r 1-2")),
        (Some("Romaji | English | Other"), Some("Romaji | English")),
        (Some("[Only] {metadata} ~here~"), None),
        (Some("Title [Digital]\u{2028}"), Some("Title")),
        (
            Some("Title [Digital]\u{2028}\u{2028}"),
            Some("Title [Digital]"),
        ),
        (
            Some("\u{2003} Unicode title \u{2003}"),
            Some("Unicode title"),
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(extract_gallery_title(input), expected.map(str::to_owned));
    }
}

#[test]
fn title_cleanup_drops_group_pipe_and_chapter_suffix() {
    assert_eq!(
        extract_gallery_title(Some("[Group] Title | Translation CHx 1-2")).as_deref(),
        Some("Title")
    );
}

#[test]
fn category_colors_are_the_badge_colors() {
    assert_eq!(category_color(CATEGORY_DOUJINSHI), 0xFFF4_4336);
    assert_eq!(category_color(CATEGORY_MISC), 0xFFF0_6292);
    assert_eq!(category_color(CATEGORY_PRIVATE), 0xFF00_0000);
    assert_eq!(category_color(CATEGORY_UNKNOWN), 0xFF00_0000);
    assert_eq!(category_color(-1), 0xFF00_0000);
    let distinct: std::collections::HashSet<u32> =
        (0..10).map(|bit| category_color(1 << bit)).collect();
    assert_eq!(distinct.len(), 10);
}

#[test]
fn the_suitable_title_prefers_the_setting_then_what_exists() {
    for (title, japanese, prefer_japanese, expected) in [
        (Some("en"), Some("jp"), true, "jp"),
        (Some("en"), Some(""), true, "en"),
        (Some(""), None, true, ""),
        (None, None, false, ""),
        (Some("en"), Some("jp"), false, "en"),
        (Some(""), Some("jp"), false, "jp"),
        (None, Some("jp"), false, "jp"),
        (Some(""), Some(""), false, ""),
    ] {
        assert_eq!(suitable_title(title, japanese, prefer_japanese), expected);
    }
}
